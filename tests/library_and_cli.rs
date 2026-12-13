use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use omnibook::cli::{
    dump_book_text, format_help, format_supported_list, inspect_book_report, parse_args, run_cli,
    CliAction,
};
use omnibook::library::{default_state_path, LibraryState, ReaderTheme};
use omnibook::model::{BookError, BookFormat};
use omnibook::ui::page_cache::{BoundedCache, MAX_CACHED_PAGES};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{seq}", std::process::id()));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let p = self.file(name);
        std::fs::write(&p, bytes).expect("write fixture");
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn sample_fb2() -> &'static [u8] {
    br#"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0">
  <description>
    <title-info>
      <book-title>Atlas FB2</book-title>
      <author><first-name>Autora</first-name><last-name>Prueba</last-name></author>
      <lang>es</lang>
    </title-info>
  </description>
  <body>
    <section><title><p>Uno</p></title><p>SENTINEL_CLI_A</p></section>
    <section><title><p>Dos</p></title><p>SENTINEL_CLI_B</p></section>
  </body>
</FictionBook>"#
}

#[test]
fn library_state_persists_atomically_and_recovers_from_corrupt_json() {
    let work = TempDir::new("omnibook_lib_io");
    let state_path = work.file("nested/state.json");

    assert!(default_state_path().ends_with(Path::new("omnibook/state.json")));

    let missing = LibraryState::load_from(&state_path);
    assert_eq!(missing.theme, ReaderTheme::Paper);
    assert!(missing.recent.is_empty());

    let corrupt_path = work.write("corrupt.json", b"{not valid json");
    let recovered = LibraryState::load_from(&corrupt_path);
    assert_eq!(recovered.theme, ReaderTheme::Paper);
    assert!(recovered.recent.is_empty());

    let mut state = LibraryState {
        theme: ReaderTheme::Obsidian,
        font_size: 20.0,
        zoom: 1.5,
        recent: Vec::new(),
    };
    let book_path = work.file("sample.epub");
    assert_eq!(state.record_open(&book_path, "Muestra", "epub"), (0, 0));
    state.update_position(&book_path, 3, 7);
    assert!(state.toggle_bookmark(&book_path, "Cita clave".into(), 3, 7));

    state.save_to(&state_path).expect("atomic save_to");
    assert!(state_path.exists());
    assert!(!work.file("nested/state.json.tmp").exists());

    let loaded = LibraryState::load_from(&state_path);
    assert_eq!(loaded.theme, ReaderTheme::Obsidian);
    assert_eq!(loaded.font_size, 20.0);
    assert_eq!(loaded.zoom, 1.5);
    assert_eq!(loaded.recent.len(), 1);
    assert_eq!(loaded.recent[0].chapter_index, 3);
    assert_eq!(loaded.recent[0].page_index, 7);
    assert_eq!(loaded.bookmarks_for(&book_path).len(), 1);
    assert_eq!(loaded.bookmarks_for(&book_path)[0].label, "Cita clave");
}

#[test]
fn library_recent_mru_caps_at_25_and_manages_bookmarks() {
    let work = TempDir::new("omnibook_lib_mru");
    let mut state = LibraryState::default();

    let first = work.file("book_0.epub");
    assert_eq!(state.record_open(&first, "Libro 0", "epub"), (0, 0));
    state.update_position(&first, 2, 4);
    assert!(state.toggle_bookmark(&first, "Marca A".into(), 2, 4));
    assert!(state.has_bookmark(&first, 2, 4));
    assert!(!state.has_bookmark(&first, 0, 0));

    for idx in 1..25 {
        let p = work.file(&format!("book_{idx}.txt"));
        assert_eq!(
            state.record_open(&p, &format!("Libro {idx}"), "txt"),
            (0, 0)
        );
    }
    assert_eq!(state.recent.len(), 25);

    let restored = state.record_open(&first, "Libro 0 Actualizado", "epub");
    assert_eq!(restored, (2, 4));
    assert_eq!(state.recent[0].title, "Libro 0 Actualizado");
    assert_eq!(state.recent.len(), 25);
    assert!(state.has_bookmark(&first, 2, 4));

    assert!(!state.toggle_bookmark(&first, "Marca A".into(), 2, 4));
    assert!(!state.has_bookmark(&first, 2, 4));
    assert!(state.bookmarks_for(&first).is_empty());

    assert!(state.toggle_bookmark(&first, "Uno".into(), 1, 0));
    assert!(state.toggle_bookmark(&first, "Dos".into(), 4, 0));
    state.remove_bookmark(&first, 0);
    state.remove_bookmark(&first, 99);
    assert_eq!(state.bookmarks_for(&first).len(), 1);
    assert_eq!(state.bookmarks_for(&first)[0].label, "Dos");

    let extra = work.file("book_extra.pdf");
    state.record_open(&extra, "Extra", "pdf");
    assert_eq!(state.recent.len(), 25);
    assert_eq!(state.recent[0].title, "Extra");
}

#[test]
fn cli_parses_args_lists_all_20_formats_and_inspects_real_books() {
    let args = |xs: &[&str]| xs.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();

    assert_eq!(
        parse_args(args(&["omnibook"])),
        Ok(CliAction::LaunchGui(None))
    );
    assert_eq!(
        parse_args(args(&["omnibook", "novel.epub"])),
        Ok(CliAction::LaunchGui(Some("novel.epub".into())))
    );
    assert_eq!(
        parse_args(args(&["omnibook", "--formats"])),
        Ok(CliAction::ListFormats)
    );
    assert_eq!(
        parse_args(args(&["omnibook", "-h"])),
        Ok(CliAction::ShowHelp)
    );
    assert_eq!(
        parse_args(args(&["omnibook", "--help"])),
        Ok(CliAction::ShowHelp)
    );
    assert_eq!(
        parse_args(args(&["omnibook", "--inspect", "a.pdf"])),
        Ok(CliAction::Inspect("a.pdf".into()))
    );
    assert_eq!(
        parse_args(args(&["omnibook", "--dump-text", "b.txt"])),
        Ok(CliAction::DumpText("b.txt".into()))
    );
    assert!(parse_args(args(&["omnibook", "--inspect"])).is_err());
    assert!(parse_args(args(&["omnibook", "--dump-text"])).is_err());

    let help = format_help();
    assert!(help.contains("--formats"));
    assert!(help.contains("--inspect"));
    assert!(help.contains("--dump-text"));

    let formats_text = format_supported_list();
    for spec in BookFormat::all() {
        assert!(
            formats_text.contains(spec.extension),
            "missing extension {} in format_supported_list",
            spec.extension
        );
    }
    assert!(formats_text.contains("pdftoppm"));
    assert!(formats_text.contains("zenity"));

    let work = TempDir::new("omnibook_cli");
    let fb2_path = work.write("atlas.fb2", sample_fb2());

    let report = inspect_book_report(&fb2_path).expect("inspect fb2");
    assert!(report.contains("Atlas FB2"));
    assert!(report.contains("Autora Prueba"));
    assert!(report.contains("fb2"));

    let dumped = dump_book_text(&fb2_path).expect("dump fb2 text");
    assert!(dumped.contains("SENTINEL_CLI_A"));
    assert!(dumped.contains("SENTINEL_CLI_B"));

    let missing = work.file("does_not_exist.epub");
    assert!(matches!(
        inspect_book_report(&missing),
        Err(BookError::Io { .. })
    ));
    assert!(matches!(
        dump_book_text(&missing),
        Err(BookError::Io { .. })
    ));

    assert_eq!(run_cli(CliAction::ShowHelp), 0);
    assert_eq!(run_cli(CliAction::ListFormats), 0);
    assert_eq!(run_cli(CliAction::Inspect(fb2_path.clone())), 0);
    assert_eq!(run_cli(CliAction::DumpText(fb2_path)), 0);
    assert_eq!(run_cli(CliAction::Inspect(missing.clone())), 1);
    assert_eq!(run_cli(CliAction::DumpText(missing)), 1);
}

#[test]
fn page_cache_bounded_lru_evicts_oldest_unused_entry() {
    assert_eq!(MAX_CACHED_PAGES, 3);
    let mut cache: BoundedCache<usize, &'static str> = BoundedCache::new(MAX_CACHED_PAGES);

    cache.insert(0, "p0");
    cache.insert(1, "p1");
    cache.insert(2, "p2");
    assert_eq!(cache.len(), 3);

    assert_eq!(cache.get(&0), Some(&"p0"));

    cache.insert(3, "p3");
    assert_eq!(cache.len(), 3);
    assert!(cache.get(&1).is_none());
    assert_eq!(cache.get(&0), Some(&"p0"));
    assert_eq!(cache.get(&2), Some(&"p2"));
    assert_eq!(cache.get(&3), Some(&"p3"));

    cache.clear();
    assert_eq!(cache.len(), 0);
}
