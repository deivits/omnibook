use std::collections::HashSet;
use std::path::{Path, PathBuf};

use egui::{
    Align2, Color32, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, Ui, Vec2,
};

use crate::library::{LibraryState, RecentBook};
use crate::model::BookFormat;
use crate::ui::bookshelf_card::{paint_3d_book_card, paint_shelf_plank, shelf_colors, ShelfColors};
use crate::ui::page_cache::PageTextureCache;
use crate::ui::theme::ThemePalette;

#[derive(Debug, Clone)]
pub enum ShelfAction {
    LoadBooks,
    OpenBook(PathBuf),
    RemoveBook(PathBuf),
}

#[allow(clippy::too_many_arguments)]
pub fn render_bookshelf_home(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    library: &LibraryState,
    filter: &mut String,
    pending_covers: &HashSet<PathBuf>,
    show_formats: &mut bool,
) -> Option<ShelfAction> {
    let mut action = None;
    let sc = shelf_colors(library.theme);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let max_w = 1140.0_f32.min(ui.available_width() - 24.0).max(320.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(max_w);
                ui.add_space(20.0);
                render_hero_header(ui, pal, library, filter, &mut action);
                ui.add_space(18.0);

                if library.recent.is_empty() {
                    render_empty_shelf(ui, pal, &sc, &mut action);
                } else {
                    let needle = filter.trim().to_lowercase();
                    let visible: Vec<&RecentBook> = library
                        .recent
                        .iter()
                        .filter(|b| {
                            needle.is_empty()
                                || b.title.to_lowercase().contains(&needle)
                                || b.format_ext.to_lowercase().contains(&needle)
                                || b.author
                                    .as_deref()
                                    .is_some_and(|a| a.to_lowercase().contains(&needle))
                        })
                        .collect();

                    if visible.is_empty() {
                        ui.add_space(28.0);
                        ui.label(
                            RichText::new("Ningún libro coincide con el filtro.")
                                .size(15.0)
                                .color(pal.muted),
                        );
                        ui.add_space(28.0);
                    } else {
                        let cols = ((max_w - 32.0) / 192.0).floor().clamp(2.0, 5.0) as usize;
                        for row in visible.chunks(cols) {
                            render_shelf_row(
                                ui,
                                ctx,
                                cache,
                                pal,
                                &sc,
                                row,
                                cols,
                                pending_covers,
                                &mut action,
                            );
                            ui.add_space(14.0);
                        }
                    }
                }

                ui.add_space(10.0);
                render_formats_footer(ui, pal, show_formats);
                ui.add_space(24.0);
            });
        });

    action
}

fn render_hero_header(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    filter: &mut String,
    action: &mut Option<ShelfAction>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("OmniBook")
                    .size(30.0)
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new("Biblioteca virtual 3D · 20 formatos compatibles")
                    .size(13.0)
                    .color(pal.muted),
            );
        });
        ui.add_space(14.0);
        let load_btn = egui::Button::new(
            RichText::new(" + Cargar libros... ")
                .size(14.0)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(pal.accent);
        if ui.add(load_btn).clicked() {
            *action = Some(ShelfAction::LoadBooks);
        }
        ui.label(
            RichText::new("o arrastra tus archivos aquí")
                .size(12.0)
                .color(pal.muted),
        );
    });
    if !library.recent.is_empty() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(filter)
                    .desired_width(220.0)
                    .hint_text("Filtrar por título, autor o formato..."),
            );
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    library.recent.len(),
                    if library.recent.len() == 1 {
                        "libro en estantería"
                    } else {
                        "libros en estantería"
                    }
                ))
                .size(12.0)
                .color(pal.muted),
            );
        });
    }
    ui.add_space(8.0);
    ui.separator();
}

fn render_empty_shelf(
    ui: &mut Ui,
    pal: ThemePalette,
    sc: &ShelfColors,
    action: &mut Option<ShelfAction>,
) {
    let shelf_w = ui.available_width().min(680.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(shelf_w, 250.0), Sense::hover());
    paint_shelf_plank(
        ui.painter(),
        rect.left(),
        rect.right(),
        rect.top() + 196.0,
        sc,
    );

    let card_rect = Rect::from_min_size(
        Pos2::new(rect.center().x - 64.0, rect.top() + 16.0),
        Vec2::new(128.0, 184.0),
    );
    let resp = ui.allocate_rect(card_rect, Sense::click());
    let fill = if resp.hovered() {
        pal.accent_soft
    } else {
        pal.surface
    };
    let p = ui.painter();
    let tl = card_rect.left_top();
    let tr = Pos2::new(card_rect.right(), card_rect.top() + 5.0);
    let br = Pos2::new(card_rect.right(), card_rect.bottom() - 5.0);
    let bl = card_rect.left_bottom();
    let spine_tl = tl + Vec2::new(-14.0, 4.0);
    let spine_bl = bl + Vec2::new(-14.0, -3.0);
    p.add(Shape::convex_polygon(
        vec![spine_tl, tl, bl, spine_bl],
        pal.panel_bg,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![tl, tr, br, bl],
        fill,
        Stroke::NONE,
    ));
    for edge in [
        [tl, tr],
        [tr, br],
        [br, bl],
        [bl, tl],
        [spine_tl, tl],
        [spine_bl, bl],
        [spine_tl, spine_bl],
    ] {
        p.add(Shape::dashed_line(
            &edge,
            Stroke::new(1.5_f32, pal.accent),
            6.0,
            4.0,
        ));
    }
    p.text(
        card_rect.center(),
        Align2::CENTER_CENTER,
        "+ Cargar tu\nprimer libro",
        FontId::proportional(14.0),
        pal.accent,
    );
    if resp.clicked() {
        *action = Some(ShelfAction::LoadBooks);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_shelf_row(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    sc: &ShelfColors,
    row: &[&RecentBook],
    cols: usize,
    pending_covers: &HashSet<PathBuf>,
    action: &mut Option<ShelfAction>,
) {
    let avail_w = ui.available_width().max(320.0);
    let slot_w = (avail_w / cols as f32).min(220.0);
    let row_h = 276.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::hover());
    let shelf_top_y = row_rect.top() + 198.0;
    paint_shelf_plank(
        ui.painter(),
        row_rect.left(),
        row_rect.right(),
        shelf_top_y,
        sc,
    );

    let total_slots_w = slot_w * row.len() as f32;
    let start_x = row_rect.center().x - total_slots_w * 0.5;
    for (idx, book) in row.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(start_x + idx as f32 * slot_w, row_rect.top()),
            Vec2::new(slot_w, row_h),
        );
        paint_3d_book_card(
            ui,
            ctx,
            cache,
            pal,
            sc,
            book,
            cell,
            shelf_top_y + 10.0,
            pending_covers.contains(Path::new(&book.path)),
            action,
        );
    }
}

fn render_formats_footer(ui: &mut Ui, pal: ThemePalette, show_formats: &mut bool) {
    ui.separator();
    let label = if *show_formats {
        "Ocultar los 20 formatos compatibles (-)"
    } else {
        "Ver los 20 formatos compatibles (+)"
    };
    if ui
        .button(RichText::new(label).size(12.0).color(pal.muted))
        .clicked()
    {
        *show_formats = !*show_formats;
    }
    if *show_formats {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for spec in BookFormat::all() {
                egui::Frame::new()
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(7, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(".{}", spec.extension.to_uppercase()))
                                .strong()
                                .size(11.0)
                                .color(pal.accent),
                        );
                        ui.label(RichText::new(spec.label).size(11.0).color(pal.muted));
                    });
            }
        });
    }
}
