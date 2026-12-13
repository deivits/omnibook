use std::collections::HashMap;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::container::zip_reader::ZipArchive;
use crate::encoding::{collapse_ws, decode_text_auto, html_to_blocks, natural_cmp};
use crate::formats::fallback_title;
use crate::formats::xml_helpers::{
    assign_meta_field, attr_value, local_tag, percent_decode, resolve_zip_path, text_unescaped,
};
use crate::model::{Block, Book, BookError, BookFormat, BookMetadata, Chapter, ViewMode};

pub use super::fb2::load_fb2;
pub use super::xml_office::{load_docx, load_odt, load_xps};

pub fn load_epub(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let zip = ZipArchive::parse(data, "EPUB")?;
    let mut metadata = BookMetadata::default();
    let mut chapters = Vec::new();
    let mut warnings = Vec::new();

    if let Ok(container) = zip.read_entry("META-INF/container.xml", "EPUB") {
        if let Some(opf_path) = parse_container_rootfile(&decode_text_auto(&container)) {
            if let Ok(opf_bytes) = zip.read_entry(&opf_path, "EPUB") {
                let opf = parse_opf(&decode_text_auto(&opf_bytes));
                metadata = opf.metadata;
                let opf_dir = opf_path.rsplit_once('/').map_or("", |(d, _)| d);
                for idref in &opf.spine {
                    let Some(href) = opf.manifest.get(idref) else {
                        continue;
                    };
                    let entry_path = resolve_zip_path(opf_dir, &percent_decode(href));
                    match zip.read_entry(&entry_path, "EPUB") {
                        Ok(html_bytes) => push_html_chapter(&mut chapters, &html_bytes),
                        Err(_) => warnings.push(format!("Falta '{entry_path}' del spine EPUB")),
                    }
                }
            }
        }
    }

    if chapters.is_empty() {
        let mut html_entries: Vec<String> = zip
            .entry_names()
            .into_iter()
            .filter(|n| {
                let lower = n.to_ascii_lowercase();
                lower.ends_with(".xhtml") || lower.ends_with(".html") || lower.ends_with(".htm")
            })
            .map(ToOwned::to_owned)
            .collect();
        html_entries.sort_by(|a, b| natural_cmp(a, b));
        for entry in html_entries {
            if let Ok(html_bytes) = zip.read_entry(&entry, "EPUB") {
                push_html_chapter(&mut chapters, &html_bytes);
            }
        }
    }

    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: "EPUB" });
    }
    if metadata.title.trim().is_empty() {
        metadata.title = fallback_title(path);
    }

    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Epub,
        metadata,
        chapters,
        visual_pages: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings,
    })
}

fn push_html_chapter(chapters: &mut Vec<Chapter>, html_bytes: &[u8]) {
    let html = decode_text_auto(html_bytes);
    let (ch_title, blocks) = html_to_blocks(&html);
    if !blocks.is_empty() {
        let heading = blocks.iter().find_map(|b| match b {
            Block::Heading { text, .. } => Some(text.clone()),
            _ => None,
        });
        let title = heading
            .or(ch_title)
            .unwrap_or_else(|| format!("Capítulo {}", chapters.len() + 1));
        chapters.push(Chapter { title, blocks });
    }
}

struct OpfData {
    metadata: BookMetadata,
    manifest: HashMap<String, String>,
    spine: Vec<String>,
}

fn parse_container_rootfile(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if local_tag(e.name().as_ref()) == "rootfile" => {
                if let Some(path) = attr_value(&e, &reader, &["full-path"]) {
                    return Some(path);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    None
}

fn parse_opf(xml: &str) -> OpfData {
    let mut reader = Reader::from_str(xml);
    let mut metadata = BookMetadata::default();
    let mut manifest = HashMap::new();
    let mut spine = Vec::new();
    let mut active_meta: Option<String> = None;
    let mut buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_tag(e.name().as_ref());
                match tag.as_str() {
                    "title" | "creator" | "language" | "publisher" | "description" => {
                        active_meta = Some(tag);
                        buf.clear();
                    }
                    "item" => {
                        if let (Some(id), Some(href)) = (
                            attr_value(&e, &reader, &["id"]),
                            attr_value(&e, &reader, &["href"]),
                        ) {
                            manifest.insert(id, href);
                        }
                    }
                    "itemref" => {
                        if let Some(idref) = attr_value(&e, &reader, &["idref"]) {
                            spine.push(idref);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = local_tag(e.name().as_ref());
                if tag == "item" {
                    if let (Some(id), Some(href)) = (
                        attr_value(&e, &reader, &["id"]),
                        attr_value(&e, &reader, &["href"]),
                    ) {
                        manifest.insert(id, href);
                    }
                } else if tag == "itemref" {
                    if let Some(idref) = attr_value(&e, &reader, &["idref"]) {
                        spine.push(idref);
                    }
                }
            }
            Ok(Event::Text(e)) if active_meta.is_some() => {
                if let Some(txt) = text_unescaped(&e) {
                    buf.push_str(&txt);
                }
            }
            Ok(Event::End(e)) => {
                let tag = local_tag(e.name().as_ref());
                if active_meta.as_deref() == Some(tag.as_str()) {
                    assign_meta_field(&mut metadata, &tag, &collapse_ws(&buf));
                    active_meta = None;
                    buf.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    OpfData {
        metadata,
        manifest,
        spine,
    }
}
