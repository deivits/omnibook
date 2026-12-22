pub(super) mod compact;

use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::formats::external_tool_status;
use crate::library::{LibraryState, ReaderTheme};
use crate::model::{BookFormat, FormatSpec};
use crate::ui::book_cover_art::truncate_chars;
use crate::ui::bookshelf_3d::ShelfAction;
use crate::ui::home_sections::render_heading;
use crate::ui::theme::{serif_font, theme_label, ThemePalette, ALL_THEMES};

/// Returns `(columns, card_width, gap)` for the responsive format grid so no card ever crushes.
pub fn format_grid_layout(available_width: f32) -> (usize, f32, f32) {
    let gap = 10.0_f32;
    let min_card_w = 215.0_f32;
    let safe_w = available_width.max(180.0);
    let cols = ((safe_w + gap) / (min_card_w + gap))
        .floor()
        .clamp(1.0, 4.0) as usize;
    let card_w = ((safe_w - gap * (cols.saturating_sub(1)) as f32) / cols as f32).max(175.0);
    (cols, card_w, gap)
}

pub fn render_stats_view(ui: &mut Ui, pal: ThemePalette, library: &LibraryState) {
    render_heading(
        ui,
        pal,
        "Estadísticas",
        "Panorama general de tu biblioteca digital.",
    );
    let st = library.stats();
    let kpis = [
        ("Libros", st.total_books.to_string()),
        ("En progreso", st.in_progress.to_string()),
        ("Notas", st.total_notes.to_string()),
        ("Marcadores", st.total_bookmarks.to_string()),
        ("Páginas catalogadas", st.total_pages.to_string()),
    ];
    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
        let avail = ui.available_width();
        let gap = 12.0_f32;
        let cols = ((avail + gap) / (170.0 + gap)).floor().clamp(1.0, 5.0) as usize;
        let card_w = ((avail - gap * (cols.saturating_sub(1)) as f32) / cols as f32).max(140.0);
        for row in kpis.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, value) in row {
                    paint_stat_card(ui, pal, label, value, card_w);
                }
            });
            ui.add_space(gap);
        }

        if !st.formats.is_empty() {
            ui.add_space(10.0);
            ui.label(
                RichText::new("Distribución por formato")
                    .font(serif_font(16.0))
                    .color(pal.text),
            );
            ui.add_space(8.0);
            let f_gap = 8.0_f32;
            let f_cols = ((avail + f_gap) / (118.0 + f_gap)).floor().clamp(2.0, 8.0) as usize;
            let pill_w =
                ((avail - f_gap * (f_cols.saturating_sub(1)) as f32) / f_cols as f32).max(96.0);
            for row in st.formats.chunks(f_cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = f_gap;
                    for (ext, count) in row {
                        paint_count_pill(ui, pal, ext, *count, pill_w);
                    }
                });
                ui.add_space(f_gap);
            }
        }
    });
}

fn reading_sample(size: f32, pal: ThemePalette) -> RichText {
    RichText::new("Un capítulo más.")
        .font(serif_font(size))
        .color(pal.text)
}

pub fn render_settings_view(
    ui: &mut Ui,
    pal: ThemePalette,
    theme: &mut ReaderTheme,
    font_size: &mut f32,
    action: &mut Option<ShelfAction>,
) -> bool {
    let mut changed = false;
    render_heading(
        ui,
        pal,
        "Configuración",
        "Elegí la apariencia del lector y consultá los formatos disponibles.",
    );

    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
        ui.label(
            RichText::new("Tema de lectura")
                .font(serif_font(16.0))
                .color(pal.text),
        );
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for t in ALL_THEMES {
                if ui.selectable_label(*theme == t, theme_label(t)).clicked() && *theme != t {
                    *theme = t;
                    changed = true;
                }
            }
        });
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Tamaño de letra").color(pal.text));
            let control = egui::Slider::new(font_size, 11.0..=34.0).suffix(" pt");
            changed |= super::controls::slider(ui, pal, control).changed();
            ui.add_space(8.);
            ui.add(egui::Label::new(reading_sample(*font_size, pal)).extend());
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui.button("+ Cargar libros...").clicked() {
                *action = Some(ShelfAction::LoadBooks);
            }
            if ui.button("+ Importar carpeta...").clicked() {
                *action = Some(ShelfAction::LoadFolder);
            }
        });

        ui.add_space(20.0);
        ui.separator();
        ui.add_space(12.0);
        ui.label(
            RichText::new("20 formatos compatibles")
                .font(serif_font(16.0))
                .color(pal.text),
        );
        ui.label(
            RichText::new("Pasa el cursor por cada formato para ver el motor que lo procesa.")
                .size(12.0)
                .color(pal.muted),
        );
        ui.add_space(10.0);

        let (cols, card_w, gap) = format_grid_layout(ui.available_width());
        for row in BookFormat::all().chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for spec in row {
                    paint_format_card(ui, pal, spec, card_w);
                }
            });
            ui.add_space(gap);
        }

        ui.add_space(8.0);
        let ready: Vec<&str> = external_tool_status()
            .into_iter()
            .filter(|(_, ok)| *ok)
            .map(|(t, _)| t)
            .collect();
        let tools_text = if ready.is_empty() {
            "Herramientas del sistema: solo motor nativo Rust".to_owned()
        } else {
            format!("Herramientas del sistema activas: {}", ready.join(", "))
        };
        ui.label(RichText::new(tools_text).size(11.5).color(pal.muted));
    });

    changed
}

fn paint_format_card(ui: &mut Ui, pal: ThemePalette, spec: &FormatSpec, width: f32) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::hover());
    let hovered = resp.hovered();
    let p = ui.painter();

    p.rect_filled(
        rect,
        7.0,
        if hovered {
            pal.accent_soft
        } else {
            pal.surface
        },
    );
    p.rect_stroke(
        rect,
        7.0,
        Stroke::new(1.0_f32, if hovered { pal.accent } else { pal.border }),
        egui::StrokeKind::Inside,
    );

    let badge = Rect::from_min_max(
        rect.left_top() + Vec2::new(7.0, 8.0),
        Pos2::new(rect.left() + 65.0, rect.bottom() - 8.0),
    );
    p.rect_filled(badge, 5.0, pal.accent_soft);
    p.text(
        badge.center(),
        Align2::CENTER_CENTER,
        format!(".{}", spec.extension.to_uppercase()),
        FontId::monospace(10.5),
        pal.accent,
    );

    let tx = badge.right() + 10.0;
    let max_chars = (((rect.right() - tx - 8.0) / 6.8).floor() as usize).max(10);
    p.text(
        Pos2::new(tx, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        truncate_chars(spec.label, max_chars),
        FontId::proportional(12.5),
        pal.text,
    );
    p.text(
        Pos2::new(tx, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        truncate_chars(spec.category, max_chars),
        FontId::proportional(10.5),
        pal.muted,
    );

    resp.on_hover_text(format!(
        ".{} · {}\nMotor: {}",
        spec.extension.to_uppercase(),
        spec.label,
        spec.engine
    ));
}

fn paint_stat_card(ui: &mut Ui, pal: ThemePalette, label: &str, value: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 76.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 8.0, pal.surface);
    p.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    p.text(
        Pos2::new(rect.left() + 16.0, rect.top() + 28.0),
        Align2::LEFT_CENTER,
        value,
        serif_font(26.0),
        pal.accent,
    );
    p.text(
        Pos2::new(rect.left() + 16.0, rect.bottom() - 18.0),
        Align2::LEFT_CENTER,
        truncate_chars(label, 20),
        FontId::proportional(12.0),
        pal.muted,
    );
}

fn paint_count_pill(ui: &mut Ui, pal: ThemePalette, ext: &str, count: usize, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 6.0, pal.surface);
    p.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0_f32, pal.border),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!(".{ext} · {count}"),
        FontId::proportional(12.0),
        pal.text,
    );
}
