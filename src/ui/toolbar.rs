use std::collections::HashSet;

use egui::{RichText, Stroke};

use crate::model::{Book, SearchHit, ViewMode};
use crate::ui::home_sidebar::{brand_button, BRAND_HEIGHT};
use crate::ui::theme::ThemePalette;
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
}

impl OmniBookApp {
    pub(crate) fn render_toolbar(&mut self, ctx: &egui::Context, pal: ThemePalette) {
        let top_m = self.safe_insets.top_margin_i8(8);
        let side_m = if self.last_viewport.is_compact() {
            8
        } else {
            15
        };
        egui::TopBottomPanel::top("omnibook_toolbar")
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(pal.panel_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .inner_margin(egui::Margin {
                        left: side_m,
                        right: side_m,
                        top: top_m,
                        bottom: 8,
                    }),
            )
            .show(ctx, |ui| {
                if self.search.open {
                    ui.set_max_height(ctx.screen_rect().height() * 0.72);
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), BRAND_HEIGHT),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| self.reader_row(ui, pal),
                );

                if self.screen == AppScreen::Reader
                    && self.search.open
                    && !(self.last_viewport.is_compact() && self.sidebar_open)
                {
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
        let compact = self.last_viewport.is_compact();
        if compact {
            super::controls::touch_spacing(ui);
            if self.book.is_none() {
                if ui.button("Volver a la biblioteca").clicked() {
                    self.return_to_library();
                }
                return;
            }
            if self.sidebar_open {
                if ui.button("Volver al libro").clicked() {
                    self.sidebar_open = false;
                }
                return;
            }
        }
        let center = ui.available_rect_before_wrap().center().x;
        ui.spacing_mut().item_spacing.x = if compact { 3. } else { 6. };
        ui.spacing_mut().button_padding = if compact {
            egui::vec2(6., 4.)
        } else {
            egui::vec2(10., 5.)
        };
        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
        let (back_clicked, toc_clicked) = if compact {
            crate::ui::mobile_layout::render_compact_reader_nav(ui, pal)
        } else {
            let back = brand_button(ui, pal)
                .on_hover_text("Volver a la biblioteca (Esc)")
                .clicked();
            ui.add_space(6.);
            let toc = ui
                .selectable_label(self.sidebar_open, "☰")
                .on_hover_text("Contenido, estudio y libros recientes")
                .clicked();
            (back, toc)
        };
        if back_clicked {
            self.return_to_library();
            return;
        }
        if toc_clicked && self.book.is_some() {
            self.sidebar_open = !self.sidebar_open;
        }
        let Some(book) = &self.book else { return };
        let bookmarked =
            self.library
                .has_bookmark(&book.source_path, self.chapter_index, self.page_index);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let focus_lbl = if compact { "Foco" } else { "Foco   F11" };
            if ui
                .add(
                    egui::Button::new(RichText::new(focus_lbl).strong().color(pal.text))
                        .fill(pal.accent_soft)
                        .stroke(Stroke::NONE)
                        .min_size(egui::vec2(48., ui.spacing().interact_size.y))
                        .corner_radius(14.),
                )
                .on_hover_text("Solo el libro · Salir con F11 o Esc")
                .clicked()
            {
                self.focus_mode = true;
                ui.ctx().request_repaint();
            }
            if !compact {
                let act = crate::ui::mobile_layout::render_desktop_reader_actions(
                    ui,
                    self.search.open,
                    bookmarked,
                );
                self.apply_reader_menu_action(act);
            }
            if compact {
                if ui
                    .add_sized([48., 48.], egui::Button::new("Vista"))
                    .clicked()
                {
                    self.options_open = true;
                }
            } else {
                ui.menu_button("Vista", |ui| self.desktop_options(ui));
            }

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

    pub(super) fn apply_reader_menu_action(
        &mut self,
        act: Option<crate::ui::mobile_layout::CompactMenuAction>,
    ) {
        use crate::ui::mobile_layout::CompactMenuAction as A;
        match act {
            Some(A::ToggleBookmark) => self.toggle_current_bookmark(),
            Some(A::ToggleSearch) => {
                if self.search.open {
                    self.search.dismiss();
                } else {
                    self.search.open = true;
                    self.search.focus_requested = true;
                }
            }
            Some(A::NewNote) => self.open_note_composer(None, String::new()),
            None => {}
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
}
