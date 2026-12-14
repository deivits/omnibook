use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::container::zip_reader::ZipArchive;
use crate::encoding::{collapse_ws, decode_text_auto, natural_cmp};
use crate::formats::xml_helpers::{
    attr_value, local_tag, parse_dublin_core, resolve_zip_path, text_unescaped,
};
use crate::formats::{chapters_from_blocks, fallback_title};
use crate::model::{Block, Book, BookError, BookFormat, Chapter, ViewMode};

pub fn load_docx(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let zip = ZipArchive::parse(data, "DOCX")?;
    let mut metadata = zip
        .read_entry("docProps/core.xml", "DOCX")
        .ok()
        .map(|b| parse_dublin_core(&decode_text_auto(&b)))
        .unwrap_or_default();
    let doc_bytes = zip.read_entry("word/document.xml", "DOCX")?;
    let blocks = parse_docx_xml(&decode_text_auto(&doc_bytes))?;
    if blocks.is_empty() {
        return Err(BookError::EmptyDocument { format: "DOCX" });
    }
    if metadata.title.trim().is_empty() {
        metadata.title = fallback_title(path);
    }
    let chapters = chapters_from_blocks(blocks, &metadata.title);
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Docx,
        metadata,
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

pub fn load_odt(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let zip = ZipArchive::parse(data, "ODT")?;
    let mut metadata = zip
        .read_entry("meta.xml", "ODT")
        .ok()
        .map(|b| parse_dublin_core(&decode_text_auto(&b)))
        .unwrap_or_default();
    let content_bytes = zip.read_entry("content.xml", "ODT")?;
    let blocks = parse_odt_xml(&decode_text_auto(&content_bytes))?;
    if blocks.is_empty() {
        return Err(BookError::EmptyDocument { format: "ODT" });
    }
    if metadata.title.trim().is_empty() {
        metadata.title = fallback_title(path);
    }
    let chapters = chapters_from_blocks(blocks, &metadata.title);
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Odt,
        metadata,
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

pub fn load_xps(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let zip = ZipArchive::parse(data, "XPS")?;
    let mut metadata = zip
        .read_entry("docProps/core.xml", "XPS")
        .ok()
        .map(|b| parse_dublin_core(&decode_text_auto(&b)))
        .unwrap_or_default();
    if metadata.title.trim().is_empty() {
        metadata.title = fallback_title(path);
    }

    let pages = discover_xps_pages(&zip);
    let mut chapters = Vec::new();
    for (idx, page_path) in pages.into_iter().enumerate() {
        if let Ok(bytes) = zip.read_entry(&page_path, "XPS") {
            let blocks = parse_xps_page(&decode_text_auto(&bytes))?;
            if !blocks.is_empty() {
                chapters.push(Chapter {
                    title: format!("Página {}", idx + 1),
                    page_index: Some(idx),
                    blocks,
                });
            }
        }
    }
    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: "XPS" });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Xps,
        metadata,
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

fn parse_docx_xml(xml: &str) -> Result<Vec<Block>, BookError> {
    let mut reader = Reader::from_str(xml);
    let mut blocks = Vec::new();
    let mut in_p = false;
    let mut in_t = false;
    let mut heading_level: Option<u8> = None;
    let mut para_buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_tag(e.name().as_ref()).as_str() {
                "p" => {
                    in_p = true;
                    heading_level = None;
                    para_buf.clear();
                }
                "t" if in_p => in_t = true,
                "pstyle" if in_p => heading_level = detect_docx_heading(&e, &reader),
                _ => {}
            },
            Ok(Event::Empty(e)) if in_p => match local_tag(e.name().as_ref()).as_str() {
                "pstyle" => heading_level = detect_docx_heading(&e, &reader),
                "tab" => para_buf.push('\t'),
                "br" | "cr" => para_buf.push('\n'),
                _ => {}
            },
            Ok(Event::Text(e)) if in_p && in_t => {
                if let Some(txt) = text_unescaped(&e) {
                    para_buf.push_str(&txt);
                }
            }
            Ok(Event::End(e)) => match local_tag(e.name().as_ref()).as_str() {
                "t" => in_t = false,
                "p" => {
                    in_p = false;
                    let text = collapse_ws(&para_buf);
                    if !text.is_empty() {
                        blocks.push(match heading_level {
                            Some(level) => Block::Heading { level, text },
                            None => Block::Paragraph(text),
                        });
                    }
                    para_buf.clear();
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(BookError::ParseFailure {
                    format: "DOCX",
                    detail: format!("error XML en word/document.xml: {err}"),
                });
            }
            _ => {}
        }
    }
    Ok(blocks)
}

fn detect_docx_heading(e: &BytesStart<'_>, reader: &Reader<&[u8]>) -> Option<u8> {
    let val = attr_value(e, reader, &["val"])?;
    let lower = val.to_ascii_lowercase();
    if lower == "title" {
        return Some(1);
    }
    if let Some(rest) = lower.strip_prefix("heading") {
        return Some(rest.trim().parse::<u8>().unwrap_or(1).clamp(1, 6));
    }
    None
}

fn parse_odt_xml(xml: &str) -> Result<Vec<Block>, BookError> {
    let mut reader = Reader::from_str(xml);
    let mut blocks = Vec::new();
    let mut in_text_block = false;
    let mut heading_level: Option<u8> = None;
    let mut list_depth = 0usize;
    let mut buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match local_tag(e.name().as_ref()).as_str() {
                "list-item" => list_depth += 1,
                "h" => {
                    in_text_block = true;
                    let lvl = attr_value(&e, &reader, &["outline-level"])
                        .and_then(|s| s.parse::<u8>().ok())
                        .unwrap_or(1)
                        .clamp(1, 6);
                    heading_level = Some(lvl);
                    buf.clear();
                }
                "p" => {
                    in_text_block = true;
                    heading_level = None;
                    buf.clear();
                }
                _ => {}
            },
            Ok(Event::Empty(e)) if in_text_block => match local_tag(e.name().as_ref()).as_str() {
                "s" => {
                    let count = attr_value(&e, &reader, &["c"])
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(64);
                    for _ in 0..count {
                        buf.push(' ');
                    }
                }
                "tab" => buf.push('\t'),
                "line-break" => buf.push('\n'),
                _ => {}
            },
            Ok(Event::Text(e)) if in_text_block => {
                if let Some(txt) = text_unescaped(&e) {
                    buf.push_str(&txt);
                }
            }
            Ok(Event::End(e)) => match local_tag(e.name().as_ref()).as_str() {
                "list-item" => list_depth = list_depth.saturating_sub(1),
                "h" | "p" => {
                    in_text_block = false;
                    let text = collapse_ws(&buf);
                    if !text.is_empty() {
                        if let Some(level) = heading_level {
                            blocks.push(Block::Heading { level, text });
                        } else if list_depth > 0 {
                            blocks.push(Block::ListItem(text));
                        } else {
                            blocks.push(Block::Paragraph(text));
                        }
                    }
                    buf.clear();
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(BookError::ParseFailure {
                    format: "ODT",
                    detail: format!("error XML en content.xml: {err}"),
                });
            }
            _ => {}
        }
    }
    Ok(blocks)
}

fn discover_xps_pages(zip: &ZipArchive<'_>) -> Vec<String> {
    let mut pages = Vec::new();
    if let Ok(fdseq) = zip.read_entry("FixedDocumentSequence.fdseq", "XPS") {
        let xml = decode_text_auto(&fdseq);
        for fdoc_src in collect_attr_sources(&xml, "DocumentReference", "Source") {
            let fdoc_path = fdoc_src.trim_start_matches('/').to_owned();
            let fdoc_dir = fdoc_path.rsplit_once('/').map_or("", |(d, _)| d);
            if let Ok(fdoc_bytes) = zip.read_entry(&fdoc_path, "XPS") {
                let fdoc_xml = decode_text_auto(&fdoc_bytes);
                for page_src in collect_attr_sources(&fdoc_xml, "PageContent", "Source") {
                    pages.push(resolve_zip_path(fdoc_dir, &page_src));
                }
            }
        }
    }
    if pages.is_empty() {
        pages = zip
            .entry_names()
            .into_iter()
            .filter(|n| n.to_ascii_lowercase().ends_with(".fpage"))
            .map(ToOwned::to_owned)
            .collect();
        pages.sort_by(|a, b| natural_cmp(a, b));
    }
    pages
}

fn collect_attr_sources(xml: &str, elem: &str, attr_name: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                if local_tag(e.name().as_ref()).eq_ignore_ascii_case(elem) {
                    if let Some(v) = attr_value(&e, &reader, &[attr_name]) {
                        out.push(v);
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn parse_xps_page(xml: &str) -> Result<Vec<Block>, BookError> {
    let mut reader = Reader::from_str(xml);
    let mut lines = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                if local_tag(e.name().as_ref()) == "glyphs" {
                    if let Some(txt) = attr_value(&e, &reader, &["UnicodeString"]) {
                        let clean = collapse_ws(&txt);
                        if !clean.is_empty() {
                            lines.push(clean);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(BookError::ParseFailure {
                    format: "XPS",
                    detail: format!("error XML en página XPS: {err}"),
                });
            }
            _ => {}
        }
    }
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![Block::Paragraph(lines.join("\n"))])
}
