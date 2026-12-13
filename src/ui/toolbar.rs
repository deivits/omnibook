use std::path::PathBuf;

use egui::{Key, RichText, Stroke};

use crate::library::ReaderTheme;
use crate::model::{Book, SearchHit, ViewMode};
use crate::ui::theme::{theme_label, ThemePalette};
use crate::ui::virtual_book::VirtualBookState;
use crate::ui::{AppScreen, OmniBookApp};

#[derive(Debug, Default)]
pub struct SearchState {
    pub open: bool,
    pub focus_requested: bool,
    pub query: String,
    pub hits: Vec<SearchHit>,
    pub active_idx: usize,
    pub last_searched: String,
}

impl SearchState {
    pub fn update_for_book(&mut self, book: &Book) {
        if self.query == self.last_searched {
            return;
        }
        self.last_searched = self.query.clone();
        self.hits = book.search(&self.query);
        self.active_idx = 0;
    }

    pub fn active_hit(&self) -> Option<&SearchHit> {
        self.hits.get(self.active_idx)
    }

    pub fn step(&mut self, delta: isize) -> Option<&SearchHit> {
        if self.hits.is_empty() {
            return None;
        }
        let len = self.hits.len() as isize;
        self.active_idx = (self.active_idx as isize + delta).rem_euclid(len) as usize;
        self.hits.get(self.active_idx)
    }

    pub fn clear(&mut self) {
        self.query.clear();
        self.hits.clear();
        self.active_idx = 0;
        self.last_searched.clear();
    }
}

impl OmniBookApp {
    pub(crate) fn render_toolbar(&mut self, ctx: &egui::Context, pal: ThemePalette) {
        egui::TopBottomPanel::top("omnibook_toolbar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(pal.panel_bg)
                    .inner_margin(egui::Margin::symmetric(10, 6)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.screen == AppScreen::Home {
                        ui.label(
                            RichText::new("OmniBook")
                                .strong()
                                .size(15.0)
                                .color(pal.text),
                        );
                        ui.separator();
                        if ui
                            .button("+ Cargar libros")
                            .on_hover_text("Agregar libros a la estantería (Ctrl+O)")
                            .clicked()
                        {
                            self.spawn_file_picker(false);
                        }
                        self.render_path_bar(ui, 210.0);
                        ui.separator();
                        self.render_theme_combo(ui);
                        return;
                    }

                    if ui
                        .button("☰")
                        .on_hover_text("Mostrar/ocultar panel")
                        .clicked()
                    {
                        self.sidebar_open = !self.sidebar_open;
                    }
                    if ui
                        .button("« Biblioteca")
                        .on_hover_text("Volver a la estantería 3D (Esc)")
                        .clicked()
                    {
                        self.screen = AppScreen::Home;
                    }
                    if ui
                        .button("Abrir")
                        .on_hover_text("Abrir archivo (Ctrl+O)")
                        .clicked()
                    {
                        self.spawn_file_picker(true);
                    }
                    self.render_path_bar(ui, 145.0);

                    if let Some(book) = self.book.clone() {
                        ui.separator();
                        let prev_mode = self.view_mode;
                        ui.selectable_value(&mut self.view_mode, ViewMode::VirtualBook, "Libro 3D");
                        if !book.chapters.is_empty() {
                            ui.selectable_value(&mut self.view_mode, ViewMode::ReflowText, "Texto");
                        }
                        if !book.visual_pages.is_empty() {
                            ui.selectable_value(
                                &mut self.view_mode,
                                ViewMode::VisualPages,
                                "Páginas",
                            );
                        }
                        if prev_mode != self.view_mode && self.view_mode == ViewMode::VirtualBook {
                            if VirtualBookState::uses_visual_spreads(&book) {
                                self.virtual_book.sync_to_page(self.page_index);
                            } else {
                                self.virtual_book.sync_to_chapter(self.chapter_index);
                            }
                        }
                    }

                    ui.separator();
                    self.render_theme_combo(ui);

                    if ui.button("A−").clicked() {
                        self.adjust_scale(-1.0);
                    }
                    if ui.button("A+").clicked() {
                        self.adjust_scale(1.0);
                    }
                    if self.view_mode == ViewMode::VisualPages
                        && ui.selectable_label(self.fit_width, "Ajustar").clicked()
                    {
                        self.fit_width = !self.fit_width;
                    }

                    if let Some(book) = &self.book {
                        ui.separator();
                        let bookmarked = self.library.has_bookmark(
                            &book.source_path,
                            self.chapter_index,
                            self.page_index,
                        );
                        let star = if bookmarked { "★" } else { "☆" };
                        if ui.button(star).on_hover_text("Marcador (Ctrl+B)").clicked() {
                            self.toggle_current_bookmark();
                        }
                        if ui.selectable_label(self.search.open, "Buscar").clicked() {
                            self.search.open = !self.search.open;
                            if self.search.open {
                                self.search.focus_requested = true;
                            }
                        }
                    }
                });

                if self.screen == AppScreen::Reader && self.search.open {
                    if let Some(book) = self.book.clone() {
                        self.render_search_bar(ui, pal, &book);
                    }
                }
            });
    }

    fn render_path_bar(&mut self, ui: &mut egui::Ui, width: f32) {
        let path_edit = ui.add(
            egui::TextEdit::singleline(&mut self.path_input)
                .desired_width(width)
                .hint_text("Ruta de archivo..."),
        );
        let enter = path_edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if (ui.button("Ir").clicked() || enter) && !self.path_input.trim().is_empty() {
            let p = PathBuf::from(self.path_input.trim());
            self.open_book_path(&p);
        }
    }

    fn render_theme_combo(&mut self, ui: &mut egui::Ui) {
        let prev_theme = self.library.theme;
        egui::ComboBox::from_id_salt("theme_select")
            .selected_text(theme_label(self.library.theme))
            .show_ui(ui, |ui| {
                for t in [
                    ReaderTheme::Paper,
                    ReaderTheme::Sepia,
                    ReaderTheme::Obsidian,
                ] {
                    ui.selectable_value(&mut self.library.theme, t, theme_label(t));
                }
            });
        if self.library.theme != prev_theme {
            let _ = self.library.save_default();
        }
    }

    fn render_search_bar(&mut self, ui: &mut egui::Ui, pal: ThemePalette, book: &Book) {
        ui.separator();
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.search.query)
                    .desired_width(240.0)
                    .hint_text("Buscar en el libro..."),
            );
            if self.search.focus_requested {
                resp.request_focus();
                self.search.focus_requested = false;
            }
            self.search.update_for_book(book);

            let count_label = if self.search.hits.is_empty() {
                "0 resultados".to_owned()
            } else {
                format!(
                    "{} / {}",
                    self.search.active_idx + 1,
                    self.search.hits.len()
                )
            };
            ui.label(RichText::new(count_label).color(pal.muted));

            if ui.button("↑").clicked() {
                if let Some(hit) = self.search.step(-1).cloned() {
                    self.jump_to_hit(hit);
                }
            }
            if ui.button("↓").clicked()
                || (resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                if let Some(hit) = self.search.step(1).cloned() {
                    self.jump_to_hit(hit);
                }
            }
            if ui.button("Cerrar").clicked() {
                self.search.open = false;
            }
        });
    }

    fn jump_to_hit(&mut self, hit: SearchHit) {
        self.view_mode = ViewMode::ReflowText;
        self.chapter_index = hit.chapter_index;
        self.scroll_to_block = Some(hit.block_index);
        self.sync_position();
    }

    pub(crate) fn render_banners(&mut self, ui: &mut egui::Ui, pal: ThemePalette) {
        if let Some(err) = self.status_error.clone() {
            egui::Frame::new()
                .fill(pal.error_bg)
                .stroke(Stroke::new(1.0_f32, pal.error_fg))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(err).color(pal.error_fg).strong());
                        if ui.button("Cerrar").clicked() {
                            self.status_error = None;
                        }
                    });
                });
            ui.add_space(6.0);
        }
        if !self.status_warnings.is_empty() {
            egui::Frame::new()
                .fill(pal.panel_bg)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(self.status_warnings.join(" · ")).color(pal.muted));
                        if ui.button("Ocultar").clicked() {
                            self.status_warnings.clear();
                        }
                    });
                });
            ui.add_space(6.0);
        }
    }
}
