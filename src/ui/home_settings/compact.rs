use egui::{pos2, vec2, Align2, Button, FontId, Rect, RichText, Sense, Stroke, Ui};

use crate::{
    library::{LibraryState, ReaderTheme},
    model::BookFormat,
    ui::{
        controls::{panel, slider, TOUCH},
        home_sidebar::HomeSection,
        theme::{palette, serif_font, theme_label, ThemePalette},
    },
};

pub(in crate::ui) fn preferences(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &mut LibraryState,
    section: &mut HomeSection,
) -> bool {
    let before = (library.theme, library.font_size);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Ajustes")
                .font(serif_font(26.))
                .color(pal.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(RichText::new("Estadísticas").color(pal.accent))
                .clicked()
            {
                *section = HomeSection::Stats;
            }
        });
    });
    ui.add_space(8.);
    ui.label(RichText::new("Tema de lectura").size(16.).color(pal.text));
    ui.add_space(3.);
    themes(ui, pal, &mut library.theme);
    ui.add_space(12.);
    ui.label(RichText::new("Tamaño de letra").size(16.).color(pal.text));
    ui.add_space(3.);
    panel(pal).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.label(super::reading_sample(library.font_size, pal));
        });
        ui.add_space(8.);
        let size = &mut library.font_size;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if ui
                .add_enabled(*size > 11., Button::new("A−").min_size(vec2(TOUCH, TOUCH)))
                .clicked()
            {
                *size = (*size - 2.).max(11.);
            }
            let w = (ui.available_width() - TOUCH - 65.).max(54.);
            ui.spacing_mut().slider_width = w;
            slider(
                ui,
                pal,
                egui::Slider::new(size, 11.0..=34.)
                    .step_by(1.)
                    .show_value(false),
            );
            ui.add_sized([52., TOUCH], egui::Label::new(format!("{size:.0} pt")));
            if ui
                .add_enabled(*size < 34., Button::new("A+").min_size(vec2(TOUCH, TOUCH)))
                .clicked()
            {
                *size = (*size + 2.).min(34.);
            }
        });
    });
    ui.add_space(12.);
    formats(ui, pal);
    (library.theme, library.font_size) != before
}

fn themes(ui: &mut Ui, pal: ThemePalette, theme: &mut ReaderTheme) {
    let choices = [
        ReaderTheme::Paper,
        ReaderTheme::Sepia,
        ReaderTheme::Obsidian,
        ReaderTheme::Botanical,
    ];
    let cols = if ui.available_width() > 610. { 4 } else { 2 };
    let gap = 9.;
    let w = (ui.available_width() - (cols - 1) as f32 * gap) / cols as f32;
    for row in choices.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &t in row {
                let sample = palette(t);
                let selected = *theme == t;
                let label = theme_label(t);
                let (rect, tap) = ui.allocate_exact_size(vec2(w, 66.), Sense::click());
                tap.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
                });
                let p = ui.painter();
                p.rect_filled(rect, 13., sample.bg);
                let border = if selected || tap.has_focus() {
                    Stroke::new(2.5_f32, pal.accent)
                } else {
                    Stroke::new(1_f32, pal.border)
                };
                p.rect_stroke(rect, 13., border, egui::StrokeKind::Inside);
                let left = rect.left() + 12.;
                p.text(
                    pos2(left, rect.top() + 19.),
                    Align2::LEFT_CENTER,
                    "Aa",
                    serif_font(20.),
                    sample.text,
                );
                p.text(
                    pos2(left, rect.bottom() - 17.),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(14.),
                    sample.text,
                );
                let center = rect.right_top() + vec2(-19., 20.);
                p.circle_stroke(center, 8., Stroke::new(1.4_f32, sample.muted));
                if selected {
                    p.circle_filled(center, 5., sample.accent);
                }
                if tap
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    *theme = t;
                }
            }
        });
    }
}

fn formats(ui: &mut Ui, pal: ThemePalette) {
    let label = format!("{} formatos compatibles", BookFormat::all().len());
    let header = RichText::new(label).size(16.).color(pal.text);
    egui::CollapsingHeader::new(header).show(ui, |ui| {
        let hint = "Algunos formatos requieren herramientas del sistema. Los archivos protegidos pueden no abrirse.";
        ui.label(RichText::new(hint).size(13.).color(pal.muted));
        for format in BookFormat::all() {
            ui.separator();
            ui.horizontal(|ui| {
                let extension = format!(".{}", format.extension.to_uppercase());
                let badge = RichText::new(extension).strong().color(pal.accent);
                ui.add_sized([66., TOUCH], egui::Label::new(badge));
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(format.label).size(15.).color(pal.text));
                    ui.label(RichText::new(format.category).size(13.).color(pal.muted));
                });
            });
        }
    });
}

pub(in crate::ui) fn stats(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    section: &mut HomeSection,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("Estadísticas")
                .font(serif_font(23.))
                .color(pal.text),
        );
        if ui.button("Volver a ajustes").clicked() {
            *section = HomeSection::Settings;
        }
    });
    ui.add_space(10.);
    let st = library.stats();
    let items = [
        ("Libros", st.total_books),
        ("En progreso", st.in_progress),
        ("Notas", st.total_notes),
        ("Marcadores", st.total_bookmarks),
    ];
    let cols = if ui.available_width() >= 570. { 4 } else { 2 };
    let gap = 10.;
    let w = (ui.available_width() - (cols - 1) as f32 * gap) / cols as f32;
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (title, n) in row {
                super::paint_stat_card(ui, pal, title, &n.to_string(), w);
            }
        });
    }
    ui.add_space(10.);
    ui.label(
        RichText::new(format!("{} páginas catalogadas", st.total_pages))
            .color(pal.muted)
            .size(14.),
    );
    ui.add_space(9.);
    if st.formats.is_empty() {
        ui.label(
            RichText::new("Acá vas a ver los formatos de tus libros cuando los importes.")
                .color(pal.muted),
        );
        return;
    }
    ui.label(
        RichText::new("Libros por formato")
            .font(serif_font(19.))
            .color(pal.text),
    );
    panel(pal).show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (ext, count) in st.formats {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
            let p = ui.painter();
            p.text(
                r.left_center(),
                Align2::LEFT_CENTER,
                ext.to_uppercase(),
                FontId::proportional(14.),
                pal.text,
            );
            let track =
                Rect::from_min_size(r.left_center() + vec2(56., -4.), vec2(r.width() - 104., 8.));
            p.rect_filled(track, 4., pal.accent_soft);
            let extent = track.width() * count as f32 / st.total_books.max(1) as f32;
            p.rect_filled(
                Rect::from_min_size(track.min, vec2(extent.max(2.), 8.)),
                4.,
                pal.accent,
            );
            p.text(
                r.right_center(),
                Align2::RIGHT_CENTER,
                count.to_string(),
                FontId::proportional(15.),
                pal.text,
            );
        }
    });
}
