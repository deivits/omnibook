use std::path::Path;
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

/// Opens a CBZ directly from disk by reading only the ZIP central directory (zero upfront decoding).
pub(crate) fn load_cbz_from_file(path: &Path) -> Result<Book, BookError> {
    let entries = ZipArchive::list_entries_from_file(path, BookFormat::Cbz.label())?;
    build_lazy_zip_comic(path, entries, BookFormat::Cbz)
}

pub fn load_cbr(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    if is_zip_bytes(data) {
        return load_zip_comic(path, data, BookFormat::Cbr);
    }
    let mut entries = list_cbr_entries(path)?;
    entries.retain(|name| is_supported_image(Path::new(name)));
    entries.sort_by(|a, b| natural_cmp(a, b));

    let visual_pages: Vec<VisualPageRef> = entries
        .into_iter()
        .enumerate()
        .map(|(idx, entry_name)| VisualPageRef {
            label: format!("Página {}", idx + 1),
            source: VisualPageSource::CbrEntry {
                path: path.to_path_buf(),
                entry_name,
            },
        })
        .collect();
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
        toc: Vec::new(),
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    })
}

pub fn render_visual_page(source: &VisualPageSource, dpi: u16) -> Result<PageImage, BookError> {
    match source {
        VisualPageSource::InMemory(img) => Ok(img.clone()),
        VisualPageSource::CbzEntry { path, entry_name } => {
            let bytes = ZipArchive::read_entry_from_file(path, entry_name, "CBZ")?;
            decode_page_image(&bytes).ok_or_else(|| BookError::ParseFailure {
                format: "CBZ",
                detail: format!("no se pudo decodificar la imagen '{entry_name}'"),
            })
        }
        VisualPageSource::CbrEntry { path, entry_name } => {
            let bytes = extract_cbr_entry(path, entry_name)?;
            decode_page_image(&bytes).ok_or_else(|| BookError::ParseFailure {
                format: "CBR",
                detail: format!("no se pudo decodificar la imagen '{entry_name}'"),
            })
        }
        VisualPageSource::PdfPage { path, page_number } => render_pdf_page(path, *page_number, dpi),
        VisualPageSource::DjVuPage { path, page_number } => render_djvu_page(path, *page_number),
    }
}

fn render_pdf_page(path: &Path, page_number: usize, dpi: u16) -> Result<PageImage, BookError> {
    if !find_tool("pdftoppm") {
        if crate::android_bridge::is_available() {
            return crate::android_bridge::render_pdf_page(path, page_number, dpi);
        }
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
            path: path.to_path_buf(),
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

fn render_djvu_page(path: &Path, page_number: usize) -> Result<PageImage, BookError> {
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
            path: path.to_path_buf(),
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

fn load_zip_comic(path: &Path, data: &[u8], format: BookFormat) -> Result<Book, BookError> {
    let zip = ZipArchive::parse(data, format.label())?;
    let entries: Vec<String> = zip
        .entry_names()
        .into_iter()
        .map(ToOwned::to_owned)
        .collect();
    build_lazy_zip_comic(path, entries, format)
}

fn build_lazy_zip_comic(
    path: &Path,
    mut entries: Vec<String>,
    format: BookFormat,
) -> Result<Book, BookError> {
    entries.retain(|n| is_supported_image(Path::new(n)));
    entries.sort_by(|a, b| natural_cmp(a, b));

    let visual_pages: Vec<VisualPageRef> = entries
        .into_iter()
        .enumerate()
        .map(|(idx, entry_name)| VisualPageRef {
            label: format!("Página {}", idx + 1),
            source: VisualPageSource::CbzEntry {
                path: path.to_path_buf(),
                entry_name,
            },
        })
        .collect();
    if visual_pages.is_empty() {
        return Err(BookError::EmptyDocument {
            format: format.label(),
        });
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
        toc: Vec::new(),
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    })
}

fn list_cbr_entries(path: &Path) -> Result<Vec<String>, BookError> {
    if find_tool("bsdtar") {
        let out = Command::new("bsdtar")
            .arg("-tf")
            .arg(path)
            .output()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if out.status.success() {
            let names: Vec<String> = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.ends_with('/'))
                .map(ToOwned::to_owned)
                .collect();
            if !names.is_empty() {
                return Ok(names);
            }
        }
    }
    if find_tool("7z") {
        let out = Command::new("7z")
            .args(["l", "-slt"])
            .arg(path)
            .output()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if out.status.success() {
            let mut names = Vec::new();
            let mut in_entries = false;
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if line.starts_with("----------") {
                    in_entries = true;
                    continue;
                }
                if in_entries {
                    if let Some(rest) = line.strip_prefix("Path = ") {
                        let trimmed = rest.trim();
                        if !trimmed.is_empty() {
                            names.push(trimmed.to_owned());
                        }
                    }
                }
            }
            if !names.is_empty() {
                return Ok(names);
            }
        }
    }
    if find_tool("unrar") {
        let out = Command::new("unrar")
            .arg("lb")
            .arg(path)
            .output()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if out.status.success() {
            let names: Vec<String> = String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(ToOwned::to_owned)
                .collect();
            if !names.is_empty() {
                return Ok(names);
            }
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
        detail: "no se pudo listar el contenido del archivo CBR".to_owned(),
    })
}

fn extract_cbr_entry(path: &Path, entry_name: &str) -> Result<Vec<u8>, BookError> {
    if find_tool("bsdtar") {
        let out = Command::new("bsdtar")
            .arg("-xOf")
            .arg(path)
            .arg(entry_name)
            .output()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if out.status.success() && !out.stdout.is_empty() {
            return Ok(out.stdout);
        }
    }
    if find_tool("7z") {
        let out = Command::new("7z")
            .args(["e", "-so", "-bd"])
            .arg(path)
            .arg(entry_name)
            .output()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if out.status.success() && !out.stdout.is_empty() {
            return Ok(out.stdout);
        }
    }
    if find_tool("unrar") {
        let out = Command::new("unrar")
            .args(["p", "-inul"])
            .arg(path)
            .arg(entry_name)
            .output()
            .map_err(|source| BookError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if out.status.success() && !out.stdout.is_empty() {
            return Ok(out.stdout);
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
        detail: format!("no se pudo extraer '{entry_name}' del archivo CBR"),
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
