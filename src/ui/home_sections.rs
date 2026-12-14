use std::path::PathBuf;

use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::library::LibraryState;
use crate::study::NoteColor;
use crate::ui::book_cover_art::{book_binding_style, shade_color, truncate_chars};
use crate::ui::bookshelf_3d::ShelfAction;
pub use crate::ui::home_settings::{format_grid_layout, render_settings_view, render_stats_view};
use crate::ui::home_sidebar::HomeSection;
use crate::ui::theme::{note_color_visuals, serif_font, ThemePalette};

pub fn render_collections_strip(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    let cols = library.collections_summary();
    if cols.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("★").size(14.0).color(pal.accent));
        ui.label(
            RichText::new("Colecciones")
                .font(serif_font(19.0))
                .color(pal.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let link = egui::Button::new(RichText::new("Ver todo →").size(12.5).color(pal.muted))
                .frame(false);
            if ui.add(link).clicked() {
                *section = HomeSection::Collections;
            }
        });
    });
    ui.add_space(10.0);
    let top_cols: Vec<(String, usize)> = cols.into_iter().take(4).collect();
    render_collection_grid(ui, pal, &top_cols, active_collection, section);
}

pub fn render_collections_view(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    render_heading(
        ui,
        pal,
        "Colecciones",
        "Organizadas automáticamente desde tus carpetas.",
    );
    let cols = library.collections_summary();
    if cols.is_empty() {
        ui.label(
            RichText::new("Importa una carpeta o agrega libros para ver colecciones.")
                .color(pal.muted),
        );
        return;
    }
    render_collection_grid(ui, pal, &cols, active_collection, section);
}

fn render_collection_grid(
    ui: &mut Ui,
    pal: ThemePalette,
    cols: &[(String, usize)],
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    let gap = 14.0_f32;
    let avail = ui.available_width().max(225.0);
    let per_row = ((avail + gap) / (225.0 + gap)).floor().clamp(1.0, 4.0) as usize;
    for row in cols.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (name, count) in row {
                render_collection_card(ui, pal, name, *count, active_collection, section);
            }
        });
        ui.add_space(gap);
    }
}

pub fn render_bookmarks_view(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    action: &mut Option<ShelfAction>,
) {
    render_heading(
        ui,
        pal,
        "Marcadores",
        "Tus puntos de retorno en toda la biblioteca.",
    );
    let mut any = false;
    for book in &library.recent {
        if book.bookmarks.is_empty() {
            continue;
        }
        any = true;
        ui.label(
            RichText::new(&book.title)
                .font(serif_font(16.0))
                .color(pal.text),
        );
        ui.add_space(4.0);
        for bm in &book.bookmarks {
            let txt = format!(
                "★  {} · Pág. {}, Cap. {}",
                bm.label,
                bm.page_index + 1,
                bm.chapter_index + 1
            );
            if ui.button(txt).clicked() {
                *action = Some(ShelfAction::OpenBookAt {
                    path: PathBuf::from(&book.path),
                    chapter_index: bm.chapter_index,
                    page_index: bm.page_index,
                });
            }
        }
        ui.add_space(10.0);
    }
    if !any {
        ui.label(
            RichText::new("Todavía no guardaste marcadores. Usa ★ o Ctrl+B mientras lees.")
                .color(pal.muted),
        );
    }
}

pub fn render_notes_view(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    filter: &mut Option<NoteColor>,
    action: &mut Option<ShelfAction>,
) {
    render_heading(
        ui,
        pal,
        "Cuaderno de Notas",
        "Todas tus anotaciones y resaltados reunidos.",
    );
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(filter, None, "Todas");
        for c in NoteColor::ALL {
            let (bar, _) = note_color_visuals(c, pal.dark_mode);
            ui.selectable_value(filter, Some(c), RichText::new(c.label()).color(bar));
        }
    });
    ui.add_space(10.0);

    let mut any = false;
    for book in &library.recent {
        let matching: Vec<_> = book
            .notes
            .iter()
            .filter(|n| filter.is_none_or(|f| f == n.color))
            .collect();
        if matching.is_empty() {
            continue;
        }
        any = true;
        ui.label(
            RichText::new(&book.title)
                .font(serif_font(16.0))
                .color(pal.text),
        );
        ui.add_space(4.0);
        for item in matching {
            let (bar, bg) = note_color_visuals(item.color, pal.dark_mode);
            let margin = egui::Margin {
                left: 14,
                right: 12,
                top: 8,
                bottom: 8,
            };
            let resp = egui::Frame::new()
                .fill(bg)
                .stroke(Stroke::new(0.8_f32, pal.border))
                .corner_radius(6.0)
                .inner_margin(margin)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let loc = format!(
                        "{} · Pág. {}, Cap. {}",
                        item.color.label(),
                        item.page_index + 1,
                        item.chapter_index + 1
                    );
                    let loc_btn =
                        egui::Button::new(RichText::new(loc).strong().size(11.5).color(bar))
                            .frame(false);
                    if ui.add(loc_btn).clicked() {
                        *action = Some(ShelfAction::OpenBookAt {
                            path: PathBuf::from(&book.path),
                            chapter_index: item.chapter_index,
                            page_index: item.page_index,
                        });
                    }
                    if !item.quote.trim().is_empty() {
                        let q = format!("“{}”", truncate_chars(&item.quote, 150));
                        ui.label(RichText::new(q).italics().size(12.0).color(pal.muted));
                    }
                    if !item.note.trim().is_empty() {
                        ui.label(RichText::new(&item.note).size(13.0).color(pal.text));
                    }
                })
                .response;
            let stripe = Rect::from_min_max(
                resp.rect.left_top(),
                Pos2::new(resp.rect.left() + 4.0, resp.rect.bottom()),
            );
            ui.painter().rect_filled(stripe, 2.0, bar);
            ui.add_space(6.0);
        }
        ui.add_space(6.0);
    }
    if !any {
        ui.label(
            RichText::new("Sin notas para este filtro. Pulsa Ctrl+N mientras lees para crear una.")
                .color(pal.muted),
        );
    }
}

fn render_collection_card(
    ui: &mut Ui,
    pal: ThemePalette,
    name: &str,
    count: usize,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    let style = book_binding_style(name);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(225.0, 82.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let fill = if resp.hovered() {
        pal.accent_soft
    } else {
        pal.surface
    };
    let stroke = if resp.hovered() {
        pal.accent
    } else {
        pal.border
    };
    p.rect_filled(rect, 9.0, fill);
    p.rect_stroke(
        rect,
        9.0,
        Stroke::new(1.0_f32, stroke),
        egui::StrokeKind::Inside,
    );

    let swatch = Rect::from_min_max(
        rect.left_top() + Vec2::new(4.0, 4.0),
        Pos2::new(rect.left() + 64.0, rect.bottom() - 4.0),
    );
    p.rect_filled(swatch, 6.0, shade_color(style.cover_bg, 0.9));
    p.circle_stroke(
        swatch.center(),
        17.0,
        Stroke::new(1.6_f32, style.motif_color),
    );
    p.circle_stroke(
        swatch.center(),
        10.0,
        Stroke::new(1.2_f32, style.motif_color),
    );

    let tx = swatch.right() + 14.0;
    p.text(
        Pos2::new(tx, rect.center().y - 10.0),
        Align2::LEFT_CENTER,
        truncate_chars(name, 18),
        serif_font(15.0),
        pal.text,
    );
    let sub = if count == 1 {
        "1 libro".to_owned()
    } else {
        format!("{count} libros")
    };
    p.text(
        Pos2::new(tx, rect.center().y + 11.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(11.5),
        pal.muted,
    );

    if resp.clicked() {
        *active_collection = Some(name.to_owned());
        *section = HomeSection::Library;
    }
}

pub(crate) fn render_heading(ui: &mut Ui, pal: ThemePalette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).font(serif_font(26.0)).color(pal.text));
    ui.label(RichText::new(subtitle).size(13.0).color(pal.muted));
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(12.0);
}
