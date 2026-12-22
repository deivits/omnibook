mod app_actions;
pub mod book_cover_art;
pub mod bookshelf_3d;
mod bookshelf_card;
mod controls;
mod feedback;
mod file_import;
pub mod home_sections;
mod home_settings;
pub mod home_sidebar;
mod library_actions;
mod library_mobile;
pub mod mobile_layout;
pub mod page_cache;
pub mod page_flip;
pub mod paginator;
mod reader_controls;
mod reader_options;
mod reader_search;
pub mod reader_view;
pub mod sidebar;
pub mod study_panel;
pub mod theme;
pub mod toolbar;
pub mod virtual_book;
mod virtual_book_leaf;
mod virtual_book_pages;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use crate::covers::{cover_cache_path, load_cached_cover_png, CoverWorker};
use crate::library::{cover_cache_dir, LibraryState, ReaderTheme};
use crate::model::{Book, ViewMode};
use crate::study::NoteColor;
use crate::ui::bookshelf_3d::{render_bookshelf_home, HomeViewState};
use crate::ui::file_import::ImportBatch;
use crate::ui::home_sidebar::{render_home_sidebar, HomeSection};
use crate::ui::mobile_layout::{
    default_reader_view_mode, render_mobile_bottom_nav, render_mobile_top_spacer, SafeInsets,
    ViewportClass,
};
use crate::ui::page_cache::{PageTextureCache, MAX_CACHED_COVERS};
use crate::ui::reader_view::{render_reader_view, ReaderAction, ReaderViewParams};
use crate::ui::sidebar::SidebarTab;
use crate::ui::study_panel::NoteComposerState;
use crate::ui::theme::{apply_theme, install_editorial_fonts, palette};
pub use crate::ui::toolbar::SearchState;
use crate::ui::virtual_book::{VirtualBookAction, VirtualBookState};
use crate::workers::BookLoadWorker;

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
    focus_mode: bool,
    options_open: bool,
    removal: Option<library_actions::Removal>,
    open_location: Option<(usize, usize, Option<usize>)>,
    pub status_error: Option<String>,
    pub status_info: Option<String>,
    pub status_warnings: Vec<String>,
    pub(crate) note_composer: NoteComposerState,
    pub(crate) goto_page_input: String,
    pub(crate) book_loader: BookLoadWorker,
    pub(crate) active_book_req_id: Option<u64>,
    pub(crate) loading_book_name: Option<String>,
    pub(crate) book_word_count: usize,
    pub(crate) cover_worker: CoverWorker,
    pub(crate) pending_covers: HashSet<PathBuf>,
    pub(crate) home_section: HomeSection,
    pub(crate) active_collection: Option<String>,
    pub(crate) home_notes_filter: Option<NoteColor>,
    pub(crate) shelf_filter: String,
    pub(crate) pending_import_rx: Option<Receiver<Result<ImportBatch, String>>>,
    pub(crate) scroll_to_top: bool,
    pub(crate) scroll_to_block: Option<usize>,
    pub(crate) last_viewport: ViewportClass,
    pub(crate) safe_insets: SafeInsets,
    pub(crate) last_android_poll: Option<std::time::Instant>,
    applied_theme: Option<ReaderTheme>,
}

impl OmniBookApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: Option<PathBuf>) -> Self {
        let library = LibraryState::load_default();
        let theme = library.theme;
        install_editorial_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, theme);

        let cover_dir = cover_cache_dir();
        let cover_worker = CoverWorker::new(cover_dir.clone());
        cover_worker.attach_repaint_ctx(cc.egui_ctx.clone());
        let book_loader = BookLoadWorker::new();
        book_loader.attach_repaint_ctx(cc.egui_ctx.clone());
        let mut page_cache = PageTextureCache::new();
        page_cache.attach_repaint_ctx(cc.egui_ctx.clone());
        let mut pending_covers = HashSet::new();

        for (idx, recent) in library.recent.iter().enumerate() {
            let path = PathBuf::from(&recent.path);
            if idx < MAX_CACHED_COVERS {
                if let Some(img) = load_cached_cover_png(&cover_dir, &path) {
                    page_cache.insert_cover(&cc.egui_ctx, &recent.path, &img);
                    continue;
                }
            }
            if path.exists()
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
            focus_mode: false,
            options_open: false,
            removal: None,
            open_location: None,
            status_error: None,
            status_info: None,
            status_warnings: Vec::new(),
            note_composer: NoteComposerState::default(),
            goto_page_input: String::new(),
            book_loader,
            active_book_req_id: None,
            loading_book_name: None,
            book_word_count: 0,
            cover_worker,
            pending_covers,
            home_section: HomeSection::Library,
            active_collection: None,
            home_notes_filter: None,
            shelf_filter: String::new(),
            pending_import_rx: None,
            scroll_to_top: false,
            scroll_to_block: None,
            last_viewport: ViewportClass::Desktop,
            safe_insets: SafeInsets::from_env(),
            last_android_poll: None,
            applied_theme: Some(theme),
        };
        if let Some(path) = initial_file {
            app.open_book_path(&path);
        }
        app
    }

    /// Schedules opening `path` on the background loader without blocking the UI thread.
    pub fn open_book_path(&mut self, path: &Path) {
        self.page_cache.clear_book_textures();
        self.search.dismiss();
        self.sidebar_open = false;
        self.options_open = false;
        self.removal = None;
        self.open_location = None;
        self.note_composer.close();
        self.goto_page_input.clear();
        self.status_error = None;
        self.status_info = None;
        self.status_warnings.clear();
        self.book = None;
        self.book_word_count = 0;
        self.screen = AppScreen::Reader;
        self.focus_mode = false;
        let display_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("libro")
            .to_owned();
        self.loading_book_name = Some(display_name);
        self.active_book_req_id = Some(self.book_loader.request_open(path.to_path_buf()));
    }

    pub(crate) fn apply_loaded_book(&mut self, book: Book) {
        self.loading_book_name = None;
        self.page_cache.clear_book_textures();
        self.search.dismiss();
        self.status_error = None;
        self.status_warnings = book.warnings.clone();
        self.book_word_count = book.total_words();

        let (saved_ch, saved_pg) = self.library.record_open(
            &book.source_path,
            book.display_title(),
            book.format.extension(),
        );
        let target = self.open_location.take();
        let (saved_ch, saved_pg, block) = target.unwrap_or((saved_ch, saved_pg, None));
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
        self.view_mode = default_reader_view_mode(self.last_viewport, &book);
        if self.last_viewport.is_compact() {
            self.fit_width = true;
        }
        self.screen = AppScreen::Reader;
        self.virtual_book.reset_for_book(self.page_index);

        let key = book.source_path.to_string_lossy().into_owned();
        if self.page_cache.get_cover(&key).is_none()
            && !self.pending_covers.contains(&book.source_path)
        {
            self.pending_covers.insert(book.source_path.clone());
            self.cover_worker.request(book.source_path.clone());
        }

        self.book = Some(book);
        self.scroll_to_top = true;
        self.scroll_to_block = block;
        if self.view_mode == ViewMode::VirtualBook
            && self
                .book
                .as_ref()
                .is_some_and(|b| !VirtualBookState::uses_visual_spreads(b))
        {
            if let Some(index) = block {
                self.virtual_book.sync_to_block(self.chapter_index, index);
            } else if self.page_index == 0 && (self.chapter_index > 0 || target.is_some()) {
                self.virtual_book.sync_to_chapter(self.chapter_index);
            }
        }
        self.sync_position();
    }
}

impl eframe::App for OmniBookApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let pal = palette(self.library.theme);
        if self.applied_theme != Some(self.library.theme) {
            apply_theme(ctx, self.library.theme);
            crate::android_bridge::set_system_bars(pal.dark_mode);
            self.applied_theme = Some(self.library.theme);
        }

        self.last_viewport = ViewportClass::from_screen(ctx);
        self.poll_android_incoming();
        self.poll_file_picker();
        self.poll_book_loader();
        self.poll_covers(ctx);
        let _ = self.page_cache.poll_rendered(ctx);

        self.poll_dropped_files(ctx);
        self.handle_shortcuts(ctx);
        self.confirm_removal(ctx, pal);
        let mut home_nav_action = None;
        if self.screen == AppScreen::Home {
            if self.last_viewport.is_compact() {
                render_mobile_top_spacer(ctx, pal, self.safe_insets.top);
                render_mobile_bottom_nav(
                    ctx,
                    pal,
                    self.safe_insets,
                    &mut self.home_section,
                    &mut self.active_collection,
                );
            } else {
                render_home_sidebar(
                    ctx,
                    pal,
                    &mut self.home_section,
                    &mut self.active_collection,
                    &mut home_nav_action,
                );
            }
        } else {
            let inline_back = self.sidebar_open
                && self.last_viewport.is_compact()
                && controls::short_landscape(ctx);
            if self.focus_mode || self.opening_failed() || inline_back {
                if self.last_viewport.is_compact() {
                    render_mobile_top_spacer(ctx, pal, self.safe_insets.top);
                }
            } else {
                self.render_toolbar(ctx, pal);
            }
            if self.last_viewport.is_compact() && self.safe_insets.bottom > 0. {
                egui::TopBottomPanel::bottom("reader_safe_bottom")
                    .frame(egui::Frame::NONE.fill(pal.bg))
                    .exact_height(self.safe_insets.bottom)
                    .show(ctx, |_| {});
            }
            if self.options_open && !self.focus_mode {
                self.reader_options(ctx, pal);
            }
        }

        self.feedback(ctx, pal);
        if self.screen == AppScreen::Reader && self.sidebar_open && !self.focus_mode {
            self.reader_panel(ctx, pal);
            if self.last_viewport.is_compact() {
                return;
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(pal.bg))
            .show(ctx, |ui| {
                if self.opening_failed() {
                    return self.failure_view(ui, pal);
                }
                if self.screen == AppScreen::Home {
                    let body_act = render_bookshelf_home(
                        ui,
                        ctx,
                        &mut self.page_cache,
                        pal,
                        &mut self.library,
                        HomeViewState {
                            section: &mut self.home_section,
                            filter: &mut self.shelf_filter,
                            active_collection: &mut self.active_collection,
                            notes_filter: &mut self.home_notes_filter,
                            pending_covers: &self.pending_covers,
                        },
                    );
                    if let Some(action) = home_nav_action.or(body_act) {
                        self.handle_home(ctx, action);
                    }
                    return;
                }

                let current_notes = self
                    .book
                    .as_ref()
                    .map(|b| self.library.notes_for(&b.source_path))
                    .unwrap_or(&[]);
                let action = render_reader_view(
                    ui,
                    ctx,
                    &mut self.page_cache,
                    ReaderViewParams {
                        focus_mode: self.focus_mode,
                        pal,
                        theme: self.library.theme,
                        book: self.book.as_ref(),
                        loading_book_name: self.loading_book_name.as_deref(),
                        view_mode: self.view_mode,
                        chapter_index: self.chapter_index,
                        page_index: self.page_index,
                        font_size: self.library.font_size,
                        zoom: self.library.zoom,
                        fit_width: self.fit_width,
                        search: &self.search,
                        notes: current_notes,
                        scroll_to_top: &mut self.scroll_to_top,
                        scroll_to_block: &mut self.scroll_to_block,
                        virtual_book: &mut self.virtual_book,
                    },
                );
                match action {
                    Some(ReaderAction::GoChapter(idx)) => self.set_chapter(idx),
                    Some(ReaderAction::GoPage(idx)) => self.set_page(idx),
                    Some(ReaderAction::SetZoom(z)) => {
                        self.library.zoom = z;
                        if z == 1. {
                            self.fit_width = true;
                        }
                    }
                    Some(ReaderAction::ToggleFocus) => self.focus_mode = !self.focus_mode,
                    Some(ReaderAction::SwitchToReflow) => self.view_mode = ViewMode::ReflowText,
                    Some(ReaderAction::AnnotateBlock {
                        chapter_index,
                        block_index,
                        quote,
                    }) => {
                        self.chapter_index = chapter_index;
                        self.open_note_composer(Some(block_index), quote);
                    }
                    Some(ReaderAction::VirtualBook(VirtualBookAction::SpreadChanged {
                        page_index,
                        chapter_index,
                    })) => {
                        self.page_index = page_index;
                        self.chapter_index = chapter_index;
                        self.sync_position();
                    }
                    Some(ReaderAction::VirtualBook(VirtualBookAction::BackToShelf)) => {
                        self.focus_mode = false;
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
            .with_app_id("omnibook")
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([760.0, 520.0])
            .with_title("OmniBook"),
        vsync: false,
        ..Default::default()
    };
    eframe::run_native(
        "OmniBook",
        options,
        Box::new(move |cc| Ok(Box::new(OmniBookApp::new(cc, initial_file)))),
    )
    .map_err(|err| err.to_string())
}
