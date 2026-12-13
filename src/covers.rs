use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::formats::{open_book, render_visual_page};
use crate::model::{Block, Book, BookError, PageImage};

pub const COVER_MAX_W: u32 = 260;
pub const COVER_MAX_H: u32 = 380;
const EXCERPT_MAX_CHARS: usize = 240;

#[derive(Debug, Clone)]
pub struct CoverSummary {
    pub title: String,
    pub author: Option<String>,
    pub format_ext: String,
    pub first_page_excerpt: String,
    pub total_pages: usize,
    pub cover_image: Option<PageImage>,
}

/// Deterministic 64-bit FNV-1a cache path `<hash>.png` inside `cache_dir`.
pub fn cover_cache_path(cache_dir: &Path, book_path: &Path) -> PathBuf {
    let key = book_path.to_string_lossy();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    cache_dir.join(format!("{hash:016x}.png"))
}

/// Loads a previously cached PNG cover thumbnail from disk if present and valid.
pub fn load_cached_cover_png(cache_dir: &Path, book_path: &Path) -> Option<PageImage> {
    let bytes = fs::read(cover_cache_path(cache_dir, book_path)).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (width, height) = (img.width(), img.height());
    if width == 0 || height == 0 {
        return None;
    }
    Some(PageImage {
        width,
        height,
        rgba: img.into_raw(),
    })
}

/// Opens a book, builds its excerpt/page summary, and extracts/caches its cover thumbnail.
pub fn extract_book_cover(book_path: &Path, cache_dir: &Path) -> Result<CoverSummary, BookError> {
    if is_pdf_path(book_path) {
        if let Some(summary) = extract_pdf_cover_fast(book_path, cache_dir)? {
            return Ok(summary);
        }
    }

    let book = open_book(book_path)?;
    let first_page_excerpt = build_excerpt(&book);
    let total_pages = if !book.visual_pages.is_empty() {
        book.visual_pages.len()
    } else {
        book.chapters.len().max(1)
    };

    let cache_path = cover_cache_path(cache_dir, book_path);
    let cover_image = if is_cache_fresh(&cache_path, book_path) {
        load_cached_cover_png(cache_dir, book_path)
            .or_else(|| render_and_cache_cover(&book, &cache_path))
    } else {
        render_and_cache_cover(&book, &cache_path)
    };

    Ok(CoverSummary {
        title: book.display_title().to_owned(),
        author: book.metadata.author,
        format_ext: book.format.extension().to_owned(),
        first_page_excerpt,
        total_pages,
        cover_image,
    })
}

fn is_pdf_path(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

fn extract_pdf_cover_fast(
    book_path: &Path,
    cache_dir: &Path,
) -> Result<Option<CoverSummary>, BookError> {
    if !book_path.is_file() {
        return Err(BookError::Io {
            path: book_path.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "archivo no encontrado"),
        });
    }
    let cache_path = cover_cache_path(cache_dir, book_path);
    let cover_image = if is_cache_fresh(&cache_path, book_path) {
        load_cached_cover_png(cache_dir, book_path)
    } else {
        let src = crate::model::VisualPageSource::PdfPage {
            path: book_path.to_path_buf(),
            page_number: 1,
        };
        let Ok(raw) = render_visual_page(&src, 72) else {
            return Ok(None);
        };
        let Some(thumb) = downscale_cover(&raw) else {
            return Ok(None);
        };
        let _ = write_png_atomic(&cache_path, &thumb);
        Some(thumb)
    };
    let Some(cover_image) = cover_image else {
        return Ok(None);
    };
    let (title, author, total_pages) = read_pdfinfo_summary(book_path);
    let fallback = book_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Sin título")
        .to_owned();
    Ok(Some(CoverSummary {
        title: title.unwrap_or(fallback),
        author,
        format_ext: "pdf".to_owned(),
        first_page_excerpt: String::new(),
        total_pages,
        cover_image: Some(cover_image),
    }))
}

fn read_pdfinfo_summary(path: &Path) -> (Option<String>, Option<String>, usize) {
    let Ok(out) = std::process::Command::new("pdfinfo").arg(path).output() else {
        return (None, None, 1);
    };
    if !out.status.success() {
        return (None, None, 1);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut title = None;
    let mut author = None;
    let mut pages = 1usize;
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
                pages = n.max(1);
            }
        }
    }
    (title, author, pages)
}

fn build_excerpt(book: &Book) -> String {
    let first_ch_blocks = book.chapters.first().map(|c| c.blocks.as_slice());
    let mut joined = collect_block_text(first_ch_blocks.unwrap_or(&[]));
    if joined.is_empty() {
        for ch in &book.chapters {
            joined = collect_block_text(&ch.blocks);
            if !joined.is_empty() {
                break;
            }
        }
    }
    let clean: String = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    let total_chars = clean.chars().count();
    if total_chars <= EXCERPT_MAX_CHARS {
        return clean;
    }
    let prefix: String = clean.chars().take(EXCERPT_MAX_CHARS - 3).collect();
    format!("{prefix}...")
}

fn collect_block_text(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        if let Some(txt) = block.text() {
            if !txt.trim().is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(txt.trim());
                if out.chars().count() > EXCERPT_MAX_CHARS * 2 {
                    break;
                }
            }
        }
    }
    out
}

fn is_cache_fresh(cache_path: &Path, source_path: &Path) -> bool {
    let Ok(cache_meta) = fs::metadata(cache_path) else {
        return false;
    };
    let Ok(src_meta) = fs::metadata(source_path) else {
        return false;
    };
    match (cache_meta.modified(), src_meta.modified()) {
        (Ok(c_time), Ok(s_time)) => c_time >= s_time,
        _ => false,
    }
}

fn render_and_cache_cover(book: &Book, cache_path: &Path) -> Option<PageImage> {
    let raw = extract_raw_cover_image(book)?;
    let thumb = downscale_cover(&raw)?;
    let _ = write_png_atomic(cache_path, &thumb);
    Some(thumb)
}

fn extract_raw_cover_image(book: &Book) -> Option<PageImage> {
    if let Some(first) = book.visual_pages.first() {
        if let Ok(img) = render_visual_page(&first.source, 72) {
            if img.width > 0 && img.height > 0 {
                return Some(img);
            }
        }
    }
    book.chapters
        .iter()
        .flat_map(|ch| ch.blocks.iter())
        .find_map(|blk| match blk {
            Block::Image(img) if img.width > 0 && img.height > 0 => Some(img.clone()),
            _ => None,
        })
}

fn downscale_cover(img: &PageImage) -> Option<PageImage> {
    let expected = (img.width as usize)
        .checked_mul(img.height as usize)?
        .checked_mul(4)?;
    if img.width == 0 || img.height == 0 || img.rgba.len() != expected {
        return None;
    }
    if img.width <= COVER_MAX_W && img.height <= COVER_MAX_H {
        return Some(img.clone());
    }
    let scale = (COVER_MAX_W as f32 / img.width as f32)
        .min(COVER_MAX_H as f32 / img.height as f32)
        .min(1.0);
    let new_w = ((img.width as f32 * scale).round() as u32).clamp(1, COVER_MAX_W);
    let new_h = ((img.height as f32 * scale).round() as u32).clamp(1, COVER_MAX_H);
    let rgba_buf = RgbaImage::from_raw(img.width, img.height, img.rgba.clone())?;
    let resized =
        DynamicImage::ImageRgba8(rgba_buf).resize_exact(new_w, new_h, FilterType::Triangle);
    let out = resized.to_rgba8();
    Some(PageImage {
        width: out.width(),
        height: out.height(),
        rgba: out.into_raw(),
    })
}

fn write_png_atomic(cache_path: &Path, img: &PageImage) -> Result<(), String> {
    if let Some(parent) = cache_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let rgba_buf = RgbaImage::from_raw(img.width, img.height, img.rgba.clone())
        .ok_or_else(|| "dimensiones de imagen inválidas".to_owned())?;
    let mut png_bytes = Vec::new();
    DynamicImage::ImageRgba8(rgba_buf)
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .map_err(|e| e.to_string())?;

    let mut tmp_os = cache_path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);
    fs::write(&tmp_path, &png_bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, cache_path).map_err(|e| e.to_string())
}

/// Asynchronous background worker for extracting and caching book covers off the UI thread.
pub struct CoverWorker {
    tx: Sender<PathBuf>,
    rx: Receiver<(PathBuf, Result<CoverSummary, String>)>,
}

impl CoverWorker {
    pub fn new(cache_dir: PathBuf) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<PathBuf>();
        let (res_tx, res_rx) = mpsc::channel::<(PathBuf, Result<CoverSummary, String>)>();
        thread::spawn(move || {
            while let Ok(path) = req_rx.recv() {
                let outcome = extract_book_cover(&path, &cache_dir).map_err(|e| e.to_string());
                if res_tx.send((path, outcome)).is_err() {
                    break;
                }
            }
        });
        Self {
            tx: req_tx,
            rx: res_rx,
        }
    }

    pub fn request(&self, path: PathBuf) {
        let _ = self.tx.send(path);
    }

    pub fn try_recv(&self) -> Option<(PathBuf, Result<CoverSummary, String>)> {
        self.rx.try_recv().ok()
    }
}
