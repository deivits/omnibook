use std::path::Path;

use crate::encoding::{collapse_ws, decode_text_auto, html_to_blocks, plain_text_to_chapters};
use crate::formats::kfx_lit::{convert_via_calibre, extract_printable_utf8_runs};
use crate::formats::{chapters_from_blocks, fallback_title, find_subslice, find_tool};
use crate::model::{Book, BookError, BookFormat, BookMetadata, ViewMode};

pub fn load_lit(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    if !data.starts_with(b"ITOLITLS") {
        return Err(BookError::CorruptArchive {
            format: "LIT",
            detail: "firma ITOLITLS no encontrada".to_owned(),
        });
    }
    let has_drm_marker = find_subslice(data, b"/DRMStorage").is_some()
        || find_subslice(data, b"DesEncrypt").is_some();

    let html_blocks = extract_lit_html_blocks(data);
    if !html_blocks.is_empty() {
        let mut title = None;
        let mut combined_blocks = Vec::new();
        for html in html_blocks {
            let (t, blocks) = html_to_blocks(&html);
            if title.is_none() {
                title = t;
            }
            combined_blocks.extend(blocks);
        }
        if !combined_blocks.is_empty() {
            let book_title = title.unwrap_or_else(|| fallback_title(path));
            let chapters = chapters_from_blocks(combined_blocks, &book_title);
            return Ok(Book {
                source_path: path.to_path_buf(),
                format: BookFormat::Lit,
                metadata: BookMetadata {
                    title: book_title,
                    ..Default::default()
                },
                chapters,
                visual_pages: Vec::new(),
                toc: Vec::new(),
                preferred_view: ViewMode::ReflowText,
                warnings: Vec::new(),
            });
        }
    }

    if has_drm_marker {
        return Err(BookError::DrmProtected {
            format: "LIT",
            detail: "sección DRMStorage detectada".to_owned(),
        });
    }

    if find_tool("ebook-convert") {
        if let Some(txt) = convert_via_calibre(path, "omnibook_lit") {
            let title = fallback_title(path);
            let chapters = plain_text_to_chapters(&txt, &title);
            if !chapters.is_empty() {
                return Ok(Book {
                    source_path: path.to_path_buf(),
                    format: BookFormat::Lit,
                    metadata: BookMetadata {
                        title,
                        ..Default::default()
                    },
                    chapters,
                    visual_pages: Vec::new(),
                    toc: Vec::new(),
                    preferred_view: ViewMode::ReflowText,
                    warnings: Vec::new(),
                });
            }
        }
    }

    let fallback_text = extract_printable_utf8_runs(data, &["ITOL", "IFCM", "AOLL"]);
    let title = fallback_title(path);
    let chapters = plain_text_to_chapters(&collapse_ws(&fallback_text), &title);
    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: "LIT" });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Lit,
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

fn extract_lit_html_blocks(data: &[u8]) -> Vec<String> {
    let mut blocks = Vec::new();
    let text = decode_text_auto(data);
    let lower = text.to_ascii_lowercase();
    let mut pos = 0usize;
    while let Some(start_rel) = lower[pos..].find("<html") {
        let start = pos + start_rel;
        if let Some(end_rel) = lower[start..].find("</html>") {
            let end = start + end_rel + "</html>".len();
            blocks.push(text[start..end].to_owned());
            pos = end;
        } else {
            blocks.push(text[start..].to_owned());
            break;
        }
    }
    blocks
}
