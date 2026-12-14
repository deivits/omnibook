use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BookFormat {
    Epub,
    Pdf,
    Azw,
    Azw3,
    Kfx,
    Mobi,
    Fb2,
    DjVu,
    Html,
    Htm,
    Txt,
    Rtf,
    Doc,
    Docx,
    Odt,
    Cbr,
    Cbz,
    Xps,
    Lit,
    Pdb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatSpec {
    pub format: BookFormat,
    pub extension: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub engine: &'static str,
}

pub const FORMAT_SPECS: [FormatSpec; 20] = [
    FormatSpec {
        format: BookFormat::Epub,
        extension: "epub",
        label: "EPUB",
        category: "eBook",
        engine: "Nativo Rust (ZIP + OPF + XHTML)",
    },
    FormatSpec {
        format: BookFormat::Pdf,
        extension: "pdf",
        label: "PDF",
        category: "Documento fijo",
        engine: "Nativo Rust + pdftoppm/pdftotext",
    },
    FormatSpec {
        format: BookFormat::Azw,
        extension: "azw",
        label: "Kindle AZW",
        category: "eBook",
        engine: "Nativo Rust (PalmDB/MOBI)",
    },
    FormatSpec {
        format: BookFormat::Azw3,
        extension: "azw3",
        label: "Kindle AZW3 (KF8)",
        category: "eBook",
        engine: "Nativo Rust (PalmDB/KF8)",
    },
    FormatSpec {
        format: BookFormat::Kfx,
        extension: "kfx",
        label: "Kindle KFX",
        category: "eBook",
        engine: "Nativo Rust (Ion/Container)",
    },
    FormatSpec {
        format: BookFormat::Mobi,
        extension: "mobi",
        label: "Mobipocket",
        category: "eBook",
        engine: "Nativo Rust (PalmDB/LZ77/HuffCDIC)",
    },
    FormatSpec {
        format: BookFormat::Fb2,
        extension: "fb2",
        label: "FictionBook 2",
        category: "eBook",
        engine: "Nativo Rust (XML)",
    },
    FormatSpec {
        format: BookFormat::DjVu,
        extension: "djvu",
        label: "DjVu",
        category: "Documento fijo",
        engine: "Nativo Rust (IFF85) + ddjvu/djvutxt",
    },
    FormatSpec {
        format: BookFormat::Html,
        extension: "html",
        label: "HTML",
        category: "Web",
        engine: "Nativo Rust (HTML)",
    },
    FormatSpec {
        format: BookFormat::Htm,
        extension: "htm",
        label: "HTM",
        category: "Web",
        engine: "Nativo Rust (HTML)",
    },
    FormatSpec {
        format: BookFormat::Txt,
        extension: "txt",
        label: "Texto plano",
        category: "Texto",
        engine: "Nativo Rust (UTF-8/UTF-16/CP1252)",
    },
    FormatSpec {
        format: BookFormat::Rtf,
        extension: "rtf",
        label: "Rich Text Format",
        category: "Documento",
        engine: "Nativo Rust (RTF)",
    },
    FormatSpec {
        format: BookFormat::Doc,
        extension: "doc",
        label: "Word DOC",
        category: "Oficina",
        engine: "Nativo Rust (OLE2/CFBF) + LibreOffice",
    },
    FormatSpec {
        format: BookFormat::Docx,
        extension: "docx",
        label: "Word DOCX",
        category: "Oficina",
        engine: "Nativo Rust (OOXML)",
    },
    FormatSpec {
        format: BookFormat::Odt,
        extension: "odt",
        label: "OpenDocument ODT",
        category: "Oficina",
        engine: "Nativo Rust (ODF XML)",
    },
    FormatSpec {
        format: BookFormat::Cbr,
        extension: "cbr",
        label: "Comic RAR",
        category: "Cómic",
        engine: "Nativo Rust + bsdtar/7z",
    },
    FormatSpec {
        format: BookFormat::Cbz,
        extension: "cbz",
        label: "Comic ZIP",
        category: "Cómic",
        engine: "Nativo Rust (ZIP + Imagen)",
    },
    FormatSpec {
        format: BookFormat::Xps,
        extension: "xps",
        label: "OpenXPS",
        category: "Documento fijo",
        engine: "Nativo Rust (ZIP + FixedPage XML)",
    },
    FormatSpec {
        format: BookFormat::Lit,
        extension: "lit",
        label: "Microsoft LIT",
        category: "eBook",
        engine: "Nativo Rust (ITOL/ITLS)",
    },
    FormatSpec {
        format: BookFormat::Pdb,
        extension: "pdb",
        label: "Palm Database",
        category: "eBook",
        engine: "Nativo Rust (PalmDOC/zTXT/eReader)",
    },
];

impl BookFormat {
    pub fn from_extension(ext: &str) -> Option<Self> {
        let lower = ext.trim_start_matches('.').to_ascii_lowercase();
        FORMAT_SPECS
            .iter()
            .find(|spec| spec.extension == lower)
            .map(|spec| spec.format)
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|s| s.to_str())
            .and_then(Self::from_extension)
    }

    pub fn spec(self) -> &'static FormatSpec {
        FORMAT_SPECS
            .iter()
            .find(|spec| spec.format == self)
            .expect("all BookFormat variants exist in FORMAT_SPECS")
    }

    pub fn extension(self) -> &'static str {
        self.spec().extension
    }

    pub fn label(self) -> &'static str {
        self.spec().label
    }

    pub fn all() -> &'static [FormatSpec; 20] {
        &FORMAT_SPECS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    ReflowText,
    VisualPages,
    VirtualBook,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookMetadata {
    pub title: String,
    pub author: Option<String>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Heading { level: u8, text: String },
    Paragraph(String),
    Quote(String),
    Code(String),
    ListItem(String),
    Separator,
    Image(PageImage),
}

impl Block {
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Heading { text, .. }
            | Self::Paragraph(text)
            | Self::Quote(text)
            | Self::Code(text)
            | Self::ListItem(text) => Some(text.as_str()),
            Self::Separator | Self::Image(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub title: String,
    pub level: u8,
    pub page_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub title: String,
    pub page_index: Option<usize>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VisualPageSource {
    InMemory(PageImage),
    PdfPage { path: PathBuf, page_number: usize },
    DjVuPage { path: PathBuf, page_number: usize },
    CbzEntry { path: PathBuf, entry_name: String },
    CbrEntry { path: PathBuf, entry_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualPageRef {
    pub label: String,
    pub source: VisualPageSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub chapter_index: usize,
    pub block_index: usize,
    pub page_index: Option<usize>,
    pub snippet: String,
}

#[derive(Debug, Clone)]
pub struct Book {
    pub source_path: PathBuf,
    pub format: BookFormat,
    pub metadata: BookMetadata,
    pub chapters: Vec<Chapter>,
    pub visual_pages: Vec<VisualPageRef>,
    pub toc: Vec<TocEntry>,
    pub preferred_view: ViewMode,
    pub warnings: Vec<String>,
}

impl Book {
    pub fn display_title(&self) -> &str {
        if !self.metadata.title.trim().is_empty() {
            return self.metadata.title.trim();
        }
        self.source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Sin título")
    }

    pub fn full_plain_text(&self) -> String {
        let mut out = String::new();
        for (idx, chapter) in self.chapters.iter().enumerate() {
            if idx > 0 {
                out.push_str("\n\n");
            }
            if !chapter.title.is_empty() {
                out.push_str(&chapter.title);
                out.push_str("\n\n");
            }
            for block in &chapter.blocks {
                if let Some(text) = block.text() {
                    out.push_str(text);
                    out.push('\n');
                }
            }
        }
        out
    }

    pub fn search(&self, query: &str) -> Vec<SearchHit> {
        const MAX_SEARCH_HITS: usize = 250;
        let needle = crate::study::fold_for_search(query.trim());
        if needle.is_empty() {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for (chapter_index, chapter) in self.chapters.iter().enumerate() {
            for (block_index, block) in chapter.blocks.iter().enumerate() {
                let Some(text) = block.text() else { continue };
                if let Some(snippet) = crate::study::find_centered_snippet(text, &needle, 128) {
                    hits.push(SearchHit {
                        chapter_index,
                        block_index,
                        page_index: chapter.page_index,
                        snippet,
                    });
                    if hits.len() >= MAX_SEARCH_HITS {
                        return hits;
                    }
                }
            }
        }
        hits
    }

    pub fn total_words(&self) -> usize {
        self.chapters
            .iter()
            .flat_map(|c| c.blocks.iter())
            .filter_map(Block::text)
            .map(|t| t.split_whitespace().count())
            .sum()
    }
}

#[derive(Debug, Error)]
pub enum BookError {
    #[error("error de E/S en '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("formato no soportado: {0}")]
    UnsupportedFormat(String),
    #[error("archivo o contenedor dañado ({format}): {detail}")]
    CorruptArchive {
        format: &'static str,
        detail: String,
    },
    #[error("el libro {format} está protegido con DRM ({detail})")]
    DrmProtected {
        format: &'static str,
        detail: String,
    },
    #[error("falta la herramienta externa '{tool}' para procesar {format}")]
    MissingExternalTool {
        format: &'static str,
        tool: &'static str,
    },
    #[error("error al analizar {format}: {detail}")]
    ParseFailure {
        format: &'static str,
        detail: String,
    },
    #[error("el documento {format} no contiene texto ni páginas legibles")]
    EmptyDocument { format: &'static str },
}
