use egui::{Button, Key, RichText, ScrollArea, TextEdit, Ui};

use crate::model::{Book, BookFormat, SearchHit};

use super::{
    controls::touch_spacing, mobile_layout::ViewportClass, theme::ThemePalette, SearchState,
};

impl SearchState {
    pub(super) fn render_bar(
        &mut self,
        ui: &mut Ui,
        pal: ThemePalette,
        book: &Book,
    ) -> Option<SearchHit> {
        ui.separator();
        let compact = ui.available_width() < 740.;
        let touch = ViewportClass::from_screen(ui.ctx()).is_compact();
        if touch {
            touch_spacing(ui);
        }
        let mut jumped = None;
        ui.horizontal(|ui| {
            let width = if compact {
                ui.available_width() - 85.
            } else {
                260.
            };
            let field = ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Buscar en el libro")
                    .desired_width(width)
                    .margin(egui::Margin::symmetric(8, if touch { 16 } else { 6 })),
            );
            if self.focus_requested {
                field.request_focus();
                self.focus_requested = false;
            }
            self.update_for_book(book);
            if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let delta = if ui.input(|i| i.modifiers.shift) {
                    -1
                } else {
                    1
                };
                jumped = self.step(delta).cloned();
                field.request_focus();
            }
            if !compact {
                jumped = self.result_controls(ui, pal, book).or(jumped.take());
            }
            if ui.button("Cerrar").clicked() {
                self.dismiss();
            }
        });
        if compact && self.open {
            ui.horizontal(|ui| jumped = self.result_controls(ui, pal, book).or(jumped.take()));
        }
        if jumped.is_some() {
            self.show_results_list = false;
        }
        if self.show_results_list && !self.hits.is_empty() {
            let height = (ui.ctx().screen_rect().height() * 0.25).min(180.);
            ScrollArea::vertical()
                .id_salt("search_results_preview")
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (idx, hit) in self.hits.iter().take(60).enumerate() {
                        let loc = match hit.page_index {
                            Some(pg) => format!("Pág. {}", pg + 1),
                            None => format!("Cap. {}", hit.chapter_index + 1),
                        };
                        let item = Button::new(format!("{loc} · {}", hit.snippet))
                            .wrap()
                            .selected(idx == self.active_idx)
                            .min_size(egui::vec2(
                                ui.available_width(),
                                ui.spacing().interact_size.y,
                            ));
                        if ui.add(item).clicked() {
                            self.active_idx = idx;
                            jumped = Some(hit.clone());
                            self.show_results_list = false;
                        }
                    }
                    if self.hits.len() > 60 {
                        ui.label(
                            RichText::new("Usá Siguiente para recorrer todas las coincidencias.")
                                .color(pal.muted),
                        );
                    }
                });
        }
        jumped
    }

    fn result_controls(
        &mut self,
        ui: &mut Ui,
        pal: ThemePalette,
        book: &Book,
    ) -> Option<SearchHit> {
        if self.hits.is_empty() {
            let hint = if book.format == BookFormat::Pdf && book.chapters.is_empty() {
                "Este PDF no tiene texto disponible para buscar."
            } else if self.query.trim().is_empty() {
                "Podés buscar sin tildes."
            } else {
                "Sin coincidencias"
            };
            ui.add(egui::Label::new(RichText::new(hint).color(pal.muted)).wrap());
            return None;
        }
        ui.spacing_mut().button_padding.x = 6.;
        let label = format!("{} de {}", self.active_idx + 1, self.hits.len());
        if ui
            .add(
                Button::new(label)
                    .selected(self.show_results_list)
                    .min_size(egui::vec2(64., ui.spacing().interact_size.y)),
            )
            .on_hover_text("Ver u ocultar coincidencias")
            .clicked()
        {
            self.show_results_list = !self.show_results_list;
        }
        if ui
            .button("Anterior")
            .on_hover_text("Anterior (Mayús + Enter)")
            .clicked()
        {
            return self.step(-1).cloned();
        }
        if ui
            .button("Siguiente")
            .on_hover_text("Siguiente (Enter)")
            .clicked()
        {
            return self.step(1).cloned();
        }
        None
    }

    pub(super) fn dismiss(&mut self) {
        self.clear();
        self.open = false;
        self.focus_requested = false;
    }
}
