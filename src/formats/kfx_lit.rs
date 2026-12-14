use std::path::Path;
use std::process::Command;

use crate::container::zip_reader::{is_zip_bytes, ZipArchive};
use crate::encoding::{collapse_ws, decode_text_auto, plain_text_to_chapters};
use crate::formats::{
    chapters_from_blocks, fallback_title, find_subslice, find_tool, TempDirGuard,
};
use crate::model::{Block, Book, BookError, BookFormat, BookMetadata, ViewMode};

pub use super::lit::load_lit;

const ION_BVM: [u8; 4] = [0xE0, 0x01, 0x00, 0xEA];

pub fn load_kfx(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    if has_kfx_drm(data) {
        return Err(BookError::DrmProtected {
            format: "KFX",
            detail: "cabecera DRMION detectada".to_owned(),
        });
    }

    let mut metadata = BookMetadata::default();
    let mut paragraphs = Vec::new();

    if is_zip_bytes(data) {
        let zip = ZipArchive::parse(data, "KFX")?;
        for name in zip.entry_names() {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".ion") || lower.ends_with(".kfx") || lower.ends_with(".res") {
                if let Ok(entry) = zip.read_entry(name, "KFX") {
                    if has_kfx_drm(&entry) {
                        return Err(BookError::DrmProtected {
                            format: "KFX",
                            detail: format!("entrada protegida DRMION en '{name}'"),
                        });
                    }
                    extract_kfx_bytes(&entry, &mut metadata, &mut paragraphs);
                }
            }
        }
    } else {
        extract_kfx_bytes(data, &mut metadata, &mut paragraphs);
    }

    if paragraphs.is_empty() && find_tool("ebook-convert") {
        if let Some(txt) = convert_via_calibre(path, "omnibook_kfx") {
            let title = non_empty_title(&metadata.title, path);
            let chapters = plain_text_to_chapters(&txt, &title);
            if !chapters.is_empty() {
                metadata.title = title;
                return Ok(Book {
                    source_path: path.to_path_buf(),
                    format: BookFormat::Kfx,
                    metadata,
                    chapters,
                    visual_pages: Vec::new(),
                    toc: Vec::new(),
                    preferred_view: ViewMode::ReflowText,
                    warnings: Vec::new(),
                });
            }
        }
    }

    if paragraphs.is_empty() {
        return Err(BookError::EmptyDocument { format: "KFX" });
    }
    metadata.title = non_empty_title(&metadata.title, path);
    let blocks: Vec<Block> = paragraphs.into_iter().map(Block::Paragraph).collect();
    let chapters = chapters_from_blocks(blocks, &metadata.title);
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Kfx,
        metadata,
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

fn has_kfx_drm(data: &[u8]) -> bool {
    let head = &data[..data.len().min(128)];
    data.starts_with(b"\xEA DRMION") || find_subslice(head, b"DRMION").is_some()
}

fn extract_kfx_bytes(data: &[u8], metadata: &mut BookMetadata, paragraphs: &mut Vec<String>) {
    let mut pos = 0usize;
    let mut found_ion = false;
    while let Some(rel) = find_subslice(&data[pos..], &ION_BVM) {
        found_ion = true;
        let stream_start = pos + rel + ION_BVM.len();
        let next_bvm =
            find_subslice(&data[stream_start..], &ION_BVM).map_or(data.len(), |n| stream_start + n);
        let mut symtab = default_ion_symbols();
        parse_ion_sequence(
            &data[stream_start..next_bvm],
            &mut symtab,
            metadata,
            paragraphs,
            false,
            None,
            0,
        );
        pos = next_bvm;
    }
    if !found_ion && data.starts_with(b"CONT") {
        let extra = extract_printable_utf8_runs(data, &["CONT", "ENTY"]);
        if !extra.is_empty() {
            paragraphs.push(extra);
        }
    }
}

fn default_ion_symbols() -> Vec<String> {
    [
        "",
        "$ion",
        "$ion_1_0",
        "$ion_symbol_table",
        "name",
        "version",
        "imports",
        "symbols",
        "max_id",
        "$ion_shared_symbol_table",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

fn parse_ion_sequence(
    bytes: &[u8],
    symtab: &mut Vec<String>,
    metadata: &mut BookMetadata,
    paragraphs: &mut Vec<String>,
    in_symtab: bool,
    field_name: Option<&str>,
    depth: u8,
) {
    if depth > 24 {
        return;
    }
    let mut i = 0usize;
    while i < bytes.len() {
        let Some((tid, slice, next_i)) = read_ion_value(bytes, i) else {
            break;
        };
        i = next_i;
        dispatch_ion_value(
            tid, slice, symtab, metadata, paragraphs, in_symtab, field_name, depth,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn dispatch_ion_value(
    tid: u8,
    slice: &[u8],
    symtab: &mut Vec<String>,
    metadata: &mut BookMetadata,
    paragraphs: &mut Vec<String>,
    in_symtab: bool,
    field_name: Option<&str>,
    depth: u8,
) {
    match tid {
        0x8 => {
            if let Ok(s) = std::str::from_utf8(slice) {
                let clean = collapse_ws(s);
                if in_symtab {
                    if field_name == Some("symbols") && !clean.is_empty() {
                        symtab.push(clean);
                    }
                } else if !is_ion_boilerplate(&clean) {
                    apply_kfx_field(field_name, &clean, metadata, paragraphs);
                }
            }
        }
        0xB | 0xC => {
            parse_ion_sequence(
                slice,
                symtab,
                metadata,
                paragraphs,
                in_symtab,
                field_name,
                depth + 1,
            );
        }
        0xD => {
            let mut j = 0usize;
            while j < slice.len() {
                let Some((fid, next_j)) = read_var_uint(slice, j) else {
                    break;
                };
                j = next_j;
                let fname = symtab.get(fid).cloned();
                let Some((v_tid, v_slice, after_v)) = read_ion_value(slice, j) else {
                    break;
                };
                j = after_v;
                dispatch_ion_value(
                    v_tid,
                    v_slice,
                    symtab,
                    metadata,
                    paragraphs,
                    in_symtab,
                    fname.as_deref(),
                    depth + 1,
                );
            }
        }
        0xE => {
            let Some((annot_len, mut j)) = read_var_uint(slice, 0) else {
                return;
            };
            let annot_end = (j + annot_len).min(slice.len());
            let mut is_symtab = in_symtab;
            while j < annot_end {
                let Some((sid, next_j)) = read_var_uint(slice, j) else {
                    break;
                };
                j = next_j;
                if symtab.get(sid).map(String::as_str) == Some("$ion_symbol_table") {
                    is_symtab = true;
                }
            }
            if j < slice.len() {
                if let Some((w_tid, w_slice, _)) = read_ion_value(slice, j) {
                    dispatch_ion_value(
                        w_tid,
                        w_slice,
                        symtab,
                        metadata,
                        paragraphs,
                        is_symtab,
                        field_name,
                        depth + 1,
                    );
                }
            }
        }
        _ => {}
    }
}

fn read_ion_value(bytes: &[u8], i: usize) -> Option<(u8, &[u8], usize)> {
    let hdr = *bytes.get(i)?;
    let tid = hdr >> 4;
    let ln = hdr & 0x0F;
    let mut pos = i + 1;
    if ln == 0xF || tid == 0x1 {
        return Some((tid, &[], pos));
    }
    let len = if ln == 0xE || (tid == 0xD && ln == 1) {
        let (v, next) = read_var_uint(bytes, pos)?;
        pos = next;
        v
    } else {
        ln as usize
    };
    let end = pos.checked_add(len)?;
    if end > bytes.len() {
        return None;
    }
    Some((tid, &bytes[pos..end], end))
}

fn read_var_uint(bytes: &[u8], mut i: usize) -> Option<(usize, usize)> {
    let mut val = 0usize;
    for _ in 0..8 {
        let b = *bytes.get(i)?;
        i += 1;
        val = (val << 7) | ((b & 0x7F) as usize);
        if (b & 0x80) != 0 {
            return Some((val, i));
        }
    }
    None
}

fn apply_kfx_field(
    field_name: Option<&str>,
    text: &str,
    metadata: &mut BookMetadata,
    paragraphs: &mut Vec<String>,
) {
    match field_name {
        Some("title") if metadata.title.is_empty() => metadata.title = text.to_owned(),
        Some("author" | "creator") if metadata.author.is_none() => {
            metadata.author = Some(text.to_owned())
        }
        Some("language") if metadata.language.is_none() => {
            metadata.language = Some(text.to_owned())
        }
        _ if text.len() >= 3 && text.chars().any(char::is_alphabetic) => {
            paragraphs.push(text.to_owned());
        }
        _ => {}
    }
}

fn is_ion_boilerplate(s: &str) -> bool {
    s.is_empty()
        || s.starts_with("$ion")
        || matches!(s, "imports" | "symbols" | "max_id" | "version" | "name")
}

pub(crate) fn extract_printable_utf8_runs(data: &[u8], skip_prefixes: &[&str]) -> String {
    let mut out = Vec::new();
    for chunk in data.split(|&b| b == 0 || (b < 0x20 && !matches!(b, b'\n' | b'\r' | b'\t'))) {
        if let Ok(s) = std::str::from_utf8(chunk) {
            let clean = collapse_ws(s);
            if clean.len() >= 12
                && clean.chars().filter(|c| c.is_alphabetic()).count() * 2 >= clean.chars().count()
                && !skip_prefixes.iter().any(|p| clean.starts_with(p))
            {
                out.push(clean);
            }
        }
    }
    out.join("\n\n")
}

pub(crate) fn convert_via_calibre(path: &Path, prefix: &str) -> Option<String> {
    let temp_dir = TempDirGuard::new(prefix).ok()?;
    let out_txt = temp_dir.path().join("converted.txt");
    let status = Command::new("ebook-convert")
        .arg(path)
        .arg(&out_txt)
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let bytes = std::fs::read(out_txt).ok()?;
    Some(decode_text_auto(&bytes))
}

fn non_empty_title(current: &str, path: &Path) -> String {
    if current.trim().is_empty() {
        fallback_title(path)
    } else {
        current.trim().to_owned()
    }
}
