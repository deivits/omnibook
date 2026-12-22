use super::{
    controls::{sheet, TOUCH},
    mobile_layout::{render_theme_combo, CompactMenuAction},
    theme::{serif_font, ThemePalette},
    virtual_book::VirtualBookState,
    OmniBookApp,
};
use crate::model::ViewMode;
use egui::{Button, Context, RichText, Ui};

impl OmniBookApp {
    pub(super) fn reader_options(&mut self, ctx: &Context, pal: ThemePalette) {
        let mut close = false;
        let mut action = None;
        let wide = super::controls::short_landscape(ctx);
        let max_width = if wide { 580. } else { 372. };
        let dismiss = sheet(ctx, "reader_options", max_width, pal, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Lectura")
                        .font(serif_font(23.))
                        .color(pal.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui.button("Cerrar").clicked();
                });
            });
            ui.separator();
            if wide {
                ui.columns(2, |cols| {
                    cols[0].horizontal_wrapped(|ui| close |= self.reading_modes(ui));
                    self.reading_style(&mut cols[0]);
                    action = self.reading_actions(&mut cols[1]);
                });
            } else {
                ui.horizontal_wrapped(|ui| close |= self.reading_modes(ui));
                self.reading_style(ui);
                ui.separator();
                action = self.reading_actions(ui);
            }
            ui.add_space(4.);
            ui.label(
                RichText::new("En modo Foco, tocá el centro para volver a ver los controles.")
                    .size(13.)
                    .color(pal.muted),
            );
        });
        if dismiss || close || action.is_some() {
            self.options_open = false;
        }
        self.apply_reader_menu_action(action);
    }

    fn reading_actions(&self, ui: &mut Ui) -> Option<CompactMenuAction> {
        let bookmarked = self.book.as_ref().is_some_and(|book| {
            self.library
                .has_bookmark(&book.source_path, self.chapter_index, self.page_index)
        });
        let marker = if bookmarked {
            "Quitar marcador"
        } else {
            "Guardar marcador"
        };
        let search = if self.search.open {
            "Cerrar búsqueda"
        } else {
            "Buscar en el libro"
        };
        let note = if self.note_composer.open {
            "Seguir escribiendo"
        } else {
            "Nueva nota"
        };
        for (label, act) in [
            (search, CompactMenuAction::ToggleSearch),
            (marker, CompactMenuAction::ToggleBookmark),
            (note, CompactMenuAction::NewNote),
        ] {
            if ui
                .add_sized([ui.available_width(), TOUCH], Button::new(label))
                .clicked()
            {
                return Some(act);
            }
        }
        None
    }

    fn reading_modes(&mut self, ui: &mut Ui) -> bool {
        let Some(book) = &self.book else { return false };
        let before = self.view_mode;
        if !book.chapters.is_empty() {
            ui.selectable_value(&mut self.view_mode, ViewMode::ReflowText, "Texto");
        }
        if !book.visual_pages.is_empty() {
            ui.selectable_value(&mut self.view_mode, ViewMode::VisualPages, "Páginas");
        }
        ui.selectable_value(&mut self.view_mode, ViewMode::VirtualBook, "Libro 3D");
        if before == self.view_mode {
            return false;
        }
        if self.view_mode == ViewMode::VirtualBook {
            if VirtualBookState::uses_visual_spreads(book) {
                self.virtual_book.sync_to_page(self.page_index);
            } else {
                self.virtual_book.sync_to_chapter(self.chapter_index);
            }
        }
        true
    }

    fn reading_style(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Tema");
            if render_theme_combo(ui, &mut self.library.theme) {
                let _ = self.library.save_default();
            }
        });
        if self.view_mode == ViewMode::VirtualBook
            && self
                .book
                .as_ref()
                .is_some_and(VirtualBookState::uses_visual_spreads)
        {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let visual = self.view_mode == ViewMode::VisualPages;
            let w = ui.spacing().interact_size.y.max(36.);
            let scale = if visual {
                format!("{:.0}%", self.library.zoom * 100.)
            } else {
                format!("{:.0} pt", self.library.font_size)
            };
            if ui
                .add_sized([w, w], Button::new(if visual { "−" } else { "A−" }))
                .clicked()
            {
                self.adjust_scale(-1.);
            }
            ui.add_sized([54., w], egui::Label::new(scale));
            if ui
                .add_sized([w, w], Button::new(if visual { "+" } else { "A+" }))
                .clicked()
            {
                self.adjust_scale(1.);
            }
            let fitted = self.fit_width && (self.library.zoom - 1.).abs() < 0.005;
            if visual && ui.selectable_label(fitted, "Ajustar").clicked() {
                self.fit_width = true;
                self.library.zoom = 1.;
            }
        });
    }
    pub(super) fn desktop_options(&mut self, ui: &mut Ui) {
        self.reading_modes(ui);
        ui.separator();
        self.reading_style(ui);
    }
}
