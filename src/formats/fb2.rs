use std::collections::HashMap;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::encoding::{collapse_ws, decode_text_auto};
use crate::formats::fallback_title;
use crate::formats::xml_helpers::{attr_value, local_tag, text_unescaped};
use crate::model::{
    Block, Book, BookError, BookFormat, BookMetadata, Chapter, PageImage, ViewMode, VisualPageRef,
    VisualPageSource,
};

enum Fb2Item {
    Block(Block),
    ImageRef(String),
}

struct Fb2ChapterBuf {
    title: Option<String>,
    items: Vec<Fb2Item>,
}

pub fn load_fb2(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let xml = decode_text_auto(data);
    let mut reader = Reader::from_str(&xml);
    reader.config_mut().trim_text(false);

    let mut metadata = BookMetadata::default();
    let mut chapters_buf: Vec<Fb2ChapterBuf> = Vec::new();
    let mut binaries: HashMap<String, PageImage> = HashMap::new();
    let mut cover_ids: Vec<String> = Vec::new();

    let mut stack: Vec<String> = Vec::new();
    let mut current_text = String::new();
    let mut author_parts: Vec<String> = Vec::new();
    let mut annotation_buf = String::new();
    let mut binary_id: Option<String> = None;
    let mut binary_buf = String::new();
    let mut in_title_block = false;
    let mut title_lines: Vec<String> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = local_tag(e.name().as_ref());
                match tag.as_str() {
                    "section" if in_tag(&stack, "body") => {
                        chapters_buf.push(Fb2ChapterBuf {
                            title: None,
                            items: Vec::new(),
                        });
                    }
                    "title" if in_tag(&stack, "section") => {
                        in_title_block = true;
                        title_lines.clear();
                    }
                    "author" if in_tag(&stack, "title-info") => author_parts.clear(),
                    "binary" => {
                        binary_id = attr_value(&e, &reader, &["id"]);
                        binary_buf.clear();
                    }
                    "p" | "v" | "subtitle" | "book-title" | "lang" | "first-name"
                    | "middle-name" | "last-name" => current_text.clear(),
                    "image" => handle_fb2_image(
                        &e,
                        &reader,
                        &stack,
                        &mut chapters_buf,
                        &mut cover_ids,
                    ),
                    _ => {}
                }
                stack.push(tag);
            }
            Ok(Event::Empty(e)) => {
                let tag = local_tag(e.name().as_ref());
                if tag == "empty-line" && in_tag(&stack, "body") {
                    push_fb2_item(&mut chapters_buf, Fb2Item::Block(Block::Separator));
                } else if tag == "image" {
                    handle_fb2_image(&e, &reader, &stack, &mut chapters_buf, &mut cover_ids);
                }
            }
            Ok(Event::Text(e)) => {
                let txt = text_unescaped(&e).ok_or_else(|| BookError::ParseFailure {
                    format: "FB2",
                    detail: "texto XML inválido".to_owned(),
                })?;
                if binary_id.is_some() {
                    binary_buf.push_str(&txt);
                } else {
                    current_text.push_str(&txt);
                }
            }
            Ok(Event::CData(e)) => {
                let txt = String::from_utf8_lossy(e.as_ref()).into_owned();
                if binary_id.is_some() {
                    binary_buf.push_str(&txt);
                } else {
                    current_text.push_str(&txt);
                }
            }
            Ok(Event::End(e)) => {
                let tag = local_tag(e.name().as_ref());
                stack.pop();
                handle_fb2_end(
                    &tag,
                    &stack,
                    &mut current_text,
                    &mut metadata,
                    &mut author_parts,
                    &mut annotation_buf,
                    &mut in_title_block,
                    &mut title_lines,
                    &mut chapters_buf,
                    &mut binary_id,
                    &mut binary_buf,
                    &mut binaries,
                );
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(BookError::ParseFailure {
                    format: "FB2",
                    detail: format!("error XML en FB2: {err}"),
                });
            }
            _ => {}
        }
    }

    finalize_fb2(path, metadata, chapters_buf, binaries, cover_ids)
}

#[allow(clippy::too_many_arguments)]
fn handle_fb2_end(
    tag: &str,
    stack: &[String],
    current_text: &mut String,
    metadata: &mut BookMetadata,
    author_parts: &mut Vec<String>,
    annotation_buf: &mut String,
    in_title_block: &mut bool,
    title_lines: &mut Vec<String>,
    chapters_buf: &mut Vec<Fb2ChapterBuf>,
    binary_id: &mut Option<String>,
    binary_buf: &mut String,
    binaries: &mut HashMap<String, PageImage>,
) {
    match tag {
        "book-title" if in_tag(stack, "title-info") => {
            let t = collapse_ws(current_text);
            if !t.is_empty() {
                metadata.title = t;
            }
        }
        "lang" if in_tag(stack, "title-info") => {
            let l = collapse_ws(current_text);
            if !l.is_empty() {
                metadata.language = Some(l);
            }
        }
        "first-name" | "middle-name" | "last-name" if in_tag(stack, "author") => {
            let part = collapse_ws(current_text);
            if !part.is_empty() {
                author_parts.push(part);
            }
        }
        "author" if in_tag(stack, "title-info") => {
            if !author_parts.is_empty() && metadata.author.is_none() {
                metadata.author = Some(author_parts.join(" "));
            }
        }
        "annotation" if in_tag(stack, "title-info") => {
            let ann = collapse_ws(annotation_buf);
            if !ann.is_empty() {
                metadata.description = Some(ann);
            }
            annotation_buf.clear();
        }
        "p" if in_tag(stack, "annotation") => {
            let t = collapse_ws(current_text);
            if !t.is_empty() {
                if !annotation_buf.is_empty() {
                    annotation_buf.push('\n');
                }
                annotation_buf.push_str(&t);
            }
        }
        "p" | "v" if in_tag(stack, "body") => {
            let t = collapse_ws(current_text);
            if !t.is_empty() {
                if *in_title_block {
                    title_lines.push(t);
                } else if in_tag(stack, "epigraph") || in_tag(stack, "cite") {
                    push_fb2_item(chapters_buf, Fb2Item::Block(Block::Quote(t)));
                } else {
                    push_fb2_item(chapters_buf, Fb2Item::Block(Block::Paragraph(t)));
                }
            }
        }
        "subtitle" if in_tag(stack, "body") => {
            let t = collapse_ws(current_text);
            if !t.is_empty() {
                push_fb2_item(
                    chapters_buf,
                    Fb2Item::Block(Block::Heading { level: 2, text: t }),
                );
            }
        }
        "title" if *in_title_block => {
            *in_title_block = false;
            let joined = title_lines.join(" — ");
            if !joined.is_empty() {
                if let Some(ch) = chapters_buf.last_mut() {
                    if ch.title.is_none() {
                        ch.title = Some(joined.clone());
                    }
                    ch.items.push(Fb2Item::Block(Block::Heading {
                        level: 1,
                        text: joined,
                    }));
                }
            }
        }
        "binary" => {
            if let Some(id) = binary_id.take() {
                if let Some(img) = decode_base64_image(binary_buf) {
                    binaries.insert(id, img);
                }
            }
            binary_buf.clear();
        }
        _ => {}
    }
    current_text.clear();
}

fn handle_fb2_image(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    stack: &[String],
    chapters_buf: &mut Vec<Fb2ChapterBuf>,
    cover_ids: &mut Vec<String>,
) {
    let Some(href) = attr_value(e, reader, &["href", "l:href", "xlink:href"]) else {
        return;
    };
    let id = href.trim_start_matches('#').to_owned();
    if id.is_empty() {
        return;
    }
    if in_tag(stack, "coverpage") {
        cover_ids.push(id);
    } else if in_tag(stack, "body") {
        push_fb2_item(chapters_buf, Fb2Item::ImageRef(id));
    }
}

fn finalize_fb2(
    path: &Path,
    mut metadata: BookMetadata,
    chapters_buf: Vec<Fb2ChapterBuf>,
    binaries: HashMap<String, PageImage>,
    cover_ids: Vec<String>,
) -> Result<Book, BookError> {
    if metadata.title.trim().is_empty() {
        metadata.title = fallback_title(path);
    }
    let mut chapters = Vec::new();
    for (idx, buf) in chapters_buf.into_iter().enumerate() {
        let mut blocks = Vec::new();
        for item in buf.items {
            match item {
                Fb2Item::Block(b) => blocks.push(b),
                Fb2Item::ImageRef(id) => {
                    if let Some(img) = binaries.get(&id) {
                        blocks.push(Block::Image(img.clone()));
                    }
                }
            }
        }
        if !blocks.is_empty() {
            chapters.push(Chapter {
                title: buf.title.unwrap_or_else(|| format!("Sección {}", idx + 1)),
                blocks,
            });
        }
    }
    let visual_pages: Vec<VisualPageRef> = cover_ids
        .into_iter()
        .filter_map(|id| binaries.get(&id))
        .enumerate()
        .map(|(i, img)| VisualPageRef {
            label: format!("Portada {}", i + 1),
            source: VisualPageSource::InMemory(img.clone()),
        })
        .collect();

    if chapters.is_empty() && visual_pages.is_empty() {
        return Err(BookError::EmptyDocument { format: "FB2" });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Fb2,
        metadata,
        chapters,
        visual_pages,
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

fn push_fb2_item(chapters_buf: &mut Vec<Fb2ChapterBuf>, item: Fb2Item) {
    if chapters_buf.is_empty() {
        chapters_buf.push(Fb2ChapterBuf {
            title: None,
            items: Vec::new(),
        });
    }
    if let Some(last) = chapters_buf.last_mut() {
        last.items.push(item);
    }
}

fn decode_base64_image(raw: &str) -> Option<PageImage> {
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = STANDARD.decode(compact).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img.to_rgba8();
    Some(PageImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn in_tag(stack: &[String], name: &str) -> bool {
    stack.iter().any(|s| s == name)
}
