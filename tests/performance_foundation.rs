#[allow(dead_code)]
mod fixtures;

use std::time::{Duration, Instant};

use omnibook::container::zip_reader::ZipArchive;
use omnibook::formats::{extract_pdf_chapters, open_book, open_book_fast, render_visual_page};
use omnibook::model::VisualPageSource;
use omnibook::ui::page_cache::{PageLoadStatus, PageTextureCache};
use omnibook::ui::SearchState;
use omnibook::workers::{BookLoadEvent, BookLoadWorker, PageRenderWorker, RenderPriority};

use fixtures::binary_books::make_pdf;
use fixtures::{make_cbr_archive, make_cbz, make_epub, TempWorkDir};

#[test]
fn zip_streaming_reads_single_entry_and_cbz_cbr_stay_lazy_until_rendered() {
    let work = TempWorkDir::new("omnibook_lazy_comics");
    let cbz_path = work.write("lazy.cbz", &make_cbz());
    let cbr_path = make_cbr_archive(&work, "lazy.cbr");

    let names = ZipArchive::list_entries_from_file(&cbz_path, "CBZ").expect("list cbz entries");
    assert_eq!(names.len(), 2);
    let raw_p2 = ZipArchive::read_entry_from_file(&cbz_path, "page_2.png", "CBZ")
        .expect("stream read single zip entry");
    assert!(!raw_p2.is_empty());

    let cbz = open_book_fast(&cbz_path).expect("fast open cbz");
    assert_eq!(cbz.visual_pages.len(), 2);
    assert!(
        matches!(
            cbz.visual_pages[0].source,
            VisualPageSource::CbzEntry { .. }
        ),
        "CBZ must stay lazy (CbzEntry) instead of decoding all pages into RAM"
    );
    let img0 = render_visual_page(&cbz.visual_pages[0].source, 96).expect("render lazy cbz p0");
    let img1 = render_visual_page(&cbz.visual_pages[1].source, 96).expect("render lazy cbz p1");
    assert_eq!((img0.width, img0.height), (6, 4));
    assert_eq!((img1.width, img1.height), (8, 5));

    let cbr = open_book(&cbr_path).expect("open cbr lazily");
    assert_eq!(cbr.visual_pages.len(), 2);
    assert!(
        matches!(
            cbr.visual_pages[0].source,
            VisualPageSource::CbrEntry { .. } | VisualPageSource::CbzEntry { .. }
        ),
        "CBR must stay lazy instead of decoding all pages into RAM"
    );
    let cbr_img = render_visual_page(&cbr.visual_pages[0].source, 96).expect("render lazy cbr p0");
    assert!(cbr_img.width > 0 && cbr_img.height > 0);
}

#[test]
fn fast_pdf_open_defers_text_extraction_while_preserving_visual_pages() {
    let work = TempWorkDir::new("omnibook_fast_pdf");
    let pdf_path = work.write("book.pdf", &make_pdf("SENTINEL_LAZY_PDF_TEXT"));

    let fast = open_book_fast(&pdf_path).expect("open_book_fast pdf");
    assert_eq!(fast.visual_pages.len(), 1);
    assert!(
        fast.chapters.is_empty(),
        "fast interactive PDF open should defer pdftotext extraction off the critical path"
    );

    let chapters = extract_pdf_chapters(&pdf_path, fast.display_title());
    assert!(!chapters.is_empty());
    let joined: String = chapters
        .iter()
        .flat_map(|c| c.blocks.iter())
        .filter_map(|b| b.text())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(joined.contains("SENTINEL_LAZY_PDF_TEXT"));
}

#[test]
fn page_render_worker_prioritizes_visible_and_cancels_stale_generations() {
    let work = TempWorkDir::new("omnibook_render_worker");
    let cbz_path = work.write("worker.cbz", &make_cbz());
    let cbz = open_book_fast(&cbz_path).expect("open cbz");

    let worker = PageRenderWorker::new();
    let gen1 = worker.generation();
    worker.request(
        gen1,
        0,
        96,
        cbz.visual_pages[0].source.clone(),
        RenderPriority::Visible,
    );
    worker.request(
        gen1,
        0,
        96,
        cbz.visual_pages[0].source.clone(),
        RenderPriority::Visible,
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut received = Vec::new();
    while Instant::now() < deadline && received.is_empty() {
        while let Some(res) = worker.try_recv() {
            received.push(res);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].generation, gen1);
    assert_eq!((received[0].page_idx, received[0].dpi), (0, 96));
    let img = received[0].result.as_ref().expect("rendered image");
    assert_eq!((img.width, img.height), (6, 4));

    let gen2 = worker.invalidate();
    assert!(gen2 > gen1);
    worker.request(
        gen1,
        1,
        96,
        cbz.visual_pages[1].source.clone(),
        RenderPriority::Prefetch,
    );
    worker.request(
        gen2,
        1,
        120,
        cbz.visual_pages[1].source.clone(),
        RenderPriority::Visible,
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut got_gen2 = None;
    while Instant::now() < deadline {
        if let Some(res) = worker.try_recv() {
            assert_ne!(res.generation, gen1, "stale generation job must be skipped");
            if res.generation == gen2 {
                got_gen2 = Some(res);
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let res2 = got_gen2.expect("active generation result");
    assert_eq!((res2.page_idx, res2.dpi), (1, 120));
    assert_eq!(
        res2.result.as_ref().map(|i| (i.width, i.height)),
        Ok((8, 5))
    );
}

#[test]
fn book_load_worker_opens_pdf_async_and_enriches_chapters_in_background() {
    let work = TempWorkDir::new("omnibook_book_worker");
    let pdf_path = work.write("async.pdf", &make_pdf("SENTINEL_ASYNC_WORKER_PDF"));

    let worker = BookLoadWorker::new();
    let req_id = worker.request_open(pdf_path);

    let deadline = Instant::now() + Duration::from_secs(8);
    let mut saw_opened = false;
    let mut saw_chapters = false;
    while Instant::now() < deadline && !(saw_opened && saw_chapters) {
        while let Some(ev) = worker.try_recv() {
            match ev {
                BookLoadEvent::Opened { request_id, result } => {
                    assert_eq!(request_id, req_id);
                    let book = result.expect("async open pdf");
                    assert_eq!(book.visual_pages.len(), 1);
                    saw_opened = true;
                }
                BookLoadEvent::ChaptersReady {
                    request_id,
                    chapters,
                } => {
                    assert_eq!(request_id, req_id);
                    assert!(saw_opened, "Opened must arrive before ChaptersReady");
                    let joined: String = chapters
                        .iter()
                        .flat_map(|c| c.blocks.iter())
                        .filter_map(|b| b.text())
                        .collect::<Vec<_>>()
                        .join(" ");
                    assert!(joined.contains("SENTINEL_ASYNC_WORKER_PDF"));
                    saw_chapters = true;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(saw_opened, "expected Opened event");
    assert!(saw_chapters, "expected ChaptersReady event");
}

#[test]
fn page_cache_async_requests_do_not_block_and_respect_dpi_keys() {
    let work = TempWorkDir::new("omnibook_async_cache");
    let cbz_path = work.write("cache.cbz", &make_cbz());
    let cbz = open_book_fast(&cbz_path).expect("open cbz");

    let ctx = egui::Context::default();
    let mut cache = PageTextureCache::new();

    let status = cache.request_spread_page(0, &cbz.visual_pages[0].source, 115);
    assert!(matches!(status, PageLoadStatus::Loading));

    cache.prefetch_spread_page(1, &cbz.visual_pages[1].source, 115);

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut ready_0 = false;
    let mut ready_1 = false;
    while Instant::now() < deadline && !(ready_0 && ready_1) {
        cache.poll_rendered(&ctx);
        if matches!(
            cache.request_spread_page(0, &cbz.visual_pages[0].source, 115),
            PageLoadStatus::Ready(_, [6, 4])
        ) {
            ready_0 = true;
        }
        if matches!(
            cache.request_spread_page(1, &cbz.visual_pages[1].source, 115),
            PageLoadStatus::Ready(_, [8, 5])
        ) {
            ready_1 = true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(ready_0, "page 0 should finish async load");
    assert!(ready_1, "prefetched page 1 should finish async load");

    // Different DPI must not return a cached entry for another DPI.
    let diff_dpi = cache.request_spread_page(0, &cbz.visual_pages[0].source, 180);
    assert!(matches!(diff_dpi, PageLoadStatus::Loading));
}

#[test]
fn search_state_indexes_matching_blocks_in_o1_and_clears_cleanly() {
    let work = TempWorkDir::new("omnibook_search_index");
    let epub_path = work.write(
        "search.epub",
        &make_epub("Palabra clave alfa", "Otro texto beta"),
    );
    let book = open_book(&epub_path).expect("open epub");

    let mut search = SearchState::default();
    search.query = "alfa".to_owned();
    search.update_for_book(&book);
    assert_eq!(search.hits.len(), 1);
    let (hit_ch, hit_blk) = (search.hits[0].chapter_index, search.hits[0].block_index);
    assert!(search.is_match(hit_ch, hit_blk));
    assert!(!search.is_match(1, 0));

    search.clear();
    assert!(!search.is_match(hit_ch, hit_blk));
}
