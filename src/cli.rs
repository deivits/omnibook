use std::fmt::Write;
use std::path::{Path, PathBuf};

use crate::formats::{external_tool_status, open_book};
use crate::library::LibraryState;
use crate::model::{BookError, BookFormat, ViewMode};
use crate::study::{format_study_notes_markdown, today_iso};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    LaunchGui(Option<PathBuf>),
    ListFormats,
    Inspect(PathBuf),
    DumpText(PathBuf),
    ExportNotes(PathBuf),
    ShowHelp,
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<CliAction, String> {
    let mut iter = args.into_iter().skip(1);
    match iter.next().as_deref() {
        None => Ok(CliAction::LaunchGui(None)),
        Some("-h" | "--help") => Ok(CliAction::ShowHelp),
        Some("--formats") => Ok(CliAction::ListFormats),
        Some("--inspect") => iter
            .next()
            .map(|p| CliAction::Inspect(PathBuf::from(p)))
            .ok_or_else(|| "falta la ruta después de --inspect".to_owned()),
        Some("--dump-text") => iter
            .next()
            .map(|p| CliAction::DumpText(PathBuf::from(p)))
            .ok_or_else(|| "falta la ruta después de --dump-text".to_owned()),
        Some("--export-notes") => iter
            .next()
            .map(|p| CliAction::ExportNotes(PathBuf::from(p)))
            .ok_or_else(|| "falta la ruta después de --export-notes".to_owned()),
        Some(path) => Ok(CliAction::LaunchGui(Some(PathBuf::from(path)))),
    }
}

pub fn format_help() -> String {
    [
        "OmniBook — Lector universal de libros digitales y documentos (20 formatos)",
        "",
        "Uso:",
        "  omnibook [ARCHIVO]           Abre la interfaz gráfica (opcionalmente cargando ARCHIVO)",
        "  omnibook --formats           Lista los 20 formatos soportados y herramientas del sistema",
        "  omnibook --inspect <ARCHIVO> Muestra metadatos, capítulos y páginas del libro",
        "  omnibook --dump-text <ARCHIVO> Extrae todo el texto plano del libro a stdout",
        "  omnibook --export-notes <ARCHIVO> Exporta notas y marcadores del libro en Markdown",
        "  omnibook -h, --help          Muestra esta ayuda",
    ]
    .join("\n")
}

pub fn format_supported_list() -> String {
    let mut out = String::from("Formatos soportados por OmniBook (20):\n");
    for spec in BookFormat::all() {
        let _ = writeln!(
            out,
            "  .{:<5} {:<20} [{}] — {}",
            spec.extension, spec.label, spec.category, spec.engine
        );
    }
    out.push_str("\nHerramientas externas del sistema:\n");
    for (tool, available) in external_tool_status() {
        let status = if available {
            "disponible"
        } else {
            "no encontrada"
        };
        let _ = writeln!(out, "  {tool:<15} {status}");
    }
    out
}

pub fn inspect_book_report(path: &Path) -> Result<String, BookError> {
    let book = open_book(path)?;
    let spec = book.format.spec();
    let mut out = String::new();
    let _ = writeln!(out, "Archivo:      {}", book.source_path.display());
    let _ = writeln!(
        out,
        "Formato:      .{} ({}) [{}]",
        spec.extension, spec.label, spec.category
    );
    let _ = writeln!(out, "Motor:        {}", spec.engine);
    let _ = writeln!(out, "Título:       {}", book.display_title());
    if let Some(author) = &book.metadata.author {
        let _ = writeln!(out, "Autor:        {author}");
    }
    if let Some(lang) = &book.metadata.language {
        let _ = writeln!(out, "Idioma:       {lang}");
    }
    if let Some(publisher) = &book.metadata.publisher {
        let _ = writeln!(out, "Editorial:    {publisher}");
    }
    let view = match book.preferred_view {
        ViewMode::ReflowText => "Texto continuo (ReflowText)",
        ViewMode::VisualPages => "Páginas visuales (VisualPages)",
        ViewMode::VirtualBook => "Libro virtual (VirtualBook)",
    };
    let _ = writeln!(out, "Vista:        {view}");
    let _ = writeln!(out, "Capítulos:    {}", book.chapters.len());
    let _ = writeln!(out, "Palabras:     {}", book.total_words());
    let _ = writeln!(out, "Págs. visual: {}", book.visual_pages.len());

    if !book.toc.is_empty() {
        let _ = writeln!(out, "Índice TOC:   {} entradas", book.toc.len());
    }
    if !book.chapters.is_empty() {
        out.push_str("\nÍndice de capítulos:\n");
        for (idx, chapter) in book.chapters.iter().enumerate() {
            let _ = writeln!(out, "  {:>3}. {}", idx + 1, chapter.title);
        }
    }
    if !book.warnings.is_empty() {
        out.push_str("\nAvisos:\n");
        for warning in &book.warnings {
            let _ = writeln!(out, "  - {warning}");
        }
    }
    Ok(out)
}

pub fn dump_book_text(path: &Path) -> Result<String, BookError> {
    let book = open_book(path)?;
    Ok(book.full_plain_text())
}

pub fn export_book_notes_markdown(path: &Path) -> Result<String, BookError> {
    let book = open_book(path)?;
    let lib = LibraryState::load_default();
    let bookmarks = lib.bookmarks_for(path);
    let notes = lib.notes_for(path);
    Ok(format_study_notes_markdown(
        book.display_title(),
        book.metadata.author.as_deref(),
        path,
        bookmarks,
        notes,
        &today_iso(),
    ))
}

pub fn run_cli(action: CliAction) -> i32 {
    match action {
        CliAction::ShowHelp => {
            println!("{}", format_help());
            0
        }
        CliAction::ListFormats => {
            print!("{}", format_supported_list());
            0
        }
        CliAction::Inspect(path) => match inspect_book_report(&path) {
            Ok(report) => {
                print!("{report}");
                0
            }
            Err(err) => {
                eprintln!("Error al inspeccionar '{}': {err}", path.display());
                1
            }
        },
        CliAction::DumpText(path) => match dump_book_text(&path) {
            Ok(text) => {
                println!("{text}");
                0
            }
            Err(err) => {
                eprintln!("Error al extraer texto de '{}': {err}", path.display());
                1
            }
        },
        CliAction::ExportNotes(path) => match export_book_notes_markdown(&path) {
            Ok(md) => {
                print!("{md}");
                0
            }
            Err(err) => {
                eprintln!("Error al exportar notas de '{}': {err}", path.display());
                1
            }
        },
        CliAction::LaunchGui(_) => 0,
    }
}
