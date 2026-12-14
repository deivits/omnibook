use egui::Key;

use crate::model::ViewMode;
use crate::study::{
    default_notes_export_path, export_study_notes_to_file, format_study_notes_markdown, today_iso,
    StudyNote,
};
use crate::ui::page_flip::FlipDirection;
use crate::ui::sidebar::SidebarTab;
use crate::ui::study_panel::StudyAction;
use crate::ui::virtual_book::VirtualBookState;
use crate::ui::{AppScreen, OmniBookApp};
use crate::workers::BookLoadEvent;

impl OmniBookApp {
    pub(crate) fn poll_book_loader(&mut self) {
        while let Some(event) = self.book_loader.try_recv() {
            match event {
                BookLoadEvent::Opened { request_id, result } => {
                    if self.active_book_req_id != Some(request_id) {
                        continue;
                    }
                    match result {
                        Ok(book) => self.apply_loaded_book(*book),
                        Err(err) => {
                            self.loading_book_name = None;
                            self.status_error = Some(err.to_string());
                        }
                    }
                }
                BookLoadEvent::ChaptersReady {
                    request_id,
                    chapters,
                } => {
                    if self.active_book_req_id != Some(request_id) {
                        continue;
                    }
                    if let Some(book) = &mut self.book {
                        book.chapters = chapters;
                        self.book_word_count = book.total_words();
                        self.search.invalidate();
                    }
                }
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

    pub(crate) fn open_note_composer(&mut self, block_index: Option<usize>, quote: String) {
        self.sidebar_open = true;
        self.sidebar_tab = SidebarTab::Study;
        self.focus_mode = false;
        self.note_composer
            .open_new(self.chapter_index, self.page_index, block_index, quote);
    }

    pub(crate) fn handle_study_action(&mut self, ctx: &egui::Context, action: StudyAction) {
        let Some((path, title, author, uses_visual)) = self.book.as_ref().map(|b| {
            (
                b.source_path.clone(),
                b.display_title().to_owned(),
                b.metadata.author.clone(),
                VirtualBookState::uses_visual_spreads(b),
            )
        }) else {
            return;
        };
        let export_md = |lib: &crate::library::LibraryState| {
            format_study_notes_markdown(
                &title,
                author.as_deref(),
                &path,
                lib.bookmarks_for(&path),
                lib.notes_for(&path),
                &today_iso(),
            )
        };
        match action {
            StudyAction::SaveNote {
                editing_id,
                chapter_index,
                page_index,
                block_index,
                quote,
                note,
                color,
            } => {
                if let Some(id) = editing_id {
                    self.library.update_note(&path, id, note, color);
                } else {
                    self.library.add_note(
                        &path,
                        StudyNote {
                            id: 0,
                            chapter_index,
                            page_index,
                            block_index,
                            quote,
                            note,
                            color,
                            created_at: today_iso(),
                        },
                    );
                }
                let _ = self.library.save_default();
                self.status_info = Some("Nota guardada.".to_owned());
            }
            StudyAction::DeleteNote(id) => {
                if self.library.remove_note(&path, id) {
                    let _ = self.library.save_default();
                }
            }
            StudyAction::JumpLocation {
                chapter_index,
                page_index,
                block_index,
            } => {
                self.jump_to_bookmark(chapter_index, page_index);
                if let Some(blk) = block_index {
                    if self.view_mode == ViewMode::VirtualBook && !uses_visual {
                        if let Some(pg) = self.virtual_book.sync_to_block(chapter_index, blk) {
                            self.page_index = pg;
                            self.sync_position();
                        }
                    } else if self.view_mode == ViewMode::ReflowText {
                        self.scroll_to_block = Some(blk);
                    }
                }
            }
            StudyAction::RemoveBookmark(idx) => {
                self.library.remove_bookmark(&path, idx);
                let _ = self.library.save_default();
            }
            StudyAction::CopyMarkdown => {
                ctx.copy_text(export_md(&self.library));
                self.status_info = Some("Cuaderno copiado en formato Markdown.".to_owned());
            }
            StudyAction::ExportMarkdown => {
                let out_path = default_notes_export_path(&title);
                match export_study_notes_to_file(&out_path, &export_md(&self.library)) {
                    Ok(()) => {
                        self.status_info =
                            Some(format!("Notas exportadas en {}", out_path.display()));
                    }
                    Err(err) => self.status_error = Some(format!("Error al exportar notas: {err}")),
                }
            }
        }
    }

    pub(crate) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.wants_keyboard_input();
        let (open, find, bm, note, zoom_in, zoom_out, prev, next, esc) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.mac_cmd;
            (
                ctrl && i.key_pressed(Key::O),
                ctrl && i.key_pressed(Key::F),
                ctrl && i.key_pressed(Key::B),
                ctrl && i.key_pressed(Key::N),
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
            self.spawn_file_picker(ctx, self.screen == AppScreen::Reader);
        }
        if self.screen == AppScreen::Reader {
            let toggle_focus = ctx.input(|i| {
                i.events.iter().any(|event| {
                    matches!(event, egui::Event::Key {
                        key: Key::F11,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } if modifiers.is_none())
                })
            });
            if self.book.is_some() && toggle_focus {
                self.focus_mode = !self.focus_mode;
            }
            if find && self.book.is_some() {
                self.focus_mode = false;
                self.search.open = true;
                self.search.focus_requested = true;
            }
            if bm {
                self.toggle_current_bookmark();
            }
            if note && self.book.is_some() {
                self.open_note_composer(None, String::new());
            }
            if zoom_in {
                self.adjust_scale(1.0);
            }
            if zoom_out {
                self.adjust_scale(-1.0);
            }
            if prev || next {
                let dir = if next {
                    FlipDirection::Forward
                } else {
                    FlipDirection::Backward
                };
                match self.view_mode {
                    ViewMode::VirtualBook => {
                        if let Some(book) = &self.book {
                            let total = self.virtual_book.current_total_spreads(book);
                            self.virtual_book.start_flip(dir, total);
                        }
                    }
                    ViewMode::ReflowText if next => self.set_chapter(self.chapter_index + 1),
                    ViewMode::ReflowText if self.chapter_index > 0 => {
                        self.set_chapter(self.chapter_index - 1)
                    }
                    ViewMode::VisualPages if next => self.set_page(self.page_index + 1),
                    ViewMode::VisualPages if self.page_index > 0 => {
                        self.set_page(self.page_index - 1)
                    }
                    _ => {}
                }
            }
        }
        if esc {
            if self.focus_mode {
                self.focus_mode = false;
            } else if self.search.open {
                self.search.open = false;
            } else if self.screen == AppScreen::Reader {
                self.screen = AppScreen::Home;
            }
        }
    }
}
