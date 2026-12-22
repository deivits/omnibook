use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::container::cfbf::is_cfbf_bytes;
use crate::container::zip_reader::{is_zip_bytes, ZipArchive};
use crate::encoding::{decode_text_auto, natural_cmp};
use crate::model::{Block, Book, BookError, BookFormat, Chapter, PageImage, VisualPageSource};

mod comics_render;
mod fb2;
mod huffcdic;
pub mod kfx_lit;
pub mod kindle_palm;
pub mod legacy_word;
mod lit;
mod pdf_structure;
pub mod text_based;
pub mod visual_docs;
pub mod xml_books;
mod xml_helpers;
mod xml_office;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn detect_format(path: &Path, bytes: &[u8]) -> Option<BookFormat> {
    if let Some(fmt) = BookFormat::from_path(path) {
        return Some(fmt);
    }
    if bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|w| w == b"%PDF-")
    {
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
    if is_cfbf_bytes(bytes) {
        return Some(BookFormat::Doc);
    }
    if bytes.len() >= 68 {
        match &bytes[60..68] {
            b"BOOKMOBI" => return Some(BookFormat::Mobi),
            b"TEXtREAd" | b"zTXTGPlm" | b"PNRdPPrs" | b"DataPPrs" => return Some(BookFormat::Pdb),
            _ => {}
        }
    }
    if bytes.starts_with(&[0xE0, 0x01, 0x00, 0xEA])
        || bytes.starts_with(b"CONT")
        || bytes.starts_with(b"\xEA DRMION")
    {
        return Some(BookFormat::Kfx);
    }
    if is_zip_bytes(bytes) {
        if let Some(fmt) = sniff_zip_format(bytes) {
            return Some(fmt);
        }
    }
    let head = decode_text_auto(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    if head.contains("<fictionbook") {
        return Some(BookFormat::Fb2);
    }
    if head.contains("<!doctype html") || head.contains("<html") {
        return Some(BookFormat::Html);
    }
    None
}

fn sniff_zip_format(bytes: &[u8]) -> Option<BookFormat> {
    let zip = ZipArchive::parse(bytes, "ZIP").ok()?;
    let names = zip.entry_names();
    let has = |target: &str| names.iter().any(|n| n.eq_ignore_ascii_case(target));
    if has("META-INF/container.xml")
        || zip
            .read_entry("mimetype", "ZIP")
            .ok()
            .is_some_and(|m| String::from_utf8_lossy(&m).contains("epub"))
    {
        return Some(BookFormat::Epub);
    }
    if has("word/document.xml") {
        return Some(BookFormat::Docx);
    }
    if has("content.xml")
        && (has("META-INF/manifest.xml")
            || zip
                .read_entry("mimetype", "ZIP")
                .ok()
                .is_some_and(|m| String::from_utf8_lossy(&m).contains("opendocument")))
    {
        return Some(BookFormat::Odt);
    }
    if has("FixedDocumentSequence.fdseq")
        || names.iter().any(|n| {
            n.to_ascii_lowercase().ends_with(".fpage") || n.to_ascii_lowercase().ends_with(".fdoc")
        })
    {
        return Some(BookFormat::Xps);
    }
    if names
        .iter()
        .any(|n| comics_render::is_supported_image(Path::new(n)))
    {
        return Some(BookFormat::Cbz);
    }
    None
}

pub fn open_book(path: &Path) -> Result<Book, BookError> {
    let data = std::fs::read(path).map_err(|source| BookError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let format = detect_format(path, &data)
        .ok_or_else(|| BookError::UnsupportedFormat(path.display().to_string()))?;

    match format {
        BookFormat::Epub => xml_books::load_epub(path, &data),
        BookFormat::Pdf => visual_docs::load_pdf(path, &data),
        BookFormat::Azw => kindle_palm::load_mobi_family(path, &data, BookFormat::Azw),
        BookFormat::Azw3 => kindle_palm::load_mobi_family(path, &data, BookFormat::Azw3),
        BookFormat::Kfx => kfx_lit::load_kfx(path, &data),
        BookFormat::Mobi => kindle_palm::load_mobi_family(path, &data, BookFormat::Mobi),
        BookFormat::Fb2 => xml_books::load_fb2(path, &data),
        BookFormat::DjVu => visual_docs::load_djvu(path, &data),
        BookFormat::Html => text_based::load_html(path, &data, BookFormat::Html),
        BookFormat::Htm => text_based::load_html(path, &data, BookFormat::Htm),
        BookFormat::Txt => text_based::load_txt(path, &data),
        BookFormat::Rtf => text_based::load_rtf(path, &data),
        BookFormat::Doc => legacy_word::load_doc(path, &data),
        BookFormat::Docx => xml_books::load_docx(path, &data),
        BookFormat::Odt => xml_books::load_odt(path, &data),
        BookFormat::Cbr => visual_docs::load_cbr(path, &data),
        BookFormat::Cbz => visual_docs::load_cbz(path, &data),
        BookFormat::Xps => xml_books::load_xps(path, &data),
        BookFormat::Lit => kfx_lit::load_lit(path, &data),
        BookFormat::Pdb => kindle_palm::load_pdb(path, &data),
    }
}

pub fn open_book_fast(path: &Path) -> Result<Book, BookError> {
    match BookFormat::from_path(path) {
        Some(BookFormat::Pdf) if find_tool("pdftoppm") || crate::android_bridge::is_available() => {
            visual_docs::load_pdf_fast(path)
        }
        Some(BookFormat::Cbz) => comics_render::load_cbz_from_file(path),
        _ => open_book(path),
    }
}

pub fn extract_pdf_chapters(path: &Path, title: &str) -> Vec<Chapter> {
    visual_docs::extract_pdf_chapters(path, title)
}

/// Recursively discovers all supported books inside a mix of files and directories.
pub fn scan_books_in_paths(inputs: &[PathBuf]) -> Vec<PathBuf> {
    const MAX_DEPTH: usize = 12;
    let mut visited_dirs = HashSet::new();
    let mut seen_files = HashSet::new();
    let mut found = Vec::new();

    for input in inputs {
        if input.is_dir() {
            walk_books_dir(
                input,
                0,
                MAX_DEPTH,
                &mut visited_dirs,
                &mut seen_files,
                &mut found,
            );
        } else if input.is_file() && BookFormat::from_path(input).is_some() {
            let key = std::fs::canonicalize(input).unwrap_or_else(|_| input.clone());
            if seen_files.insert(key) {
                found.push(input.clone());
            }
        }
    }

    found.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
    found
}

fn walk_books_dir(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    visited_dirs: &mut HashSet<PathBuf>,
    seen_files: &mut HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    if depth > max_depth {
        return;
    }
    let dir_key = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !visited_dirs.insert(dir_key) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            walk_books_dir(&path, depth + 1, max_depth, visited_dirs, seen_files, out);
        } else if path.is_file() && BookFormat::from_path(&path).is_some() {
            let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen_files.insert(key) {
                out.push(path);
            }
        }
    }
}

pub fn render_visual_page(source: &VisualPageSource, dpi: u16) -> Result<PageImage, BookError> {
    visual_docs::render_visual_page(source, dpi)
}

pub fn external_tool_status() -> Vec<(&'static str, bool)> {
    [
        "pdftoppm",
        "pdftotext",
        "ddjvu",
        "djvutxt",
        "bsdtar",
        "7z",
        "soffice",
        "ebook-convert",
        "zenity",
    ]
    .into_iter()
    .map(|tool| (tool, find_tool(tool)))
    .collect()
}

pub(crate) fn fallback_title(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Sin título")
        .to_owned()
}

pub(crate) fn chapters_from_blocks(blocks: Vec<Block>, default_title: &str) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    let mut current_title = default_title.to_owned();
    let mut current_blocks = Vec::new();

    for block in blocks {
        if let Block::Heading { level: 1, ref text } = block {
            if !current_blocks.is_empty() {
                chapters.push(Chapter {
                    title: current_title,
                    page_index: None,
                    blocks: std::mem::take(&mut current_blocks),
                });
            }
            current_title = text.clone();
        }
        current_blocks.push(block);
    }

    if !current_blocks.is_empty() {
        chapters.push(Chapter {
            title: current_title,
            page_index: None,
            blocks: current_blocks,
        });
    }
    chapters
}

pub(crate) fn find_tool(tool: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(tool);
        if is_executable(&candidate) {
            return true;
        }
    }
    false
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

pub(crate) fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub(crate) struct TempDirGuard {
    dir: PathBuf,
}

impl TempDirGuard {
    pub(crate) fn new(prefix: &str) -> Result<Self, BookError> {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}_{}_{seq}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|source| BookError::Io {
            path: dir.clone(),
            source,
        })?;
        Ok(Self { dir })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
