mod app_actions;
pub mod bookshelf_3d;
mod bookshelf_card;
pub mod page_cache;
pub mod page_flip;
pub mod paginator;
pub mod reader_view;
pub mod sidebar;
pub mod theme;
pub mod toolbar;
pub mod virtual_book;
mod virtual_book_leaf;
mod virtual_book_pages;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use crate::covers::{cover_cache_path, load_cached_cover_png, CoverWorker};
use crate::formats::open_book;
use crate::library::{cover_cache_dir, LibraryState, ReaderTheme};
use crate::model::{Book, ViewMode};
use crate::ui::bookshelf_3d::{render_bookshelf_home, ShelfAction};
use crate::ui::page_cache::PageTextureCache;
use crate::ui::reader_view::{render_reader_view, ReaderAction, ReaderViewParams};
use crate::ui::sidebar::{render_sidebar, SidebarAction, SidebarContext, SidebarTab};
use crate::ui::theme::{apply_theme, palette};
pub use crate::ui::toolbar::SearchState;
use crate::ui::virtual_book::{VirtualBookAction, VirtualBookState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    Home,
    Reader,
}

pub struct OmniBookApp {
    pub screen: AppScreen,
    pub library: LibraryState,
    pub book: Option<Book>,
    pub view_mode: ViewMode,
    pub chapter_index: usize,
    pub page_index: usize,
    pub sidebar_open: bool,
    pub sidebar_tab: SidebarTab,
    pub search: SearchState,
    pub page_cache: PageTextureCache,
    pub virtual_book: VirtualBookState,
    pub fit_width: bool,
    pub path_input: String,
    pub status_error: Option<String>,
    pub status_warnings: Vec<String>,
    pub(crate) cover_worker: CoverWorker,
    pub(crate) pending_covers: HashSet<PathBuf>,
    pub(crate) shelf_filter: String,
    pub(crate) show_formats_grid: bool,
    pub(crate) picker_opens_immediately: bool,
    pub(crate) pending_file_rx: Option<Receiver<Result<Vec<PathBuf>, String>>>,
    pub(crate) scroll_to_top: bool,
    pub(crate) scroll_to_block: Option<usize>,
    applied_theme: Option<ReaderTheme>,
}

impl OmniBookApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let library = LibraryState::load_default();
        let theme = library.theme;
        apply_theme(&cc.egui_ctx, theme);

        let cover_dir = cover_cache_dir();
        let cover_worker = CoverWorker::new(cover_dir.clone());
        let mut page_cache = PageTextureCache::new();
        let mut pending_covers = HashSet::new();

        for recent in &library.recent {
            let path = PathBuf::from(&recent.path);
            if let Some(img) = load_cached_cover_png(&cover_dir, &path) {
                page_cache.insert_cover(&cc.egui_ctx, &recent.path, &img);
            } else if path.exists()
                && (!cover_cache_path(&cover_dir, &path).exists()
                    || recent.first_page_excerpt.is_empty()
                    || recent.total_pages == 0)
            {
                pending_covers.insert(path.clone());
                cover_worker.request(path);
            }
        }

        let mut app = Self {
            screen: if initial_file.is_some() {
                AppScreen::Reader
            } else {
                AppScreen::Home
            },
            library,
            book: None,
            view_mode: ViewMode::VirtualBook,
            chapter_index: 0,
            page_index: 0,
            sidebar_open: false,
            sidebar_tab: SidebarTab::Contents,
            search: SearchState::default(),
            page_cache,
            virtual_book: VirtualBookState::new(),
            fit_width: true,
            path_input: String::new(),
            status_error: None,
            status_warnings: Vec::new(),
            cover_worker,
            pending_covers,
            shelf_filter: String::new(),
            show_formats_grid: false,
            picker_opens_immediately: false,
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
                self.page_cache.clear_book_textures();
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
                self.page_index = if VirtualBookState::uses_visual_spreads(&book) {
                    saved_pg.min(book.visual_pages.len().saturating_sub(1))
                } else {
                    saved_pg
                };
                self.view_mode = ViewMode::VirtualBook;
                self.screen = AppScreen::Reader;
                self.virtual_book.reset_for_book(self.page_index);
                self.path_input = book.source_path.display().to_string();

                let key = book.source_path.to_string_lossy().into_owned();
                if self.page_cache.get_cover(&key).is_none()
                    && !self.pending_covers.contains(&book.source_path)
                {
                    self.pending_covers.insert(book.source_path.clone());
                    self.cover_worker.request(book.source_path.clone());
                }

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
}

impl eframe::App for OmniBookApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.applied_theme != Some(self.library.theme) {
            apply_theme(ctx, self.library.theme);
            self.applied_theme = Some(self.library.theme);
        }
        let pal = palette(self.library.theme);

        self.poll_file_picker(ctx);
        self.poll_covers(ctx);

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_books_to_shelf(&dropped);
            if self.screen == AppScreen::Reader {
                if let Some(first) = dropped.first() {
                    self.open_book_path(first);
                }
            }
        }

        self.handle_shortcuts(ctx);
        self.render_toolbar(ctx, pal);

        if self.screen == AppScreen::Reader && self.sidebar_open {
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
                }) => self.jump_to_bookmark(chapter_index, page_index),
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
                if self.screen == AppScreen::Home {
                    match render_bookshelf_home(
                        ui,
                        ctx,
                        &mut self.page_cache,
                        pal,
                        &self.library,
                        &mut self.shelf_filter,
                        &self.pending_covers,
                        &mut self.show_formats_grid,
                    ) {
                        Some(ShelfAction::LoadBooks) => self.spawn_file_picker(false),
                        Some(ShelfAction::OpenBook(path)) => self.open_book_path(&path),
                        Some(ShelfAction::RemoveBook(path)) if self.library.remove_book(&path) => {
                            let _ = self.library.save_default();
                        }
                        Some(ShelfAction::RemoveBook(_)) | None => {}
                    }
                    return;
                }

                let action = render_reader_view(
                    ui,
                    ctx,
                    &mut self.page_cache,
                    ReaderViewParams {
                        pal,
                        theme: self.library.theme,
                        book: self.book.as_ref(),
                        view_mode: self.view_mode,
                        chapter_index: self.chapter_index,
                        page_index: self.page_index,
                        font_size: self.library.font_size,
                        zoom: self.library.zoom,
                        fit_width: self.fit_width,
                        search_query: &self.search.query,
                        active_hit: self.search.active_hit(),
                        scroll_to_top: &mut self.scroll_to_top,
                        scroll_to_block: &mut self.scroll_to_block,
                        virtual_book: &mut self.virtual_book,
                    },
                );
                match action {
                    Some(ReaderAction::GoChapter(idx)) => self.set_chapter(idx),
                    Some(ReaderAction::GoPage(idx)) => self.set_page(idx),
                    Some(ReaderAction::SwitchToReflow) => self.view_mode = ViewMode::ReflowText,
                    Some(ReaderAction::VirtualBook(VirtualBookAction::SpreadChanged {
                        page_index,
                        chapter_index,
                    })) => {
                        self.page_index = page_index;
                        self.chapter_index = chapter_index;
                        self.sync_position();
                    }
                    Some(ReaderAction::VirtualBook(VirtualBookAction::BackToShelf)) => {
                        self.screen = AppScreen::Home;
                    }
                    None => {}
                }
            });
    }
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
