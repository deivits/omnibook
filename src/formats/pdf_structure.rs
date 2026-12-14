use std::path::Path;
use std::process::Command;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::formats::find_tool;
use crate::model::{Block, Chapter, TocEntry};

/// Extracts the PDF hierarchical outline (TOC) via `pdftohtml -xml -i -stdout -f 1 -l 1`.
pub fn extract_pdf_outline(path: &Path) -> Vec<TocEntry> {
    if !find_tool("pdftohtml") {
        return Vec::new();
    }
    let Ok(out) = Command::new("pdftohtml")
        .args(["-xml", "-i", "-stdout", "-f", "1", "-l", "1"])
        .arg(path)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let xml = String::from_utf8_lossy(&out.stdout);
    parse_pdftohtml_outline(&xml)
}

/// Parses `<outline>` and `<item page="N">Title</item>` trees emitted by `pdftohtml -xml`.
pub fn parse_pdftohtml_outline(xml: &str) -> Vec<TocEntry> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut entries = Vec::new();
    let mut outline_depth: usize = 0;
    let mut active_page: Option<usize> = None;
    let mut active_text = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = e.name();
                if name.as_ref().eq_ignore_ascii_case(b"outline") {
                    outline_depth += 1;
                } else if outline_depth > 0 && name.as_ref().eq_ignore_ascii_case(b"item") {
                    let page_num = e.attributes().flatten().find_map(|attr| {
                        if attr.key.as_ref().eq_ignore_ascii_case(b"page") {
                            std::str::from_utf8(attr.value.as_ref())
                                .ok()
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        } else {
                            None
                        }
                    });
                    active_page = page_num.map(|p| p.saturating_sub(1));
                    active_text.clear();
                }
            }
            Ok(Event::Text(e)) if active_page.is_some() => {
                if let Ok(t) = e.decode() {
                    active_text.push_str(&t);
                }
            }
            Ok(Event::GeneralRef(e)) if active_page.is_some() => {
                if let Ok(raw) = e.decode() {
                    active_text.push_str(decode_xml_entity(&raw));
                }
            }
            Ok(Event::End(ref e)) => {
                let name = e.name();
                if name.as_ref().eq_ignore_ascii_case(b"item") {
                    if let Some(page_index) = active_page.take() {
                        let title = active_text.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !title.is_empty() {
                            let level = outline_depth.saturating_sub(1).min(u8::MAX as usize) as u8;
                            entries.push(TocEntry {
                                title,
                                level,
                                page_index,
                            });
                        }
                    }
                    active_text.clear();
                } else if name.as_ref().eq_ignore_ascii_case(b"outline") {
                    outline_depth = outline_depth.saturating_sub(1);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    entries
}

/// Splits `pdftotext` output on `\x0c` form-feed page breaks into page-indexed chapters.
pub fn pdf_text_to_page_chapters(raw_text: &str, fallback_title: &str) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    let pages: Vec<&str> = raw_text.split('\u{000c}').collect();
    let last_idx = pages.len().saturating_sub(1);

    for (page_idx, page_raw) in pages.into_iter().enumerate() {
        let trimmed = page_raw.trim();
        if trimmed.is_empty() {
            if page_idx == last_idx {
                continue;
            }
            continue;
        }
        let mut blocks = Vec::new();
        for para in trimmed.replace("\r\n", "\n").split("\n\n") {
            let clean = para.split_whitespace().collect::<Vec<_>>().join(" ");
            if !clean.is_empty() {
                blocks.push(Block::Paragraph(clean));
            }
        }
        if blocks.is_empty() {
            continue;
        }
        let title = if page_idx == 0 && !fallback_title.trim().is_empty() {
            format!("Página 1 · {}", fallback_title.trim())
        } else {
            format!("Página {}", page_idx + 1)
        };
        chapters.push(Chapter {
            title,
            page_index: Some(page_idx),
            blocks,
        });
    }

    chapters
}

fn decode_xml_entity(entity: &str) -> &'static str {
    match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        _ => "",
    }
}
