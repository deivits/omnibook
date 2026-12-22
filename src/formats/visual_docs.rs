use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use flate2::read::ZlibDecoder;

use crate::encoding::{decode_cp1252, decode_text_auto, plain_text_to_chapters};
use crate::formats::{fallback_title, find_subslice, find_tool};
use crate::model::{
    Book, BookError, BookFormat, BookMetadata, Chapter, ViewMode, VisualPageRef, VisualPageSource,
};

pub use super::comics_render::{load_cbr, load_cbz, render_visual_page};
pub use super::pdf_structure::{
    extract_pdf_outline, parse_pdftohtml_outline, pdf_text_to_page_chapters,
};

pub(crate) fn read_pdfinfo_summary(path: &Path) -> Option<(Option<String>, Option<String>, usize)> {
    let text = run_stdout_tool("pdfinfo", &[path.to_string_lossy().as_ref()])?;
    let mut title = None;
    let mut author = None;
    let mut pages = 0usize;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Title:") {
            let v = rest.trim();
            if !v.is_empty() {
                title = Some(v.to_owned());
            }
        } else if let Some(rest) = line.strip_prefix("Author:") {
            let v = rest.trim();
            if !v.is_empty() {
                author = Some(v.to_owned());
            }
        } else if let Some(rest) = line.strip_prefix("Pages:") {
            if let Ok(n) = rest.trim().parse::<usize>() {
                pages = n;
            }
        }
    }
    Some((title, author, pages))
}

/// Fast interactive PDF open: validates header, reads pdfinfo metadata, and defers pdftotext.
pub fn load_pdf_fast(path: &Path) -> Result<Book, BookError> {
    let mut file = File::open(path).map_err(|source| BookError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut head = [0u8; 1024];
    let n = file.read(&mut head).map_err(|source| BookError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if find_subslice(&head[..n], b"%PDF-").is_none() {
        return Err(BookError::ParseFailure {
            format: "PDF",
            detail: "cabecera '%PDF-' no encontrada".to_owned(),
        });
    }

    let summary = read_pdfinfo_summary(path);
    let (meta_title, author, info_pages) = summary.unwrap_or((None, None, 0));
    let page_count = if info_pages > 0 {
        info_pages
    } else if let Some(n) = crate::android_bridge::pdf_page_count(path) {
        n
    } else {
        let data = std::fs::read(path).map_err(|source| BookError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        count_pdf_pages_native(&data)
    };
    let visual_pages = build_pdf_visual_pages(path, page_count);
    if visual_pages.is_empty() {
        return Err(BookError::EmptyDocument { format: "PDF" });
    }
    let toc = extract_pdf_outline(path);
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Pdf,
        metadata: BookMetadata {
            title: meta_title.unwrap_or_else(|| fallback_title(path)),
            author,
            ..Default::default()
        },
        chapters: Vec::new(),
        visual_pages,
        toc,
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    })
}

/// Extracts page-mapped searchable chapters from a PDF off the UI critical path.
pub fn extract_pdf_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    if let Some(raw) = run_stdout_tool(
        "pdftotext",
        &["-enc", "UTF-8", &path.to_string_lossy(), "-"],
    ) {
        let paged = pdf_text_to_page_chapters(&raw, title);
        if !paged.is_empty() {
            return paged;
        }
    }
    if let Ok(data) = std::fs::read(path) {
        let native = extract_pdf_text_native(&data);
        if !native.trim().is_empty() {
            return pdf_text_to_page_chapters(&native, title);
        }
    }
    Vec::new()
}

pub fn load_pdf(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let head = &data[..data.len().min(1024)];
    if find_subslice(head, b"%PDF-").is_none() {
        return Err(BookError::ParseFailure {
            format: "PDF",
            detail: "cabecera '%PDF-' no encontrada".to_owned(),
        });
    }

    let (meta_title, author, info_pages) = read_pdfinfo_summary(path).unwrap_or((None, None, 0));
    let page_count = if info_pages > 0 {
        info_pages
    } else if let Some(n) = crate::android_bridge::pdf_page_count(path) {
        n
    } else {
        count_pdf_pages_native(data)
    };
    let title = meta_title.unwrap_or_else(|| fallback_title(path));
    let mut chapters = run_stdout_tool(
        "pdftotext",
        &["-enc", "UTF-8", &path.to_string_lossy(), "-"],
    )
    .map(|raw| pdf_text_to_page_chapters(&raw, &title))
    .unwrap_or_default();
    if chapters.is_empty() {
        let native = extract_pdf_text_native(data);
        chapters = pdf_text_to_page_chapters(&native, &title);
    }
    let visual_pages = build_pdf_visual_pages(path, page_count);
    let toc = extract_pdf_outline(path);

    if chapters.is_empty() && visual_pages.is_empty() {
        return Err(BookError::EmptyDocument { format: "PDF" });
    }
    let preferred_view = if (find_tool("pdftoppm") || crate::android_bridge::is_available())
        && !visual_pages.is_empty()
    {
        ViewMode::VisualPages
    } else {
        ViewMode::ReflowText
    };

    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Pdf,
        metadata: BookMetadata {
            title,
            author,
            ..Default::default()
        },
        chapters,
        visual_pages,
        toc,
        preferred_view,
        warnings: Vec::new(),
    })
}

fn build_pdf_visual_pages(path: &Path, page_count: usize) -> Vec<VisualPageRef> {
    (1..=page_count)
        .map(|n| VisualPageRef {
            label: format!("Página {n}"),
            source: VisualPageSource::PdfPage {
                path: path.to_path_buf(),
                page_number: n,
            },
        })
        .collect()
}

pub fn load_djvu(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    if data.len() < 16 || !data.starts_with(b"AT&TFORM") {
        return Err(BookError::ParseFailure {
            format: "DjVu",
            detail: "cabecera 'AT&TFORM' no encontrada".to_owned(),
        });
    }
    let page_count = match &data[12..16] {
        b"DJVU" => 1,
        b"DJVM" => count_djvm_pages(data),
        _ => {
            return Err(BookError::ParseFailure {
                format: "DjVu",
                detail: "tipo IFF85 DjVu desconocido".to_owned(),
            });
        }
    };

    let mut text =
        run_stdout_tool("djvutxt", &[path.to_string_lossy().as_ref()]).unwrap_or_default();
    if text.trim().is_empty() {
        text = extract_djvu_txta(data);
    }

    let title = fallback_title(path);
    let chapters = plain_text_to_chapters(&text, &title);
    let visual_pages = (1..=page_count)
        .map(|n| VisualPageRef {
            label: format!("Página {n}"),
            source: VisualPageSource::DjVuPage {
                path: path.to_path_buf(),
                page_number: n,
            },
        })
        .collect::<Vec<_>>();

    let preferred_view = if find_tool("ddjvu") && !visual_pages.is_empty() {
        ViewMode::VisualPages
    } else {
        ViewMode::ReflowText
    };

    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::DjVu,
        metadata: BookMetadata {
            title,
            ..Default::default()
        },
        chapters,
        visual_pages,
        toc: Vec::new(),
        preferred_view,
        warnings: Vec::new(),
    })
}

fn count_pdf_pages_native(data: &[u8]) -> usize {
    let mut leaf_pages = 0usize;
    let mut i = 0usize;
    while i < data.len() {
        if data[i..].starts_with(b"/Type") {
            let mut j = i + 5;
            while j < data.len() && data[j].is_ascii_whitespace() {
                j += 1;
            }
            if data[j..].starts_with(b"/Page") {
                let next = data.get(j + 5).copied().unwrap_or(b' ');
                if next != b's' && !next.is_ascii_alphanumeric() {
                    leaf_pages += 1;
                }
            }
        }
        i += 1;
    }
    leaf_pages.max(1)
}

fn extract_pdf_text_native(data: &[u8]) -> String {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = find_subslice(&data[pos..], b"stream") {
        let mut s_start = pos + rel + 6;
        if data.get(s_start..s_start + 2) == Some(b"\r\n") {
            s_start += 2;
        } else if data.get(s_start) == Some(&b'\n') {
            s_start += 1;
        } else {
            pos = s_start;
            continue;
        }
        let Some(end_rel) = find_subslice(&data[s_start..], b"endstream") else {
            break;
        };
        let raw_stream = &data[s_start..s_start + end_rel];
        let mut decoded = Vec::new();
        let content = if ZlibDecoder::new(raw_stream)
            .read_to_end(&mut decoded)
            .is_ok()
            && !decoded.is_empty()
        {
            decoded.as_slice()
        } else {
            raw_stream
        };
        let text = parse_pdf_tj_strings(content);
        if !text.trim().is_empty() {
            out.push(text);
        }
        pos = s_start + end_rel + 9;
    }
    out.join("\n\n")
}

fn parse_pdf_tj_strings(content: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    while i < content.len() {
        if content[i] == b'(' {
            i += 1;
            let mut lit = Vec::new();
            let mut depth = 1usize;
            while i < content.len() && depth > 0 {
                match content[i] {
                    b'\\' => {
                        i += 1;
                        if let Some(&esc) = content.get(i) {
                            match esc {
                                b'n' => lit.push(b'\n'),
                                b'r' => lit.push(b'\r'),
                                b't' => lit.push(b'\t'),
                                other => lit.push(other),
                            }
                            i += 1;
                        }
                    }
                    b'(' => {
                        depth += 1;
                        lit.push(b'(');
                        i += 1;
                    }
                    b')' => {
                        depth -= 1;
                        if depth > 0 {
                            lit.push(b')');
                        }
                        i += 1;
                    }
                    b => {
                        lit.push(b);
                        i += 1;
                    }
                }
            }
            let s = match std::str::from_utf8(&lit) {
                Ok(v) => v.to_owned(),
                Err(_) => decode_cp1252(&lit),
            };
            if !s.is_empty() {
                if !out.is_empty() && !out.ends_with([' ', '\n']) {
                    out.push(' ');
                }
                out.push_str(&s);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn count_djvm_pages(data: &[u8]) -> usize {
    let mut pos = 16usize;
    let mut form_pages = 0usize;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
            as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(size).min(data.len());
        if id == b"DIRM" && payload_start + 3 <= payload_end {
            let count =
                u16::from_be_bytes([data[payload_start + 1], data[payload_start + 2]]) as usize;
            if count > 0 {
                return count;
            }
        }
        if id == b"FORM" && data.get(payload_start..payload_start + 4) == Some(b"DJVU") {
            form_pages += 1;
        }
        pos = payload_end + (size & 1);
    }
    form_pages.max(1)
}

fn extract_djvu_txta(data: &[u8]) -> String {
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = find_subslice(&data[i..], b"TXTa") {
        let pos = i + rel;
        if pos + 11 <= data.len() {
            let chunk_size =
                u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
                    as usize;
            let text_len = ((data[pos + 8] as usize) << 16)
                | ((data[pos + 9] as usize) << 8)
                | (data[pos + 10] as usize);
            let start = pos + 11;
            let end = start
                .saturating_add(text_len.min(chunk_size.saturating_sub(3)))
                .min(data.len());
            if start < end {
                let s = decode_text_auto(&data[start..end]);
                if !s.trim().is_empty() {
                    out.push(s);
                }
            }
        }
        i = pos + 4;
    }
    out.join("\n\n")
}

fn run_stdout_tool(tool: &str, args: &[&str]) -> Option<String> {
    if !find_tool(tool) {
        return None;
    }
    let output = Command::new(tool).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(decode_text_auto(&output.stdout))
}
