use std::path::PathBuf;

use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};

use crate::library::{cover_cache_dir, ReaderTheme, RecentBook};
use crate::ui::book_cover_art::{
    book_binding_style, compute_book_3d_geometry, hover_sheen_alpha, lerp_pos, paint_binding,
    paint_perspective_texture, paint_progress_ribbon, shade_color, truncate_chars,
};
use crate::ui::bookshelf_3d::ShelfAction;
use crate::ui::page_cache::PageTextureCache;
use crate::ui::theme::{serif_font, ThemePalette};

pub(crate) struct ShelfColors {
    pub top: Color32,
    pub ledge: Color32,
    pub bevel: Color32,
    pub shadow: Color32,
    pub paper_edge: Color32,
    pub paper_line: Color32,
}

pub(crate) fn shelf_colors(theme: ReaderTheme) -> ShelfColors {
    match theme {
        ReaderTheme::Paper => ShelfColors {
            top: Color32::from_rgb(0xC9, 0x9E, 0x6F),
            ledge: Color32::from_rgb(0x98, 0x6C, 0x42),
            bevel: Color32::from_rgb(0xE0, 0xBC, 0x90),
            shadow: Color32::from_rgba_unmultiplied(0x28, 0x1B, 0x0E, 52),
            paper_edge: Color32::from_rgb(0xF6, 0xF0, 0xE2),
            paper_line: Color32::from_rgb(0xD8, 0xCE, 0xBA),
        },
        ReaderTheme::Sepia => ShelfColors {
            top: Color32::from_rgb(0xB4, 0x80, 0x4D),
            ledge: Color32::from_rgb(0x7D, 0x52, 0x2E),
            bevel: Color32::from_rgb(0xCF, 0x9F, 0x6B),
            shadow: Color32::from_rgba_unmultiplied(0x22, 0x13, 0x07, 72),
            paper_edge: Color32::from_rgb(0xF2, 0xE7, 0xCE),
            paper_line: Color32::from_rgb(0xCF, 0xBE, 0x9E),
        },
        ReaderTheme::Obsidian => ShelfColors {
            top: Color32::from_rgb(0x7D, 0x50, 0x2B),
            ledge: Color32::from_rgb(0x4E, 0x30, 0x19),
            bevel: Color32::from_rgb(0xA6, 0x72, 0x45),
            shadow: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 145),
            paper_edge: Color32::from_rgb(0xDF, 0xD7, 0xC6),
            paper_line: Color32::from_rgb(0xB5, 0xAA, 0x96),
        },
        ReaderTheme::Botanical => ShelfColors {
            top: Color32::from_rgb(0xB0, 0x7A, 0x45),
            ledge: Color32::from_rgb(0x7A, 0x50, 0x30),
            bevel: Color32::from_rgb(0xCC, 0x97, 0x5E),
            shadow: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 128),
            paper_edge: Color32::from_rgb(0xEB, 0xE4, 0xD4),
            paper_line: Color32::from_rgb(0xC2, 0xB8, 0xA4),
        },
    }
}

pub(crate) fn paint_shelf_plank(p: &Painter, left: f32, right: f32, top_y: f32, sc: &ShelfColors) {
    let depth = 22.0;
    let ledge_h = 12.0;
    let inset = 16.0;
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(left + inset, top_y),
            Pos2::new(right - inset, top_y),
            Pos2::new(right, top_y + depth),
            Pos2::new(left, top_y + depth),
        ],
        sc.top,
        Stroke::NONE,
    ));
    let ledge_rect = Rect::from_min_max(
        Pos2::new(left, top_y + depth),
        Pos2::new(right, top_y + depth + ledge_h),
    );
    p.rect_filled(ledge_rect, 2.0, sc.ledge);
    p.line_segment(
        [
            Pos2::new(left + 1.0, top_y + depth),
            Pos2::new(right - 1.0, top_y + depth),
        ],
        Stroke::new(1.5_f32, sc.bevel),
    );
    let shadow_rect = Rect::from_min_max(
        Pos2::new(left + 6.0, top_y + depth + ledge_h),
        Pos2::new(right - 6.0, top_y + depth + ledge_h + 14.0),
    );
    p.rect_filled(shadow_rect, 5.0, sc.shadow);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_3d_book_card(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    sc: &ShelfColors,
    book: &RecentBook,
    cell: Rect,
    base_bottom_y: f32,
    is_pending: bool,
    action: &mut Option<ShelfAction>,
) {
    let thickness = (22.0 + (book.total_pages.min(500) as f32 / 500.0) * 12.0).clamp(22.0, 34.0);
    let id = ui.make_persistent_id(("shelf_book", &book.path));
    let base_geom = compute_book_3d_geometry(cell, base_bottom_y, 0.0, thickness);
    let card_resp = ui.interact(base_geom.hit_rect, id, Sense::click());

    let rm_rect = Rect::from_min_size(
        Pos2::new(base_geom.front[1].x - 10.0, base_geom.front[0].y - 14.0),
        Vec2::new(20.0, 20.0),
    );
    let rm_resp = ui.interact(
        rm_rect,
        ui.make_persistent_id(("rm_book", &book.path)),
        Sense::click(),
    );
    let hovered = card_resp.hovered() || rm_resp.hovered();
    let hover_t = ctx.animate_value_with_time(id, if hovered { 1.0 } else { 0.0 }, 0.28);
    if hovered {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let geom = compute_book_3d_geometry(cell, base_bottom_y, hover_t, thickness);
    let style = book_binding_style(&book.path);
    let p = ui.painter();

    p.rect_filled(
        geom.shadow_rect,
        7.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, (48.0 + 44.0 * geom.eased_hover) as u8),
    );

    p.add(Shape::convex_polygon(
        geom.right_pages.to_vec(),
        sc.paper_edge,
        Stroke::new(0.6_f32, sc.paper_line),
    ));
    for f in [0.35, 0.70] {
        p.line_segment(
            [
                lerp_pos(geom.right_pages[0], geom.right_pages[1], f),
                lerp_pos(geom.right_pages[3], geom.right_pages[2], f),
            ],
            Stroke::new(0.6_f32, sc.paper_line),
        );
    }

    let spine_w = geom.front[0].x - geom.spine[0].x;
    if spine_w > 1.0 {
        p.add(Shape::convex_polygon(
            geom.spine.to_vec(),
            shade_color(style.cover_bg, 0.72),
            Stroke::new(0.8_f32, shade_color(style.cover_bg, 0.48)),
        ));
        if spine_w > 2.5 {
            p.line_segment(
                [
                    geom.front[0] + Vec2::new(-1.5, 4.0),
                    geom.front[3] + Vec2::new(-1.5, -4.0),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 72)),
            );
        }
    }

    let progress = book.progress_percent().filter(|pct| *pct < 100);
    let cover_tex = if ui.is_rect_visible(cell) {
        cache.get_or_reload_cover(ctx, &cover_cache_dir(), &book.path)
    } else {
        cache.get_cover(&book.path)
    };
    if let Some((tex_id, _)) = cover_tex {
        paint_perspective_texture(p, geom.front, tex_id);
    } else {
        let author = book
            .author
            .as_deref()
            .or(is_pending.then_some("Cargando..."));
        paint_binding(
            p,
            geom.front,
            &book.title,
            author,
            style,
            progress.is_some(),
        );
    }

    paint_spine_crease_and_sheen(p, geom.front, geom.eased_hover);
    p.add(Shape::closed_line(
        geom.front.to_vec(),
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(0, 0, 0, if pal.dark_mode { 64 } else { 34 }),
        ),
    ));

    if let Some(pct) = progress {
        paint_progress_ribbon(p, geom.front, pct);
    }

    if hovered {
        let rm_center = rm_rect.center();
        let rm_bg = if rm_resp.hovered() {
            pal.error_bg
        } else {
            Color32::from_rgba_unmultiplied(18, 16, 14, 195)
        };
        let rm_fg = if rm_resp.hovered() {
            pal.error_fg
        } else {
            Color32::WHITE
        };
        p.circle_filled(rm_center, 9.0, rm_bg);
        p.text(
            rm_center,
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(13.0),
            rm_fg,
        );
    }

    let label_y = base_bottom_y + 42.0;
    p.text(
        Pos2::new(cell.center().x, label_y),
        Align2::CENTER_TOP,
        truncate_chars(&book.title, 22),
        serif_font(13.0),
        pal.text,
    );
    let meta = match (
        book.author.as_deref().filter(|a| !a.trim().is_empty()),
        book.total_pages,
    ) {
        (Some(author), _) => truncate_chars(author, 22),
        (None, pages) if pages > 0 => {
            format!("{} · {} pág.", book.format_ext.to_uppercase(), pages)
        }
        (None, _) => format!(".{}", book.format_ext.to_uppercase()),
    };
    p.text(
        Pos2::new(cell.center().x, label_y + 18.0),
        Align2::CENTER_TOP,
        meta,
        FontId::proportional(11.0),
        pal.muted,
    );

    if rm_resp.clicked() {
        *action = Some(ShelfAction::RemoveBook(PathBuf::from(&book.path)));
    } else if card_resp.clicked() {
        *action = Some(ShelfAction::OpenBook(PathBuf::from(&book.path)));
    }
}

fn paint_spine_crease_and_sheen(p: &Painter, c: [Pos2; 4], eased_hover: f32) {
    let crease_top = lerp_pos(c[0], c[1], 0.08);
    let crease_bot = lerp_pos(c[3], c[2], 0.08);
    let mut mesh = Mesh::default();
    let dark = Color32::from_rgba_unmultiplied(0, 0, 0, 76);
    for pos in [c[0], crease_top, crease_bot, c[3]] {
        let col = if pos == c[0] || pos == c[3] {
            dark
        } else {
            Color32::TRANSPARENT
        };
        mesh.colored_vertex(pos, col);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));

    let alpha = hover_sheen_alpha(eased_hover);
    if alpha > 0 {
        let shift = 0.14 * eased_hover;
        let peak = Color32::from_rgba_unmultiplied(255, 250, 240, alpha);
        let clear = Color32::TRANSPARENT;
        let mut sheen = Mesh::default();
        let top_l = lerp_pos(c[0], c[1], 0.14 + shift);
        let top_m = lerp_pos(c[0], c[1], 0.27 + shift);
        let top_r = lerp_pos(c[0], c[1], 0.40 + shift);
        let bot_l = lerp_pos(c[3], c[2], 0.02 + shift);
        let bot_m = lerp_pos(c[3], c[2], 0.13 + shift);
        let bot_r = lerp_pos(c[3], c[2], 0.24 + shift);
        sheen.colored_vertex(top_l, clear);
        sheen.colored_vertex(top_m, peak);
        sheen.colored_vertex(top_r, clear);
        sheen.colored_vertex(bot_l, clear);
        sheen.colored_vertex(bot_m, peak);
        sheen.colored_vertex(bot_r, clear);
        sheen.add_triangle(0, 1, 4);
        sheen.add_triangle(0, 4, 3);
        sheen.add_triangle(1, 2, 5);
        sheen.add_triangle(1, 5, 4);
        p.add(Shape::mesh(sheen));
    }
}
