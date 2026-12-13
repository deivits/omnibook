pub mod page_cache;
pub mod page_flip;
pub mod paginator;
pub mod reader_view;
pub mod sidebar;
pub mod theme;
pub mod toolbar;
pub mod welcome_view;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use egui::Key;

use crate::formats::open_book;
use crate::library::{LibraryState, ReaderTheme};
use crate::model::{Book, BookFormat, ViewMode};
use crate::ui::page_cache::PageTextureCache;
use crate::ui::reader_view::{render_reader_view, ReaderAction, ReaderViewParams};
use crate::ui::sidebar::{render_sidebar, SidebarAction, SidebarContext, SidebarTab};
use crate::ui::theme::{apply_theme, palette};
pub use crate::ui::toolbar::SearchState;

pub struct OmniBookApp {
    pub library: LibraryState,
    pub book: Option<Book>,
    pub view_mode: ViewMode,
    pub chapter_index: usize,
    pub page_index: usize,
    pub sidebar_open: bool,
    pub sidebar_tab: SidebarTab,
    pub search: SearchState,
    pub page_cache: PageTextureCache,
    pub fit_width: bool,
    pub path_input: String,
    pub status_error: Option<String>,
    pub status_warnings: Vec<String>,
    pending_file_rx: Option<Receiver<Result<Option<PathBuf>, String>>>,
    scroll_to_top: bool,
    scroll_to_block: Option<usize>,
    applied_theme: Option<ReaderTheme>,
}

impl OmniBookApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let library = LibraryState::load_default();
        let theme = library.theme;
        apply_theme(&cc.egui_ctx, theme);

        let mut app = Self {
            library,
            book: None,
            view_mode: ViewMode::ReflowText,
            chapter_index: 0,
            page_index: 0,
            sidebar_open: true,
            sidebar_tab: SidebarTab::Contents,
            search: SearchState::default(),
            page_cache: PageTextureCache::new(),
            fit_width: true,
            path_input: String::new(),
            status_error: None,
            status_warnings: Vec::new(),
            pending_file_rx: None,
            scroll_to_top: false,
            scroll_to_block: None,
            applied_theme: Some(theme),
        };
        if let Some(path) = initial_file {
            app.open_book_path(&path);
        }
        app
    }

    pub fn open_book_path(&mut self, path: &Path) {
        match open_book(path) {
            Ok(book) => {
                self.page_cache.clear();
                self.search.clear();
                self.status_error = None;
                self.status_warnings = book.warnings.clone();

                let (saved_ch, saved_pg) = self.library.record_open(
                    &book.source_path,
                    book.display_title(),
                    book.format.extension(),
                );
                self.chapter_index = if book.chapters.is_empty() {
                    0
                } else {
                    saved_ch.min(book.chapters.len() - 1)
                };
                self.page_index = if book.visual_pages.is_empty() {
                    0
                } else {
                    saved_pg.min(book.visual_pages.len() - 1)
                };
                self.view_mode = book.preferred_view;
                self.path_input = book.source_path.display().to_string();
                self.book = Some(book);
                self.scroll_to_top = true;
                self.scroll_to_block = None;
                let _ = self.library.save_default();
            }
            Err(err) => {
                self.status_error = Some(err.to_string());
            }
        }
    }

    pub(crate) fn spawn_file_picker(&mut self) {
        if self.pending_file_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending_file_rx = Some(rx);
        let filter = build_zenity_filter();
        std::thread::spawn(move || {
            let result = match Command::new("zenity")
                .args([
                    "--file-selection",
                    "--title=Abrir libro en OmniBook",
                    &filter,
                    "--file-filter=Todos los archivos | *",
                ])
                .output()
            {
                Ok(out) if out.status.success() => {
                    let picked = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                    if picked.is_empty() {
                        Ok(None)
                    } else {
                        Ok(Some(PathBuf::from(picked)))
                    }
                }
                Ok(_) => Ok(None),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(
                    "No se encontró 'zenity'. Escribe la ruta en la barra superior o arrastra el archivo."
                        .to_owned(),
                ),
                Err(err) => Err(format!("Error al abrir selector de archivos: {err}")),
            };
            let _ = tx.send(result);
        });
    }

    fn poll_file_picker(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.pending_file_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(Some(path))) => {
                self.pending_file_rx = None;
                self.open_book_path(&path);
            }
            Ok(Ok(None)) => self.pending_file_rx = None,
            Ok(Err(msg)) => {
                self.pending_file_rx = None;
                self.status_error = Some(msg);
            }
            Err(mpsc::TryRecvError::Disconnected) => self.pending_file_rx = None,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }
    }

    pub(crate) fn sync_position(&mut self) {
        if let Some(book) = &self.book {
            self.library
                .update_position(&book.source_path, self.chapter_index, self.page_index);
            let _ = self.library.save_default();
        }
    }

    fn set_chapter(&mut self, idx: usize) {
        if let Some(book) = &self.book {
            if !book.chapters.is_empty() {
                self.chapter_index = idx.min(book.chapters.len() - 1);
                self.scroll_to_top = true;
                self.sync_position();
            }
        }
    }

    fn set_page(&mut self, idx: usize) {
        if let Some(book) = &self.book {
            if !book.visual_pages.is_empty() {
                self.page_index = idx.min(book.visual_pages.len() - 1);
                self.sync_position();
            }
        }
    }

    pub(crate) fn toggle_current_bookmark(&mut self) {
        let Some(book) = &self.book else { return };
        let label = match self.view_mode {
            ViewMode::ReflowText | ViewMode::VirtualBook => book
                .chapters
                .get(self.chapter_index)
                .map(|c| c.title.trim())
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Capítulo {}", self.chapter_index + 1)),
            ViewMode::VisualPages => format!("Página {}", self.page_index + 1),
        };
        self.library.toggle_bookmark(
            &book.source_path,
            label,
            self.chapter_index,
            self.page_index,
        );
        let _ = self.library.save_default();
    }

    pub(crate) fn adjust_scale(&mut self, delta: f32) {
        match self.view_mode {
            ViewMode::ReflowText | ViewMode::VirtualBook => {
                self.library.font_size = (self.library.font_size + delta * 2.0).clamp(11.0, 34.0);
            }
            ViewMode::VisualPages => {
                self.fit_width = false;
                self.library.zoom = (self.library.zoom + delta * 0.15).clamp(0.5, 2.5);
                self.page_cache.clear_pages();
            }
        }
        let _ = self.library.save_default();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.wants_keyboard_input();
        let (open, find, bm, zoom_in, zoom_out, prev, next, esc) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.mac_cmd;
            (
                ctrl && i.key_pressed(Key::O),
                ctrl && i.key_pressed(Key::F),
                ctrl && i.key_pressed(Key::B),
                ctrl && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)),
                ctrl && i.key_pressed(Key::Minus),
                !wants_kb && (i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::PageUp)),
                !wants_kb && (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::PageDown)),
                i.key_pressed(Key::Escape),
            )
        });
        if open {
            self.spawn_file_picker();
        }
        if find && self.book.is_some() {
            self.search.open = true;
            self.search.focus_requested = true;
        }
        if bm {
            self.toggle_current_bookmark();
        }
        if zoom_in {
            self.adjust_scale(1.0);
        }
        if zoom_out {
            self.adjust_scale(-1.0);
        }
        if prev {
            match self.view_mode {
                ViewMode::ReflowText | ViewMode::VirtualBook if self.chapter_index > 0 => {
                    self.set_chapter(self.chapter_index - 1)
                }
                ViewMode::VisualPages if self.page_index > 0 => self.set_page(self.page_index - 1),
                _ => {}
            }
        }
        if next {
            match self.view_mode {
                ViewMode::ReflowText | ViewMode::VirtualBook => {
                    self.set_chapter(self.chapter_index + 1)
                }
                ViewMode::VisualPages => self.set_page(self.page_index + 1),
            }
        }
        if esc && self.search.open {
            self.search.open = false;
        }
    }
}

impl eframe::App for OmniBookApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.applied_theme != Some(self.library.theme) {
            apply_theme(ctx, self.library.theme);
            self.applied_theme = Some(self.library.theme);
        }
        let pal = palette(self.library.theme);

        self.poll_file_picker(ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if let Some(first) = dropped.first() {
            self.open_book_path(first);
        }
        self.handle_shortcuts(ctx);
        self.render_toolbar(ctx, pal);

        if self.sidebar_open {
            let side_action = render_sidebar(
                ctx,
                SidebarContext {
                    pal,
                    tab: &mut self.sidebar_tab,
                    book: self.book.as_ref(),
                    view_mode: self.view_mode,
                    chapter_index: self.chapter_index,
                    page_index: self.page_index,
                    library: &self.library,
                },
            );
            match side_action {
                Some(SidebarAction::SelectChapter(idx)) => self.set_chapter(idx),
                Some(SidebarAction::SelectPage(idx)) => self.set_page(idx),
                Some(SidebarAction::JumpBookmark {
                    chapter_index,
                    page_index,
                }) => {
                    self.set_chapter(chapter_index);
                    self.set_page(page_index);
                }
                Some(SidebarAction::RemoveBookmark(idx)) => {
                    if let Some(book) = &self.book {
                        self.library.remove_bookmark(&book.source_path, idx);
                        let _ = self.library.save_default();
                    }
                }
                Some(SidebarAction::OpenRecent(path)) => self.open_book_path(&path),
                None => {}
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(pal.bg))
            .show(ctx, |ui| {
                self.render_banners(ui, pal);
                let action = render_reader_view(
                    ui,
                    ctx,
                    &mut self.page_cache,
                    ReaderViewParams {
                        pal,
                        book: self.book.as_ref(),
                        view_mode: self.view_mode,
                        chapter_index: self.chapter_index,
                        page_index: self.page_index,
                        font_size: self.library.font_size,
                        zoom: self.library.zoom,
                        fit_width: self.fit_width,
                        search_query: &self.search.query,
                        active_hit: self.search.active_hit(),
                        library: &self.library,
                        scroll_to_top: &mut self.scroll_to_top,
                        scroll_to_block: &mut self.scroll_to_block,
                    },
                );
                match action {
                    Some(ReaderAction::PickFile) => self.spawn_file_picker(),
                    Some(ReaderAction::OpenRecent(path)) => self.open_book_path(&path),
                    Some(ReaderAction::GoChapter(idx)) => self.set_chapter(idx),
                    Some(ReaderAction::GoPage(idx)) => self.set_page(idx),
                    Some(ReaderAction::SwitchToReflow) => self.view_mode = ViewMode::ReflowText,
                    None => {}
                }
            });
    }
}

fn build_zenity_filter() -> String {
    let exts: Vec<String> = BookFormat::all()
        .iter()
        .map(|spec| format!("*.{}", spec.extension))
        .collect();
    format!(
        "--file-filter=Libros ({}) | {}",
        exts.join(" "),
        exts.join(" ")
    )
}

pub fn launch_gui(initial_file: Option<PathBuf>) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([760.0, 520.0])
            .with_title("OmniBook"),
        ..Default::default()
    };
    eframe::run_native(
        "OmniBook",
        options,
        Box::new(move |cc| Ok(Box::new(OmniBookApp::new(cc, initial_file)))),
    )
    .map_err(|err| err.to_string())
}
