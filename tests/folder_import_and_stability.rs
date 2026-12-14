#[allow(dead_code)]
mod fixtures;

use omnibook::formats::scan_books_in_paths;
use omnibook::library::LibraryState;
use omnibook::model::{Block, Book, BookFormat, BookMetadata, Chapter, ViewMode};
use omnibook::workers::{PageRenderWorker, RenderPriority};

use fixtures::TempWorkDir;

#[test]
fn folder_scanner_finds_supported_books_recursively_skips_hidden_and_deduplicates() {
    let work = TempWorkDir::new("omnibook_folder_scan");
    let root = work.file("biblioteca");
    let sub_utn = root.join("UTN/Fluidos");
    let sub_novelas = root.join("Novelas");
    let hidden_dir = root.join(".obsidian");
    std::fs::create_dir_all(&sub_utn).unwrap();
    std::fs::create_dir_all(&sub_novelas).unwrap();
    std::fs::create_dir_all(&hidden_dir).unwrap();

    let b1 = root.join("tema_10.pdf");
    let b2 = root.join("tema_2.pdf");
    let b3 = sub_utn.join("apunte.epub");
    let b4 = sub_novelas.join("clasico.mobi");
    let ignored_img = sub_novelas.join("foto.png");
    let ignored_zip = root.join("backup.zip");
    let hidden_book = hidden_dir.join("oculto.pdf");
    let hidden_file = root.join(".borrador.txt");

    for p in [
        &b1,
        &b2,
        &b3,
        &b4,
        &ignored_img,
        &ignored_zip,
        &hidden_book,
        &hidden_file,
    ] {
        std::fs::write(p, b"contenido").unwrap();
    }

    // Passing the folder twice plus a duplicate explicit file must still yield 4 unique books in natural order.
    let found = scan_books_in_paths(&[root.clone(), b2.clone(), root]);
    assert_eq!(found.len(), 4);
    assert!(found.contains(&b1));
    assert!(found.contains(&b2));
    assert!(found.contains(&b3));
    assert!(found.contains(&b4));
    assert!(!found.contains(&ignored_img));
    assert!(!found.contains(&ignored_zip));
    assert!(!found.contains(&hidden_book));
    assert!(!found.contains(&hidden_file));

    // Natural sort puts tema_2.pdf before tema_10.pdf.
    let pos2 = found.iter().position(|p| p == &b2).unwrap();
    let pos10 = found.iter().position(|p| p == &b1).unwrap();
    assert!(pos2 < pos10, "expected natural order: {found:?}");
}

#[test]
fn library_imports_more_than_25_books_from_folder_without_evicting_existing_progress() {
    let work = TempWorkDir::new("omnibook_large_shelf");
    let mut lib = LibraryState::default();

    let first = work.file("libro_0.epub");
    lib.record_open(&first, "Libro 0", "epub");
    lib.update_position(&first, 5, 12);
    lib.toggle_bookmark(&first, "Clave".to_owned(), 5, 12);

    let mut paths = Vec::new();
    for i in 0..45 {
        paths.push(work.file(&format!("libro_{i}.pdf")));
    }
    let added = lib.import_shelf_paths(&paths);
    assert_eq!(added, 45);
    assert_eq!(lib.recent.len(), 46);

    // Importing again reports 0 newly added books and preserves original progress.
    assert_eq!(lib.import_shelf_paths(&paths), 0);
    let kept = lib
        .recent
        .iter()
        .find(|b| b.path == first.to_string_lossy())
        .expect("first book must never be evicted by folder import");
    assert_eq!((kept.chapter_index, kept.page_index), (5, 12));
    assert_eq!(kept.bookmarks.len(), 1);
}

#[test]
fn search_caps_massive_result_sets_so_single_char_queries_stay_instant() {
    let blocks: Vec<Block> = (0..600)
        .map(|i| Block::Paragraph(format!("Párrafo {i} con la palabra arquitectura clásica.")))
        .collect();
    let book = Book {
        source_path: "grande.pdf".into(),
        format: BookFormat::Pdf,
        metadata: BookMetadata {
            title: "Grande".to_owned(),
            ..Default::default()
        },
        chapters: vec![Chapter {
            title: "Todo".to_owned(),
            page_index: Some(0),
            blocks,
        }],
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    };

    let hits = book.search("a");
    assert!(!hits.is_empty());
    assert!(
        hits.len() <= 250,
        "search must cap result count to protect UI responsiveness, got {}",
        hits.len()
    );
}

#[test]
fn render_worker_caps_prefetch_queue_depth_to_prevent_slider_backlog() {
    let worker = PageRenderWorker::new();
    let gen = worker.generation();
    let img = omnibook::model::PageImage {
        width: 2,
        height: 2,
        rgba: vec![255; 16],
    };
    let src = omnibook::model::VisualPageSource::InMemory(img);
    for i in 0..20 {
        worker.request(gen, i, 115, src.clone(), RenderPriority::Prefetch);
    }
    assert!(worker.queued_prefetch_len() <= 4);
}
