use egui::{Context, Frame, RichText, Ui};

use super::{
    controls::{primary, TOUCH},
    theme::{serif_font, ThemePalette},
    AppScreen, OmniBookApp,
};
use crate::model::BookError;

pub(super) fn opening_error(err: BookError) -> String {
    match err {
        BookError::Io { path, source } => {
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("el archivo");
            match source.kind() {
                std::io::ErrorKind::NotFound => format!(
                    "No se encontró «{name}». Si lo moviste, volvé a importarlo desde su nueva ubicación."
                ),
                std::io::ErrorKind::PermissionDenied => format!(
                    "No hay permiso para leer «{name}». Volvé a elegirlo en el selector de archivos."
                ),
                _ => format!("No se pudo leer «{name}». {source}"),
            }
        }
        _ => err.to_string(),
    }
}

pub(super) fn page_error(index: usize) -> String {
    format!("No se pudo mostrar la página {}.", index + 1)
}

impl OmniBookApp {
    pub(super) fn report_storage_error(&mut self) {
        self.status_info = None;
        self.status_error =
            Some("No se pudo guardar en el dispositivo. El cambio sigue en esta sesión.".into());
    }

    pub(super) fn opening_failed(&self) -> bool {
        self.screen == AppScreen::Reader
            && self.book.is_none()
            && self.loading_book_name.is_none()
            && self.status_error.is_some()
    }

    pub(super) fn failure_view(&mut self, ui: &mut Ui, pal: ThemePalette) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.set_max_width((ui.available_width() - 24.).clamp(180., 450.));
                ui.add_space((ui.available_height() * 0.15).clamp(4., 100.));
                let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(50.), egui::Sense::hover());
                let p = ui.painter();
                p.circle_filled(r.center(), 24., pal.error_bg);
                p.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    "!",
                    serif_font(25.),
                    pal.error_fg,
                );
                ui.add_space(6.);
                ui.label(
                    RichText::new("No se pudo abrir el libro")
                        .font(serif_font(21.))
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(self.status_error.as_deref().unwrap_or_default())
                        .size(15.)
                        .color(pal.muted),
                );
                ui.add_space(10.);
                if ui.add(primary("Volver a la biblioteca", pal)).clicked() {
                    self.return_to_library();
                }
            });
        });
    }

    pub(super) fn return_to_library(&mut self) {
        self.screen = AppScreen::Home;
        self.status_error = None;
        self.status_warnings.clear();
        self.status_info = None;
        self.search.dismiss();
        self.focus_mode = false;
        self.sidebar_open = false;
        self.options_open = false;
        self.loading_book_name = None;
        self.active_book_req_id = None;
        self.open_location = None;
    }

    pub(super) fn feedback(&mut self, ctx: &Context, pal: ThemePalette) {
        if self.focus_mode || self.opening_failed() {
            return;
        }
        let importing = self.pending_import_rx.is_some();
        if !importing
            && self.status_error.is_none()
            && self.status_info.is_none()
            && self.status_warnings.is_empty()
        {
            return;
        }
        egui::TopBottomPanel::top("feedback")
            .min_height(TOUCH + 28.)
            .frame(Frame::new().fill(pal.bg).inner_margin(8))
            .show(ctx, |ui| {
                ui.set_max_height((ctx.screen_rect().height() * 0.26).max(68.));
                if importing {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().interact_size.y = TOUCH + 12.;
                        ui.add(egui::Spinner::new().size(24.).color(pal.accent));
                        ui.label(
                            RichText::new("Importando libros…")
                                .size(14.)
                                .color(pal.text),
                        );
                    });
                } else if let Some(err) = self.status_error.as_deref() {
                    if notice(ui, err, pal.error_bg, pal.error_fg, "Cerrar") {
                        self.status_error = None;
                    }
                } else if let Some(msg) = self.status_info.as_deref() {
                    if notice(ui, msg, pal.accent_soft, pal.text, "Cerrar") {
                        self.status_info = None;
                    }
                } else if notice(
                    ui,
                    &self.status_warnings.join(" · "),
                    pal.panel_bg,
                    pal.text,
                    "Ocultar",
                ) {
                    self.status_warnings.clear();
                }
            });
    }
}

fn notice(ui: &mut Ui, text: &str, bg: egui::Color32, ink: egui::Color32, label: &str) -> bool {
    let mut close = false;
    Frame::new()
        .fill(bg)
        .corner_radius(12.)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let width = ui.available_width() - 82.;
                let message = ui.painter().layout(
                    text.to_owned(),
                    egui::FontId::proportional(14.),
                    ink,
                    width,
                );
                let height = (ui.ctx().screen_rect().height() * 0.23).max(TOUCH);
                let area = egui::vec2(width, message.size().y.clamp(TOUCH, height));
                ui.allocate_ui_with_layout(area, egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_max_width(width);
                    ui.add_space(((TOUCH - message.size().y) / 2.).max(0.));
                    egui::ScrollArea::vertical()
                        .id_salt(("notice", text))
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.label(message);
                        });
                });
                close = ui
                    .add_sized(
                        [74., TOUCH],
                        egui::Button::new(RichText::new(label).color(ink)).frame(false),
                    )
                    .clicked();
            });
        });
    close
}
