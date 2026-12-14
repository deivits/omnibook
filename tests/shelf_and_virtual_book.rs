#[allow(dead_code)]
mod fixtures;
#[path = "shelf_and_virtual_book/portada.rs"]
mod portada;

use omnibook::covers::{
    cover_cache_path, extract_book_cover, load_cached_cover_png, CoverWorker, COVER_MAX_H,
    COVER_MAX_W,
};
use omnibook::formats::{open_book, render_visual_page};
use omnibook::library::LibraryState;
use omnibook::model::{
    Block, Book, BookFormat, BookMetadata, Chapter, PageImage, ViewMode, VisualPageRef,
    VisualPageSource,
};
use omnibook::ui::page_cache::{
    PageTextureCache, MAX_CACHED_COVERS, MAX_CACHED_PAGES, MAX_CACHED_SPREAD_PAGES,
};
use omnibook::ui::page_flip::{compute_leaf_columns, FlipDirection, FlipEvent, PageFlipState};
use omnibook::ui::paginator::{page_to_spread, paginate_book, spread_pages, total_spreads};
use omnibook::ui::virtual_book::VirtualBookState;

use fixtures::binary_books::make_pdf;
use fixtures::{build_zip, make_cbz, tiny_png, TempWorkDir};

fn make_epub_with_cover(png_w: u32, png_h: u32, text: &str) -> Vec<u8> {
    let container = br#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;
    let opf = br#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>Portada EPUB</dc:title>
    <dc:creator>Autora Portada</dc:creator>
    <meta name="cover" content="cover-img"/>
  </metadata>
  <manifest>
    <item id="cover-img" href="images/cover.png" media-type="image/png"/>
    <item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#;
    let ch1 = format!("<html><body><h1>Inicio</h1><p>{text}</p></body></html>");
    let cover_png = tiny_png(png_w, png_h);
    build_zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", container),
        ("OEBPS/content.opf", opf),
        ("OEBPS/images/cover.png", &cover_png),
        ("OEBPS/text/ch1.xhtml", ch1.as_bytes()),
    ])
}

#[test]
fn epub_extracts_cover_image_into_visual_pages_while_keeping_reflow_preferred() {
    let work = TempWorkDir::new("omnibook_epub_cover");
    let epub_path = work.write(
        "covered.epub",
        &make_epub_with_cover(14, 22, "SENTINEL_EPUB_COVER_BODY"),
    );

    let book = open_book(&epub_path).expect("open epub with cover");
    assert_eq!(book.preferred_view, ViewMode::ReflowText);
    assert!(book.full_plain_text().contains("SENTINEL_EPUB_COVER_BODY"));
    assert_eq!(book.visual_pages.len(), 1);

    let img = render_visual_page(&book.visual_pages[0].source, 72).expect("render epub cover");
    assert_eq!((img.width, img.height), (14, 22));
    assert_eq!(img.rgba.len(), (14 * 22 * 4) as usize);
}

#[test]
fn library_adds_and_removes_shelf_books_with_preview_metadata_and_backward_compat() {
    let work = TempWorkDir::new("omnibook_shelf_state");
    let legacy_json = r#"{
  "theme": "Sepia",
  "font_size": 18.0,
  "zoom": 1.0,
  "recent": [
    {
      "path": "/tmp/legacy_book.epub",
      "title": "Libro Antiguo",
      "format_ext": "epub",
      "chapter_index": 4,
      "page_index": 9,
      "bookmarks": [{ "label": "Nota", "chapter_index": 2, "page_index": 1 }]
    }
  ]
}"#;
    let state_path = work.write("state.json", legacy_json.as_bytes());
    let mut state = LibraryState::load_from(&state_path);
    assert_eq!(state.recent.len(), 1);
    assert_eq!(state.recent[0].author, None);
    assert_eq!(state.recent[0].first_page_excerpt, "");
    assert_eq!(state.recent[0].total_pages, 0);
    assert_eq!(state.recent[0].chapter_index, 4);
    assert_eq!(state.recent[0].page_index, 9);
    assert_eq!(state.recent[0].bookmarks.len(), 1);

    let legacy_path = std::path::Path::new("/tmp/legacy_book.epub");
    state.upsert_shelf_book(
        legacy_path,
        "Libro Antiguo Editado",
        Some("Autora Clásica".to_owned()),
        "epub",
        "Primer párrafo de muestra...".to_owned(),
        12,
    );
    assert_eq!(state.recent.len(), 1);
    assert_eq!(state.recent[0].title, "Libro Antiguo Editado");
    assert_eq!(state.recent[0].author.as_deref(), Some("Autora Clásica"));
    assert_eq!(state.recent[0].total_pages, 12);
    assert_eq!(state.recent[0].chapter_index, 4);
    assert_eq!(state.recent[0].page_index, 9);
    assert_eq!(state.recent[0].bookmarks.len(), 1);

    let second_path = work.file("second.txt");
    state.upsert_shelf_book(
        &second_path,
        "Segundo Libro",
        None,
        "txt",
        "Texto inicial".to_owned(),
        3,
    );
    assert_eq!(state.recent.len(), 2);

    assert!(state.remove_book(legacy_path));
    assert!(!state.remove_book(legacy_path));
    assert_eq!(state.recent.len(), 1);
    assert_eq!(state.recent[0].title, "Segundo Libro");
}

#[test]
fn cover_extractor_renders_first_page_for_pdf_and_cbz_and_caches_png_on_disk() {
    let work = TempWorkDir::new("omnibook_cover_cache");
    let cache_dir = work.file("covers");
    let pdf_path = work.write("sample.pdf", &make_pdf("PORTADA_PDF"));
    let cbz_path = work.write("sample.cbz", &make_cbz());

    for path in [&pdf_path, &cbz_path] {
        let summary = extract_book_cover(path, &cache_dir).expect("extract cover");
        let img = summary
            .cover_image
            .expect("visual book must yield cover image");
        assert!(img.width > 0 && img.width <= COVER_MAX_W);
        assert!(img.height > 0 && img.height <= COVER_MAX_H);
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);

        let cached_png = cover_cache_path(&cache_dir, path);
        assert!(cached_png.exists(), "expected cached png at {cached_png:?}");
        let loaded = load_cached_cover_png(&cache_dir, path).expect("load cached png");
        assert_eq!((loaded.width, loaded.height), (img.width, img.height));
    }

    let worker = CoverWorker::new(cache_dir);
    worker.request(cbz_path.clone());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut got = None;
    while std::time::Instant::now() < deadline {
        if let Some(msg) = worker.try_recv() {
            got = Some(msg);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    let (recv_path, recv_res) = got.expect("worker response");
    assert_eq!(recv_path, cbz_path);
    assert!(recv_res.expect("worker success").cover_image.is_some());
}

#[test]
fn cover_extractor_builds_excerpt_for_text_book_without_images() {
    let work = TempWorkDir::new("omnibook_txt_cover");
    let cache_dir = work.file("covers");
    let txt_path = work.write(
        "quijote.txt",
        b"En un lugar de la Mancha, de cuyo nombre no quiero acordarme.",
    );

    let summary = extract_book_cover(&txt_path, &cache_dir).expect("extract txt summary");
    assert!(summary.cover_image.is_none());
    assert!(summary
        .first_page_excerpt
        .contains("En un lugar de la Mancha"));
    assert!(summary.total_pages >= 1);
}

#[test]
fn paginator_splits_chapters_and_maps_recto_verso_spreads() {
    let book = Book {
        source_path: "demo.txt".into(),
        format: BookFormat::Txt,
        metadata: BookMetadata {
            title: "Demo".to_owned(),
            ..Default::default()
        },
        chapters: vec![
            Chapter {
                title: "Capítulo Uno".to_owned(),
                page_index: None,
                blocks: vec![
                    Block::Paragraph(
                        "uno dos tres cuatro cinco seis siete ocho nueve diez once doce trece catorce quince dieciseis diecisiete dieciocho diecinueve veinte"
                            .to_owned(),
                    ),
                    Block::Paragraph(
                        "veintiuno veintidos veintitres veinticuatro veinticinco veintiseis veintisiete veintiocho"
                            .to_owned(),
                    ),
                ],
            },
            Chapter {
                title: "Capítulo Dos".to_owned(),
                page_index: None,
                blocks: vec![Block::Paragraph(
                    "alfa beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau"
                        .to_owned(),
                )],
            },
        ],
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    };

    let pages = paginate_book(&book, 30, 5);
    assert!(pages.len() >= 3);
    for page in &pages {
        assert!(page.lines.len() <= 5);
        for line in &page.lines {
            assert!(line.text.chars().count() <= 30);
        }
    }
    let joined: String = pages
        .iter()
        .flat_map(|p| p.lines.iter())
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    for expected_word in [
        "uno",
        "quince",
        "dieciseis",
        "veintiuno",
        "veintiocho",
        "alfa",
        "lambda",
        "mu",
        "tau",
    ] {
        assert!(
            joined.contains(expected_word),
            "missing word {expected_word}"
        );
    }

    assert_eq!(total_spreads(0), 0);
    assert_eq!(total_spreads(1), 1);
    assert_eq!(total_spreads(4), 3);
    assert_eq!(spread_pages(0, 4), (None, Some(0)));
    assert_eq!(spread_pages(1, 4), (Some(1), Some(2)));
    assert_eq!(spread_pages(2, 4), (Some(3), None));
    assert_eq!(page_to_spread(0), 0);
    assert_eq!(page_to_spread(1), 1);
    assert_eq!(page_to_spread(2), 1);
    assert_eq!(page_to_spread(3), 2);
}

#[test]
fn page_flip_state_machine_handles_click_drag_complete_and_drag_cancel() {
    let mut flip = PageFlipState::default();
    assert!(!flip.is_active());

    flip.start_click(FlipDirection::Forward);
    assert!(flip.is_active());
    let mut event = None;
    for _ in 0..100 {
        if let Some(ev) = flip.advance(0.05) {
            event = Some(ev);
            break;
        }
    }
    assert_eq!(event, Some(FlipEvent::Completed(FlipDirection::Forward)));
    assert!(!flip.is_active());

    flip.begin_drag(FlipDirection::Backward, 0.4);
    flip.update_drag(0.6, 0.4);
    flip.release_drag(0.35);
    let mut complete_ev = None;
    for _ in 0..100 {
        if let Some(ev) = flip.advance(0.05) {
            complete_ev = Some(ev);
            break;
        }
    }
    assert_eq!(
        complete_ev,
        Some(FlipEvent::Completed(FlipDirection::Backward))
    );
    assert!(!flip.is_active());

    flip.begin_drag(FlipDirection::Forward, 0.5);
    flip.update_drag(0.2, 0.5);
    flip.release_drag(0.35);
    let mut cancel_ev = None;
    for _ in 0..100 {
        if let Some(ev) = flip.advance(0.05) {
            cancel_ev = Some(ev);
            break;
        }
    }
    assert_eq!(cancel_ev, Some(FlipEvent::Cancelled));
    assert!(!flip.is_active());
}

#[test]
fn leaf_strip_geometry_interpolates_from_right_edge_to_left_edge_with_lift() {
    let spine_x = 500.0;
    let base_top_y = 100.0;
    let page_w = 300.0;
    let page_h = 420.0;

    let (cols0, back0) = compute_leaf_columns(
        spine_x,
        base_top_y,
        page_w,
        page_h,
        FlipDirection::Forward,
        0.0,
        0.5,
        8,
    );
    assert!(!back0);
    assert_eq!(cols0.len(), 8);
    assert!((cols0.last().unwrap().x1 - (spine_x + page_w)).abs() < 1.0);

    let (cols_mid, _) = compute_leaf_columns(
        spine_x,
        base_top_y,
        page_w,
        page_h,
        FlipDirection::Forward,
        0.5,
        0.5,
        8,
    );
    let outer_mid = cols_mid.last().unwrap();
    assert!((outer_mid.x1 - spine_x).abs() < 1.0);
    assert!(outer_mid.top_y1 < base_top_y);

    let (cols1, back1) = compute_leaf_columns(
        spine_x,
        base_top_y,
        page_w,
        page_h,
        FlipDirection::Forward,
        1.0,
        0.5,
        8,
    );
    assert!(back1);
    assert!((cols1.last().unwrap().x1 - (spine_x - page_w)).abs() < 1.0);
    assert!((cols1.first().unwrap().u0 - 1.0).abs() < 0.01);
    assert!(cols1.last().unwrap().u1.abs() < 0.01);

    let (b_cols0, b_back0) = compute_leaf_columns(
        spine_x,
        base_top_y,
        page_w,
        page_h,
        FlipDirection::Backward,
        0.0,
        0.5,
        8,
    );
    assert!(!b_back0);
    assert!((b_cols0.last().unwrap().x1 - (spine_x - page_w)).abs() < 1.0);
    assert!((b_cols0.first().unwrap().u0 - 1.0).abs() < 0.01);
    assert!(b_cols0.last().unwrap().u1.abs() < 0.01);

    let (b_cols_mid, _) = compute_leaf_columns(
        spine_x,
        base_top_y,
        page_w,
        page_h,
        FlipDirection::Backward,
        0.5,
        0.5,
        8,
    );
    assert!((b_cols_mid.last().unwrap().x1 - spine_x).abs() < 1.0);
    assert!(b_cols_mid.last().unwrap().top_y1 < base_top_y);

    let (b_cols1, b_back1) = compute_leaf_columns(
        spine_x,
        base_top_y,
        page_w,
        page_h,
        FlipDirection::Backward,
        1.0,
        0.5,
        8,
    );
    assert!(b_back1);
    assert!((b_cols1.last().unwrap().x1 - (spine_x + page_w)).abs() < 1.0);
    assert!(b_cols1.first().unwrap().u0.abs() < 0.01);
    assert!((b_cols1.last().unwrap().u1 - 1.0).abs() < 0.01);
}

#[test]
fn page_cache_keeps_covers_on_book_clear_and_virtual_state_routes_modes() {
    assert_eq!(
        (MAX_CACHED_PAGES, MAX_CACHED_SPREAD_PAGES, MAX_CACHED_COVERS),
        (3, 6, 24)
    );
    let ctx = egui::Context::default();
    let mut cache = PageTextureCache::new();
    let img = PageImage {
        width: 4,
        height: 6,
        rgba: vec![200; 96],
    };
    assert!(cache.insert_cover(&ctx, "book_a.pdf", &img).is_some());
    let src = VisualPageSource::InMemory(img);
    let (_, sz) = cache.get_or_load_spread_page(&ctx, 0, &src, 72).unwrap();
    assert_eq!(sz, [4, 6]);
    for i in 1..=MAX_CACHED_SPREAD_PAGES + 1 {
        assert!(cache.get_or_load_spread_page(&ctx, i, &src, 72).is_ok());
    }
    cache.clear_book_textures();
    assert!(cache.get_cover("book_a.pdf").is_some());

    let mut book = open_book(&TempWorkDir::new("vb_cbz").write("a.cbz", &make_cbz())).unwrap();
    book.visual_pages.push(VisualPageRef {
        label: "2".into(),
        source: src,
    });
    assert!(VirtualBookState::uses_visual_spreads(&book));
    let mut vb = VirtualBookState::new();
    vb.reset_for_book(1);
    assert_eq!((vb.spread_index, vb.current_total_spreads(&book)), (1, 2));
    vb.start_flip(FlipDirection::Forward, 2);
    assert!(!vb.flip.is_active());
    vb.start_flip(FlipDirection::Backward, 2);
    assert!(vb.flip.is_active());
}
