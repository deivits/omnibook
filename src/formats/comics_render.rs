use std::path::{Path, PathBuf};
use std::process::Command;

use crate::container::zip_reader::{is_zip_bytes, ZipArchive};
use crate::encoding::natural_cmp;
use crate::formats::{fallback_title, find_tool, TempDirGuard};
use crate::model::{
    Book, BookError, BookFormat, BookMetadata, PageImage, ViewMode, VisualPageRef, VisualPageSource,
};

const IMAGE_EXTS: [&str; 8] = ["png", "jpg", "jpeg", "bmp", "tif", "tiff", "ppm", "pgm"];

pub fn load_cbz(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    load_zip_comic(path, data, BookFormat::Cbz)
}

pub fn load_cbr(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    if is_zip_bytes(data) {
        return load_zip_comic(path, data, BookFormat::Cbr);
    }
    let temp = TempDirGuard::new("omnibook_cbr")?;
    extract_cbr_archive(path, temp.path())?;

    let mut files = Vec::new();
    collect_files_recursive(temp.path(), &mut files);
    files.retain(|p| is_supported_image(p));
    files.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));

    let mut visual_pages = Vec::new();
    for (idx, img_path) in files.into_iter().enumerate() {
        let bytes = std::fs::read(&img_path).map_err(|source| BookError::Io {
            path: img_path.clone(),
            source,
        })?;
        if let Some(page) = decode_page_image(&bytes) {
            visual_pages.push(VisualPageRef {
                label: format!("Página {}", idx + 1),
                source: VisualPageSource::InMemory(page),
            });
        }
    }
    if visual_pages.is_empty() {
        return Err(BookError::EmptyDocument { format: "CBR" });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Cbr,
        metadata: BookMetadata {
            title: fallback_title(path),
            ..Default::default()
        },
        chapters: Vec::new(),
        visual_pages,
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    })
}

pub fn render_visual_page(source: &VisualPageSource, dpi: u16) -> Result<PageImage, BookError> {
    match source {
        VisualPageSource::InMemory(img) => Ok(img.clone()),
        VisualPageSource::PdfPage { path, page_number } => {
            if !find_tool("pdftoppm") {
                return Err(BookError::MissingExternalTool {
                    format: "PDF",
                    tool: "pdftoppm",
                });
            }
            let temp = TempDirGuard::new("omnibook_pdf_render")?;
            let prefix = temp.path().join("page");
            let page_str = page_number.to_string();
            let dpi_str = dpi.max(36).to_string();
            let status = Command::new("pdftoppm")
                .args([
                    "-png",
                    "-r",
                    &dpi_str,
                    "-f",
                    &page_str,
                    "-l",
                    &page_str,
                    "-singlefile",
                ])
                .arg(path)
                .arg(&prefix)
                .status()
                .map_err(|source| BookError::Io {
                    path: path.clone(),
                    source,
                })?;
            if !status.success() {
                return Err(BookError::ParseFailure {
                    format: "PDF",
                    detail: format!("pdftoppm falló en la página {page_number}"),
                });
            }
            let out_png = temp.path().join("page.png");
            let bytes = std::fs::read(&out_png).map_err(|source| BookError::Io {
                path: out_png,
                source,
            })?;
            decode_page_image(&bytes).ok_or_else(|| BookError::ParseFailure {
                format: "PDF",
                detail: "no se pudo decodificar el PNG renderizado por pdftoppm".to_owned(),
            })
        }
        VisualPageSource::DjVuPage { path, page_number } => {
            if !find_tool("ddjvu") {
                return Err(BookError::MissingExternalTool {
                    format: "DjVu",
                    tool: "ddjvu",
                });
            }
            let temp = TempDirGuard::new("omnibook_djvu_render")?;
            let out_ppm = temp.path().join("page.ppm");
            let page_arg = format!("-page={page_number}");
            let status = Command::new("ddjvu")
                .args(["-format=ppm", &page_arg])
                .arg(path)
                .arg(&out_ppm)
                .status()
                .map_err(|source| BookError::Io {
                    path: path.clone(),
                    source,
                })?;
            if !status.success() {
                return Err(BookError::ParseFailure {
                    format: "DjVu",
                    detail: format!("ddjvu falló en la página {page_number}"),
                });
            }
            let bytes = std::fs::read(&out_ppm).map_err(|source| BookError::Io {
                path: out_ppm,
                source,
            })?;
            decode_page_image(&bytes).ok_or_else(|| BookError::ParseFailure {
                format: "DjVu",
                detail: "no se pudo decodificar el PPM renderizado por ddjvu".to_owned(),
            })
        }
    }
}

fn load_zip_comic(path: &Path, data: &[u8], format: BookFormat) -> Result<Book, BookError> {
    let label = format.label();
    let zip = ZipArchive::parse(data, label)?;
    let mut entries: Vec<String> = zip
        .entry_names()
        .into_iter()
        .filter(|n| is_supported_image(Path::new(n)))
        .map(ToOwned::to_owned)
        .collect();
    entries.sort_by(|a, b| natural_cmp(a, b));

    let mut visual_pages = Vec::new();
    for (idx, name) in entries.into_iter().enumerate() {
        if let Ok(bytes) = zip.read_entry(&name, label) {
            if let Some(page) = decode_page_image(&bytes) {
                visual_pages.push(VisualPageRef {
                    label: format!("Página {}", idx + 1),
                    source: VisualPageSource::InMemory(page),
                });
            }
        }
    }
    if visual_pages.is_empty() {
        return Err(BookError::EmptyDocument { format: label });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format,
        metadata: BookMetadata {
            title: fallback_title(path),
            ..Default::default()
        },
        chapters: Vec::new(),
        visual_pages,
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    })
}

fn extract_cbr_archive(path: &Path, out_dir: &Path) -> Result<(), BookError> {
    if find_tool("bsdtar") {
        let status = Command::new("bsdtar")
            .arg("-xf")
            .arg(path)
            .arg("-C")
            .arg(out_dir)
            .status()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if status.success() {
            return Ok(());
        }
    }
    if find_tool("7z") {
        let out_arg = format!("-o{}", out_dir.display());
        let status = Command::new("7z")
            .args(["x", "-y", &out_arg])
            .arg(path)
            .status()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if status.success() {
            return Ok(());
        }
    }
    if find_tool("unrar") {
        let status = Command::new("unrar")
            .args(["x", "-y"])
            .arg(path)
            .arg(out_dir)
            .status()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if status.success() {
            return Ok(());
        }
    }
    if !find_tool("bsdtar") && !find_tool("7z") && !find_tool("unrar") {
        return Err(BookError::MissingExternalTool {
            format: "CBR",
            tool: "bsdtar",
        });
    }
    Err(BookError::CorruptArchive {
        format: "CBR",
        detail: "no se pudo extraer el archivo CBR".to_owned(),
    })
}

fn decode_page_image(bytes: &[u8]) -> Option<PageImage> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = img.to_rgba8();
    Some(PageImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

pub(crate) fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| IMAGE_EXTS.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}

fn collect_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_files_recursive(&p, out);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }
}
