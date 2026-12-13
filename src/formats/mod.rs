use std::path::Path;

use crate::model::{Book, BookError, BookFormat, PageImage, VisualPageSource};

pub fn detect_format(path: &Path, bytes: &[u8]) -> Option<BookFormat> {
    if let Some(fmt) = BookFormat::from_path(path) {
        return Some(fmt);
    }
    if bytes.starts_with(b"%PDF-") {
        return Some(BookFormat::Pdf);
    }
    if bytes.starts_with(b"AT&TFORM") {
        return Some(BookFormat::DjVu);
    }
    if bytes.starts_with(b"ITOLITLS") {
        return Some(BookFormat::Lit);
    }
    if bytes.starts_with(b"{\\rtf") {
        return Some(BookFormat::Rtf);
    }
    None
}

pub fn open_book(path: &Path) -> Result<Book, BookError> {
    let _ = path;
    Err(BookError::UnsupportedFormat(
        "format parsers pending Workstream A".to_owned(),
    ))
}

pub fn render_visual_page(source: &VisualPageSource, dpi: u16) -> Result<PageImage, BookError> {
    let _ = dpi;
    match source {
        VisualPageSource::InMemory(img) => Ok(img.clone()),
        VisualPageSource::PdfPage { .. } | VisualPageSource::DjVuPage { .. } => {
            Err(BookError::ParseFailure {
                format: "Visual",
                detail: "renderer pending Workstream A".to_owned(),
            })
        }
    }
}

pub fn external_tool_status() -> Vec<(&'static str, bool)> {
    Vec::new()
}
