use std::path::PathBuf;

use egui::{Align, Color32, Layout, RichText, ScrollArea, Stroke, Ui};

use crate::library::LibraryState;
use crate::model::BookFormat;
use crate::ui::reader_view::ReaderAction;
use crate::ui::theme::ThemePalette;

pub fn render_welcome(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
) -> Option<ReaderAction> {
    let mut action = None;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let max_w = 780.0_f32.min(ui.available_width() - 24.0).max(280.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(max_w);
                ui.add_space(28.0);
                ui.label(RichText::new("OmniBook").size(34.0).strong());
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Lector universal en Rust para 20 formatos de libros y documentos",
                    )
                    .size(15.0)
                    .color(pal.muted),
                );
                ui.add_space(18.0);

                ui.horizontal(|ui| {
                    let btn = egui::Button::new(
                        RichText::new("  Abrir archivo...  ")
                            .size(15.0)
                            .color(Color32::WHITE),
                    )
                    .fill(pal.accent);
                    if ui.add(btn).clicked() {
                        action = Some(ReaderAction::PickFile);
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("o arrastra y suelta un libro en esta ventana")
                            .color(pal.muted),
                    );
                });

                if !library.recent.is_empty() {
                    ui.add_space(24.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                        ui.label(RichText::new("Lecturas recientes").strong().size(16.0));
                    });
                    ui.add_space(6.0);
                    for recent in library.recent.iter().take(6) {
                        let text = format!(
                            "[{}]  {}  —  Cap. {}, Pág. {}",
                            recent.format_ext.to_uppercase(),
                            recent.title,
                            recent.chapter_index + 1,
                            recent.page_index + 1
                        );
                        if ui
                            .add_sized([max_w, 30.0], egui::Button::new(text))
                            .on_hover_text(&recent.path)
                            .clicked()
                        {
                            action = Some(ReaderAction::OpenRecent(PathBuf::from(&recent.path)));
                        }
                    }
                }

                ui.add_space(24.0);
                ui.separator();
                ui.add_space(10.0);
                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    ui.label(
                        RichText::new("Formatos compatibles (20)")
                            .strong()
                            .size(16.0),
                    );
                });
                ui.add_space(8.0);

                egui::Grid::new("welcome_formats_grid")
                    .num_columns(4)
                    .spacing([10.0, 10.0])
                    .show(ui, |ui| {
                        for (idx, spec) in BookFormat::all().iter().enumerate() {
                            egui::Frame::new()
                                .fill(pal.surface)
                                .stroke(Stroke::new(1.0_f32, pal.border))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_min_width(155.0);
                                    ui.label(
                                        RichText::new(format!(
                                            ".{}",
                                            spec.extension.to_uppercase()
                                        ))
                                        .strong()
                                        .color(pal.accent),
                                    );
                                    ui.label(RichText::new(spec.label).size(12.0));
                                    ui.label(
                                        RichText::new(spec.category).size(11.0).color(pal.muted),
                                    );
                                });
                            if idx % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(24.0);
            });
        });
    action
}
