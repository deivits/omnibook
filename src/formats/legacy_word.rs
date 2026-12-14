use std::path::Path;
use std::process::Command;

use crate::container::cfbf::CfbfFile;
use crate::encoding::{decode_cp1252, decode_text_auto, decode_utf16_le, plain_text_to_chapters};
use crate::formats::{fallback_title, find_tool, TempDirGuard};
use crate::model::{Book, BookError, BookFormat, BookMetadata, ViewMode};

pub fn load_doc(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let cfbf = CfbfFile::parse(data, "DOC")?;
    let word_doc = cfbf
        .read_stream("WordDocument")
        .ok_or_else(|| BookError::CorruptArchive {
            format: "DOC",
            detail: "falta el flujo 'WordDocument' en el archivo OLE2".to_owned(),
        })?;

    if word_doc.len() < 12 {
        return Err(BookError::CorruptArchive {
            format: "DOC",
            detail: "flujo 'WordDocument' demasiado corto".to_owned(),
        });
    }

    let w_ident = read_u16_le(&word_doc, 0);
    let flags = read_u16_le(&word_doc, 10);
    if (flags & 0x0100) != 0 {
        return Err(BookError::DrmProtected {
            format: "DOC",
            detail: "documento Word cifrado con contraseña".to_owned(),
        });
    }

    let mut extracted = if w_ident == 0xA5EC && word_doc.len() >= 0x01AA {
        let table_name = if (flags & 0x0200) != 0 {
            "1Table"
        } else {
            "0Table"
        };
        cfbf.read_stream(table_name)
            .and_then(|tbl| extract_piece_table_text(&word_doc, &tbl))
            .unwrap_or_default()
    } else {
        String::new()
    };

    if extracted.trim().is_empty() && find_tool("soffice") {
        if let Some(txt) = convert_doc_via_soffice(path) {
            extracted = txt;
        }
    }

    let cleaned = clean_word_text(&extracted);
    let title = fallback_title(path);
    let chapters = plain_text_to_chapters(&cleaned, &title);
    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: "DOC" });
    }

    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Doc,
        metadata: BookMetadata {
            title,
            ..Default::default()
        },
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

fn extract_piece_table_text(word_doc: &[u8], table: &[u8]) -> Option<String> {
    let fc_clx = read_u32_le(word_doc, 0x01A2) as usize;
    let lcb_clx = read_u32_le(word_doc, 0x01A6) as usize;
    if lcb_clx == 0 || fc_clx.checked_add(lcb_clx)? > table.len() {
        return None;
    }
    let clx = &table[fc_clx..fc_clx + lcb_clx];
    let mut pos = 0usize;
    while pos < clx.len() {
        match clx[pos] {
            0x01 => {
                if pos + 3 > clx.len() {
                    return None;
                }
                let cb = read_u16_le(clx, pos + 1) as usize;
                pos = pos.checked_add(3 + cb)?;
            }
            0x02 => {
                if pos + 5 > clx.len() {
                    return None;
                }
                let lcb = read_u32_le(clx, pos + 1) as usize;
                let start = pos + 5;
                let end = start.checked_add(lcb)?;
                if end > clx.len() {
                    return None;
                }
                return decode_plc_pcd(word_doc, &clx[start..end]);
            }
            _ => return None,
        }
    }
    None
}

fn decode_plc_pcd(word_doc: &[u8], plc: &[u8]) -> Option<String> {
    if plc.len() < 16 {
        return None;
    }
    let count = (plc.len() - 4) / 12;
    if count == 0 || 4 * (count + 1) + 8 * count > plc.len() {
        return None;
    }
    let pcd_base = 4 * (count + 1);
    let mut out = String::new();

    for i in 0..count {
        let cp_start = read_u32_le(plc, i * 4);
        let cp_end = read_u32_le(plc, (i + 1) * 4);
        let chars = cp_end.saturating_sub(cp_start) as usize;
        if chars == 0 {
            continue;
        }
        let fc_raw = read_u32_le(plc, pcd_base + i * 8 + 2);
        if (fc_raw & 0x4000_0000) != 0 {
            let off = ((fc_raw & !0x4000_0000) / 2) as usize;
            let end = off.checked_add(chars)?;
            if end <= word_doc.len() {
                out.push_str(&decode_cp1252(&word_doc[off..end]));
            }
        } else {
            let off = fc_raw as usize;
            let end = off.checked_add(chars.checked_mul(2)?)?;
            if end <= word_doc.len() {
                out.push_str(&decode_utf16_le(&word_doc[off..end]));
            }
        }
    }
    Some(out)
}

fn clean_word_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut field_depth = 0usize;
    let mut in_field_code = false;

    for ch in raw.chars() {
        match ch {
            '\u{0013}' => {
                field_depth += 1;
                in_field_code = true;
            }
            '\u{0014}' => {
                in_field_code = false;
            }
            '\u{0015}' => {
                field_depth = field_depth.saturating_sub(1);
                if field_depth == 0 {
                    in_field_code = false;
                }
            }
            _ if in_field_code => {}
            '\r' | '\u{000C}' => out.push_str("\n\n"),
            '\u{000B}' => out.push('\n'),
            '\u{0007}' => out.push(' '),
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

fn convert_doc_via_soffice(path: &Path) -> Option<String> {
    let temp = TempDirGuard::new("omnibook_doc").ok()?;
    let status = Command::new("soffice")
        .arg("--headless")
        .arg("--convert-to")
        .arg("txt:Text")
        .arg("--outdir")
        .arg(temp.path())
        .arg(path)
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    for entry in std::fs::read_dir(temp.path()).ok()?.flatten() {
        let p = entry.path();
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
            if let Ok(bytes) = std::fs::read(p) {
                return Some(decode_text_auto(&bytes));
            }
        }
    }
    None
}

fn read_u16_le(data: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([data[off], data[off + 1]])
}

fn read_u32_le(data: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
}
