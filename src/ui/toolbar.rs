use std::collections::HashSet;

use egui::{Key, RichText, ScrollArea, Stroke};

use crate::model::{Book, BookFormat, SearchHit, ViewMode};
use crate::ui::home_sidebar::{brand_button, HomeSection, BRAND_HEIGHT};
use crate::ui::theme::{theme_label, ThemePalette};
use crate::ui::virtual_book::VirtualBookState;
use crate::ui::{AppScreen, OmniBookApp};

#[derive(Debug, Default)]
pub struct SearchState {
    pub open: bool,
    pub focus_requested: bool,
    pub show_results_list: bool,
    pub query: String,
    pub hits: Vec<SearchHit>,
    matched_blocks: HashSet<(usize, usize)>,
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
        self.matched_blocks = self
            .hits
            .iter()
            .map(|h| (h.chapter_index, h.block_index))
            .collect();
        self.active_idx = 0;
        if !self.hits.is_empty() {
            self.show_results_list = true;
        }
    }

    pub fn is_match(&self, chapter_index: usize, block_index: usize) -> bool {
        self.matched_blocks.contains(&(chapter_index, block_index))
    }

    pub fn invalidate(&mut self) {
        self.last_searched.clear();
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
        self.matched_blocks.clear();
        self.active_idx = 0;
        self.last_searched.clear();
        self.show_results_list = false;
    }

    fn render_bar(
        &mut self,
        ui: &mut egui::Ui,
        pal: ThemePalette,
        book: &Book,
    ) -> Option<SearchHit> {
        let mut jumped = None;
        ui.separator();
        ui.horizontal(|ui| {
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(240.0)
                    .hint_text("Buscar (sin importar tildes)..."),
            );
            if self.focus_requested {
                resp.request_focus();
                self.focus_requested = false;
            }
            self.update_for_book(book);

            let is_pdf_indexing = book.format == BookFormat::Pdf && book.chapters.is_empty();
            let count_label = if is_pdf_indexing {
                "Indexando texto del PDF...".to_owned()
            } else if self.hits.is_empty() {
                "0 resultados".to_owned()
            } else {
                format!("{} / {}", self.active_idx + 1, self.hits.len())
            };
            ui.label(RichText::new(count_label).color(pal.muted));

            if ui
                .button("↑")
                .on_hover_text("Anterior (Shift+Enter)")
                .clicked()
            {
                jumped = self.step(-1).cloned();
            }
            let enter = resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let shift = ui.input(|i| i.modifiers.shift);
            if ui.button("↓").on_hover_text("Siguiente (Enter)").clicked() || (enter && !shift) {
                jumped = self.step(1).cloned();
            } else if enter && shift {
                jumped = self.step(-1).cloned();
            }
            if !self.hits.is_empty()
                && ui
                    .selectable_label(self.show_results_list, "Resultados")
                    .clicked()
            {
                self.show_results_list = !self.show_results_list;
            }
            if ui.button("Cerrar").clicked() {
                self.open = false;
            }
        });

        if self.show_results_list && !self.hits.is_empty() {
            ui.add_space(4.0);
            ScrollArea::vertical()
                .id_salt("search_results_preview")
                .max_height(132.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (idx, hit) in self.hits.iter().take(60).enumerate() {
                        let selected = idx == self.active_idx;
                        let loc = match hit.page_index {
                            Some(pg) => format!("Pág. {}", pg + 1),
                            None => format!("Cap. {}", hit.chapter_index + 1),
                        };
                        let label = format!("{loc} · {}", hit.snippet);
                        if ui.selectable_label(selected, label).clicked() {
                            self.active_idx = idx;
                            jumped = Some(hit.clone());
                        }
                    }
                    if self.hits.len() > 60 {
                        ui.label(
                            RichText::new(format!(
                                "… y {} resultados más (usa ↑ / ↓)",
                                self.hits.len() - 60
                            ))
                            .size(11.0)
                            .color(pal.muted),
                        );
                    }
                });
        }
        jumped
    }
}

impl OmniBookApp {
    pub(crate) fn render_toolbar(&mut self, ctx: &egui::Context, pal: ThemePalette) {
        egui::TopBottomPanel::top("omnibook_toolbar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(pal.panel_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin::symmetric(15, 8)),
            )
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), BRAND_HEIGHT),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| self.reader_row(ui, pal),
                );

                if self.screen == AppScreen::Reader && self.search.open {
                    let hit = self
                        .book
                        .as_ref()
                        .and_then(|book| self.search.render_bar(ui, pal, book));
                    if let Some(hit) = hit {
                        self.jump_to_hit(hit);
                    }
                }
            });
    }

    fn reader_row(&mut self, ui: &mut egui::Ui, pal: ThemePalette) {
        let center = ui.available_rect_before_wrap().center().x;
        ui.spacing_mut().item_spacing.x = 6.;
        ui.spacing_mut().button_padding = egui::vec2(10., 5.);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
        if brand_button(ui, pal)
            .on_hover_text("Volver a la biblioteca (Esc)")
            .clicked()
        {
            self.home_section = HomeSection::Library;
            self.active_collection = None;
            self.screen = AppScreen::Home;
            return;
        }
        ui.add_space(6.);
        if ui
            .selectable_label(self.sidebar_open, "☰")
            .on_hover_text("Contenido, estudio y libros recientes")
            .clicked()
        {
            self.sidebar_open = !self.sidebar_open;
        }
        let Some(book) = &self.book else { return };
        let bookmarked =
            self.library
                .has_bookmark(&book.source_path, self.chapter_index, self.page_index);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("Foco   F11").strong().color(pal.text))
                        .fill(pal.accent_soft)
                        .stroke(Stroke::NONE)
                        .corner_radius(14.),
                )
                .on_hover_text("Solo el libro · Salir con F11 o Esc")
                .clicked()
            {
                self.focus_mode = true;
                ui.ctx().request_repaint();
            }
            if ui
                .selectable_label(self.search.open, "Buscar")
                .on_hover_text("Buscar en el libro (Ctrl+F)")
                .clicked()
            {
                self.search.open = !self.search.open;
                self.search.focus_requested = self.search.open;
            }
            if ui
                .button("Notas")
                .on_hover_text("Nueva nota de estudio (Ctrl+N)")
                .clicked()
            {
                self.open_note_composer(None, String::new());
            }
            let star = if bookmarked { "★" } else { "☆" };
            if ui
                .selectable_label(bookmarked, RichText::new(star).size(19.))
                .on_hover_text("Marcador (Ctrl+B)")
                .clicked()
            {
                self.toggle_current_bookmark();
            }
            ui.separator();
            ui.menu_button("Vista", |ui| self.reading_options(ui));

            let mut slot = ui.available_rect_before_wrap();
            let half = (center - slot.left()).min(slot.right() - center);
            if half >= 64. {
                slot.min.x = center - half;
                slot.max.x = center + half;
            }
            if let Some(book) = &self.book {
                let title = book.display_title();
                ui.put(
                    slot,
                    egui::Label::new(RichText::new(title).color(pal.muted)).truncate(),
                )
                .on_hover_text(title);
            }
        });
    }

    fn reading_options(&mut self, ui: &mut egui::Ui) {
        if let Some((has_chapters, has_visual_pages, uses_visual_spreads)) =
            self.book.as_ref().map(|b| {
                (
                    !b.chapters.is_empty(),
                    !b.visual_pages.is_empty(),
                    VirtualBookState::uses_visual_spreads(b),
                )
            })
        {
            let prev_mode = self.view_mode;
            ui.selectable_value(&mut self.view_mode, ViewMode::VirtualBook, "Libro 3D");
            if has_chapters {
                ui.selectable_value(&mut self.view_mode, ViewMode::ReflowText, "Texto");
            }
            if has_visual_pages {
                ui.selectable_value(&mut self.view_mode, ViewMode::VisualPages, "Páginas");
            }
            if prev_mode != self.view_mode && self.view_mode == ViewMode::VirtualBook {
                if uses_visual_spreads {
                    self.virtual_book.sync_to_page(self.page_index);
                } else {
                    self.virtual_book.sync_to_chapter(self.chapter_index);
                }
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Tema");
            self.render_theme_combo(ui);
        });
        ui.horizontal(|ui| {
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
        });
    }

    fn render_theme_combo(&mut self, ui: &mut egui::Ui) {
        let prev_theme = self.library.theme;
        egui::ComboBox::from_id_salt("theme_select")
            .selected_text(theme_label(self.library.theme))
            .show_ui(ui, |ui| {
                for t in crate::ui::theme::ALL_THEMES {
                    ui.selectable_value(&mut self.library.theme, t, theme_label(t));
                }
            });
        if self.library.theme != prev_theme {
            let _ = self.library.save_default();
        }
    }

    pub(crate) fn jump_to_hit(&mut self, hit: SearchHit) {
        let uses_visual = self
            .book
            .as_ref()
            .is_some_and(VirtualBookState::uses_visual_spreads);
        match self.view_mode {
            ViewMode::VirtualBook if uses_visual => {
                if let Some(pg) = hit.page_index {
                    self.set_page(pg);
                } else {
                    self.view_mode = ViewMode::ReflowText;
                    self.chapter_index = hit.chapter_index;
                    self.scroll_to_block = Some(hit.block_index);
                    self.sync_position();
                }
            }
            ViewMode::VirtualBook => {
                self.chapter_index = hit.chapter_index;
                if let Some(pg) = self
                    .virtual_book
                    .sync_to_block(hit.chapter_index, hit.block_index)
                {
                    self.page_index = pg;
                }
                self.sync_position();
            }
            ViewMode::VisualPages => {
                if let Some(pg) = hit.page_index {
                    self.set_page(pg);
                } else {
                    self.view_mode = ViewMode::ReflowText;
                    self.chapter_index = hit.chapter_index;
                    self.scroll_to_block = Some(hit.block_index);
                    self.sync_position();
                }
            }
            ViewMode::ReflowText => {
                self.chapter_index = hit.chapter_index;
                self.scroll_to_block = Some(hit.block_index);
                self.sync_position();
            }
        }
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
        if let Some(info) = self.status_info.clone() {
            egui::Frame::new()
                .fill(pal.accent_soft)
                .stroke(Stroke::new(1.0_f32, pal.accent))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(info).color(pal.text));
                        if ui.button("Cerrar").clicked() {
                            self.status_info = None;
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
