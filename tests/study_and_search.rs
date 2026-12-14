#[allow(dead_code)]
mod fixtures;

use omnibook::cli::{parse_args, CliAction};
use omnibook::formats::visual_docs::{parse_pdftohtml_outline, pdf_text_to_page_chapters};
use omnibook::library::{Bookmark, LibraryState};
use omnibook::model::{Block, Book, BookFormat, BookMetadata, Chapter, TocEntry, ViewMode};
use omnibook::study::{
    export_study_notes_to_file, fold_for_search, format_study_notes_markdown, NoteColor, StudyNote,
};
use omnibook::ui::paginator::paginate_book;

use fixtures::TempWorkDir;

#[test]
fn parses_nested_pdf_outline_xml_into_hierarchical_toc_entries() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<pdf2xml>
<page number="1"></page>
<outline>
<item page="2">Portada</item>
<item page="10">INTRODUCCIÓN</item>
<outline>
<item page="10">I. La cuestión vitruviana</item>
<item page="30">II. Datación &amp; fuentes</item>
</outline>
<item page="132">ARQUITECTURA</item>
<outline>
<item page="133">LIBRO I</item>
</outline>
</outline>
</pdf2xml>"#;

    let toc = parse_pdftohtml_outline(xml);
    assert_eq!(
        toc,
        vec![
            TocEntry {
                title: "Portada".to_owned(),
                level: 0,
                page_index: 1,
            },
            TocEntry {
                title: "INTRODUCCIÓN".to_owned(),
                level: 0,
                page_index: 9,
            },
            TocEntry {
                title: "I. La cuestión vitruviana".to_owned(),
                level: 1,
                page_index: 9,
            },
            TocEntry {
                title: "II. Datación & fuentes".to_owned(),
                level: 1,
                page_index: 29,
            },
            TocEntry {
                title: "ARQUITECTURA".to_owned(),
                level: 0,
                page_index: 131,
            },
            TocEntry {
                title: "LIBRO I".to_owned(),
                level: 1,
                page_index: 132,
            },
        ]
    );
}

#[test]
fn pdf_form_feed_text_preserves_page_indices_and_accent_insensitive_centered_search() {
    let raw = "Primera página sobre mecánica clásica.\x0c\
               Segunda página con un texto introductorio largo antes de llegar al concepto clave de Hidrodinámica aplicada en tuberías.\x0c\
               Tercera página con conclusión final.";
    let chapters = pdf_text_to_page_chapters(raw, "Tratado");
    assert_eq!(chapters.len(), 3);
    assert_eq!(chapters[0].page_index, Some(0));
    assert_eq!(chapters[1].page_index, Some(1));
    assert_eq!(chapters[2].page_index, Some(2));

    let book = Book {
        source_path: "tratado.pdf".into(),
        format: BookFormat::Pdf,
        metadata: BookMetadata {
            title: "Tratado".to_owned(),
            ..Default::default()
        },
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    };

    assert_eq!(
        fold_for_search("Hidrodinámica Ágil Ñ"),
        "hidrodinamica agil n"
    );

    // Searching without accents must find "Hidrodinámica" on page 2 (index 1) with centered snippet.
    let hits = book.search("hidrodinamica");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].page_index, Some(1));
    assert!(
        hits[0].snippet.contains("Hidrodinámica"),
        "snippet must center around the match, got: {}",
        hits[0].snippet
    );

    let hits_mecanica = book.search("MECANICA");
    assert_eq!(hits_mecanica.len(), 1);
    assert_eq!(hits_mecanica[0].page_index, Some(0));
}

#[test]
fn paginator_preserves_block_indices_for_virtual_book_search_jumping() {
    let book = Book {
        source_path: "ensayo.epub".into(),
        format: BookFormat::Epub,
        metadata: BookMetadata {
            title: "Ensayo".to_owned(),
            ..Default::default()
        },
        chapters: vec![Chapter {
            title: "Cap 1".to_owned(),
            page_index: None,
            blocks: vec![
                Block::Paragraph("Bloque cero inicial con varias palabras.".to_owned()),
                Block::Paragraph("Bloque uno objetivo SENTINEL_BLOCK_MAP.".to_owned()),
            ],
        }],
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    };

    let pages = paginate_book(&book, 24, 3);
    let target_page = pages
        .iter()
        .find(|p| p.lines.iter().any(|l| l.block_index == Some(1)))
        .expect("paginator must preserve block_index on wrapped lines");
    assert_eq!(target_page.chapter_index, 0);
    assert!(target_page
        .lines
        .iter()
        .any(|l| l.text.contains("SENTINEL_BLOCK_MAP")));
}

#[test]
fn study_notes_persist_backward_compatibly_and_export_obsidian_markdown() {
    let work = TempWorkDir::new("omnibook_study_notes");
    let legacy_json = r#"{
  "theme": "Paper",
  "font_size": 17.0,
  "zoom": 1.0,
  "recent": [
    {
      "path": "/tmp/meditaciones.epub",
      "title": "Meditaciones",
      "format_ext": "epub",
      "chapter_index": 1,
      "page_index": 3,
      "bookmarks": []
    }
  ]
}"#;
    let state_path = work.write("state.json", legacy_json.as_bytes());
    let mut lib = LibraryState::load_from(&state_path);
    let book_path = std::path::Path::new("/tmp/meditaciones.epub");
    assert!(lib.notes_for(book_path).is_empty());

    let id1 = lib.add_note(
        book_path,
        StudyNote {
            id: 0,
            chapter_index: 1,
            page_index: 3,
            block_index: Some(2),
            quote: "La felicidad de tu vida depende de la calidad de tus pensamientos.".to_owned(),
            note: "Aplicar esto en la rutina diaria de estudio.".to_owned(),
            color: NoteColor::Amber,
            created_at: "2026-12-13".to_owned(),
        },
    );
    assert!(id1 > 0);
    assert_eq!(lib.notes_for(book_path).len(), 1);
    assert_eq!(
        lib.note_for_block(book_path, 1, 2).map(|n| n.color),
        Some(NoteColor::Amber)
    );

    assert!(lib.update_note(
        book_path,
        id1,
        "Reflexión actualizada sobre foco estoico.".to_owned(),
        NoteColor::Cobalt,
    ));
    assert_eq!(lib.notes_for(book_path)[0].color, NoteColor::Cobalt);

    lib.save_to(&state_path).expect("save study notes");
    let reloaded = LibraryState::load_from(&state_path);
    assert_eq!(reloaded.notes_for(book_path).len(), 1);
    assert_eq!(
        reloaded.notes_for(book_path)[0].note,
        "Reflexión actualizada sobre foco estoico."
    );

    let bookmarks = vec![Bookmark {
        label: "Libro II".to_owned(),
        chapter_index: 1,
        page_index: 3,
    }];
    let md = format_study_notes_markdown(
        "Meditaciones",
        Some("Marco Aurelio"),
        book_path,
        &bookmarks,
        reloaded.notes_for(book_path),
        "2026-12-13",
    );
    assert!(md.starts_with("---\n"));
    assert!(md.contains("book: \"Meditaciones\""));
    assert!(md.contains("author: \"Marco Aurelio\""));
    assert!(md.contains("> La felicidad de tu vida depende de la calidad de tus pensamientos."));
    assert!(md.contains("Reflexión actualizada sobre foco estoico."));
    assert!(md.contains("Libro II"));

    let export_path = work.file("exports/meditaciones_notas.md");
    export_study_notes_to_file(&export_path, &md).expect("export md atomically");
    assert_eq!(std::fs::read_to_string(&export_path).unwrap(), md);

    assert!(lib.remove_note(book_path, id1));
    assert!(lib.notes_for(book_path).is_empty());

    let args: Vec<String> = ["omnibook", "--export-notes", "libro.epub"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        parse_args(args),
        Ok(CliAction::ExportNotes("libro.epub".into()))
    );
}
