use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use egui::Key;

use crate::model::{BookFormat, ViewMode};
use crate::ui::page_flip::FlipDirection;
use crate::ui::virtual_book::VirtualBookState;
use crate::ui::{AppScreen, OmniBookApp};

impl OmniBookApp {
    pub(crate) fn add_books_to_shelf(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Sin título")
                .to_owned();
            let ext = BookFormat::from_path(path)
                .map_or_else(|| "txt", |f| f.extension())
                .to_owned();
            self.library
                .upsert_shelf_book(path, &title, None, &ext, String::new(), 0);
            if self.pending_covers.insert(path.clone()) {
                self.cover_worker.request(path.clone());
            }
        }
        let _ = self.library.save_default();
    }

    pub(crate) fn spawn_file_picker(&mut self, open_immediately: bool) {
        if self.pending_file_rx.is_some() {
            return;
        }
        self.picker_opens_immediately = open_immediately;
        let (tx, rx) = mpsc::channel();
        self.pending_file_rx = Some(rx);
        let filter = build_zenity_filter();
        std::thread::spawn(move || {
            let result = match Command::new("zenity")
                .args([
                    "--file-selection",
                    "--multiple",
                    "--separator=\n",
                    "--title=Abrir libros en OmniBook",
                    &filter,
                    "--file-filter=Todos los archivos | *",
                ])
                .output()
            {
                Ok(out) if out.status.success() => {
                    let paths = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(PathBuf::from)
                        .collect();
                    Ok(paths)
                }
                Ok(_) => Ok(Vec::new()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(
                    "No se encontró 'zenity'. Escribe la ruta en la barra superior o arrastra el archivo."
                        .to_owned(),
                ),
                Err(err) => Err(format!("Error al abrir selector de archivos: {err}")),
            };
            let _ = tx.send(result);
        });
    }

    pub(crate) fn poll_file_picker(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.pending_file_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(paths)) => {
                self.pending_file_rx = None;
                if !paths.is_empty() {
                    self.add_books_to_shelf(&paths);
                    if self.picker_opens_immediately {
                        if let Some(first) = paths.first() {
                            self.open_book_path(first);
                        }
                    }
                }
            }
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

    pub(crate) fn poll_covers(&mut self, ctx: &egui::Context) {
        let mut updated = false;
        while let Some((path, res)) = self.cover_worker.try_recv() {
            self.pending_covers.remove(&path);
            if let Ok(summary) = res {
                let key = path.to_string_lossy().into_owned();
                self.library.upsert_shelf_book(
                    &path,
                    &summary.title,
                    summary.author,
                    &summary.format_ext,
                    summary.first_page_excerpt,
                    summary.total_pages,
                );
                if let Some(img) = summary.cover_image {
                    self.page_cache.insert_cover(ctx, &key, &img);
                }
                updated = true;
            }
        }
        if updated {
            let _ = self.library.save_default();
        }
        if !self.pending_covers.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    pub(crate) fn sync_position(&mut self) {
        if let Some(book) = &self.book {
            self.library
                .update_position(&book.source_path, self.chapter_index, self.page_index);
            let _ = self.library.save_default();
        }
    }

    pub(crate) fn set_chapter(&mut self, idx: usize) {
        if let Some(book) = &self.book {
            if !book.chapters.is_empty() {
                self.chapter_index = idx.min(book.chapters.len() - 1);
                if self.view_mode == ViewMode::VirtualBook {
                    if let Some(pg) = self.virtual_book.sync_to_chapter(self.chapter_index) {
                        self.page_index = pg;
                    }
                }
                self.scroll_to_top = true;
                self.sync_position();
            }
        }
    }

    pub(crate) fn set_page(&mut self, idx: usize) {
        if let Some(book) = &self.book {
            if !book.visual_pages.is_empty()
                && (self.view_mode == ViewMode::VisualPages
                    || VirtualBookState::uses_visual_spreads(book))
            {
                self.page_index = idx.min(book.visual_pages.len() - 1);
                if self.view_mode == ViewMode::VirtualBook {
                    self.virtual_book.sync_to_page(self.page_index);
                }
                self.sync_position();
            }
        }
    }

    pub(crate) fn jump_to_bookmark(&mut self, chapter_index: usize, page_index: usize) {
        let Some(book) = &self.book else { return };
        if self.view_mode == ViewMode::VisualPages || VirtualBookState::uses_visual_spreads(book) {
            self.set_page(page_index);
        } else {
            self.chapter_index = chapter_index.min(book.chapters.len().saturating_sub(1));
            self.page_index = page_index;
            if self.view_mode == ViewMode::VirtualBook {
                if page_index > 0 {
                    self.virtual_book.sync_to_page(page_index);
                } else {
                    self.virtual_book.sync_to_chapter(self.chapter_index);
                }
            }
            self.scroll_to_top = true;
            self.sync_position();
        }
    }

    pub(crate) fn toggle_current_bookmark(&mut self) {
        let Some(book) = &self.book else { return };
        let is_visual = self.view_mode == ViewMode::VisualPages
            || (self.view_mode == ViewMode::VirtualBook
                && VirtualBookState::uses_visual_spreads(book));
        let label = if is_visual {
            format!("Página {}", self.page_index + 1)
        } else {
            book.chapters
                .get(self.chapter_index)
                .map(|c| c.title.trim())
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Capítulo {}", self.chapter_index + 1))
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

    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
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
                !wants_kb
                    && (i.key_pressed(Key::ArrowRight)
                        || i.key_pressed(Key::PageDown)
                        || i.key_pressed(Key::Space)),
                i.key_pressed(Key::Escape),
            )
        });
        if open {
            self.spawn_file_picker(self.screen == AppScreen::Reader);
        }
        if find && self.screen == AppScreen::Reader && self.book.is_some() {
            self.search.open = true;
            self.search.focus_requested = true;
        }
        if bm && self.screen == AppScreen::Reader {
            self.toggle_current_bookmark();
        }
        if zoom_in && self.screen == AppScreen::Reader {
            self.adjust_scale(1.0);
        }
        if zoom_out && self.screen == AppScreen::Reader {
            self.adjust_scale(-1.0);
        }
        if self.screen == AppScreen::Reader {
            if prev {
                match self.view_mode {
                    ViewMode::VirtualBook => {
                        if let Some(book) = &self.book {
                            let total = self.virtual_book.current_total_spreads(book);
                            self.virtual_book.start_flip(FlipDirection::Backward, total);
                        }
                    }
                    ViewMode::ReflowText if self.chapter_index > 0 => {
                        self.set_chapter(self.chapter_index - 1)
                    }
                    ViewMode::VisualPages if self.page_index > 0 => {
                        self.set_page(self.page_index - 1)
                    }
                    _ => {}
                }
            }
            if next {
                match self.view_mode {
                    ViewMode::VirtualBook => {
                        if let Some(book) = &self.book {
                            let total = self.virtual_book.current_total_spreads(book);
                            self.virtual_book.start_flip(FlipDirection::Forward, total);
                        }
                    }
                    ViewMode::ReflowText => self.set_chapter(self.chapter_index + 1),
                    ViewMode::VisualPages => self.set_page(self.page_index + 1),
                }
            }
        }
        if esc {
            if self.search.open {
                self.search.open = false;
            } else if self.screen == AppScreen::Reader {
                self.screen = AppScreen::Home;
            }
        }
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
