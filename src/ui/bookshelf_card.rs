use std::path::PathBuf;

use egui::epaint::Vertex;
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};

use crate::library::{ReaderTheme, RecentBook};
use crate::ui::bookshelf_3d::ShelfAction;
use crate::ui::page_cache::PageTextureCache;
use crate::ui::theme::ThemePalette;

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
            top: Color32::from_rgb(0xDF, 0xCA, 0xAC),
            ledge: Color32::from_rgb(0xC2, 0x9C, 0x6E),
            bevel: Color32::from_rgb(0xEE, 0xDC, 0xC3),
            shadow: Color32::from_rgba_unmultiplied(0x28, 0x1B, 0x0E, 48),
            paper_edge: Color32::from_rgb(0xF6, 0xF0, 0xE2),
            paper_line: Color32::from_rgb(0xD8, 0xCE, 0xBA),
        },
        ReaderTheme::Sepia => ShelfColors {
            top: Color32::from_rgb(0xAE, 0x82, 0x58),
            ledge: Color32::from_rgb(0x7B, 0x50, 0x2F),
            bevel: Color32::from_rgb(0xC8, 0x9E, 0x74),
            shadow: Color32::from_rgba_unmultiplied(0x22, 0x13, 0x07, 64),
            paper_edge: Color32::from_rgb(0xF2, 0xE7, 0xCE),
            paper_line: Color32::from_rgb(0xCF, 0xBE, 0x9E),
        },
        ReaderTheme::Obsidian => ShelfColors {
            top: Color32::from_rgb(0x2B, 0x30, 0x3C),
            ledge: Color32::from_rgb(0x1E, 0x22, 0x2B),
            bevel: Color32::from_rgb(0x43, 0x4B, 0x5E),
            shadow: Color32::from_rgba_unmultiplied(0x00, 0x00, 0x00, 120),
            paper_edge: Color32::from_rgb(0xDF, 0xD8, 0xC8),
            paper_line: Color32::from_rgb(0xB8, 0xAF, 0x9E),
        },
    }
}

pub(crate) fn paint_shelf_plank(p: &Painter, left: f32, right: f32, top_y: f32, sc: &ShelfColors) {
    let depth = 22.0;
    let ledge_h = 14.0;
    let inset = 14.0;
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
        Pos2::new(right - 6.0, top_y + depth + ledge_h + 10.0),
    );
    p.rect_filled(shadow_rect, 4.0, sc.shadow);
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
    let w = 128.0_f32;
    let h = 186.0_f32;
    let spine_w = 18.0_f32;
    let paper_w = (5.0 + (book.total_pages.min(400) as f32 / 400.0) * 6.0).clamp(5.0, 11.0);
    let x0 = cell.center().x - w * 0.5 + 3.0;
    let base_y = base_bottom_y - h;

    let hit_rect = Rect::from_min_size(
        Pos2::new(x0 - spine_w, base_y - 12.0),
        Vec2::new(w + spine_w + paper_w, h + 14.0),
    );
    let id = ui.make_persistent_id(("shelf_book", &book.path));
    let card_resp = ui.interact(hit_rect, id, Sense::click());
    let rm_rect = Rect::from_min_size(
        Pos2::new(x0 + w - 24.0, base_y - 4.0),
        Vec2::new(20.0, 20.0),
    );
    let rm_resp = ui.interact(
        rm_rect,
        ui.make_persistent_id(("rm_book", &book.path)),
        Sense::click(),
    );
    let hovered = card_resp.hovered() || rm_resp.hovered();
    let hover_t = ctx.animate_value_with_time(id, if hovered { 1.0 } else { 0.0 }, 0.16);
    if hovered {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let y0 = base_y - 10.0 * hover_t;
    let foreshorten = 6.5 - 2.0 * hover_t;
    let tl = Pos2::new(x0, y0);
    let bl = Pos2::new(x0, y0 + h);
    let tr = Pos2::new(x0 + w, y0 + foreshorten);
    let br = Pos2::new(x0 + w, y0 + h - foreshorten);
    let p = ui.painter();

    let shadow_expand = 6.0 * hover_t;
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(x0 - spine_w + 4.0 - shadow_expand, base_bottom_y - 4.0),
            Pos2::new(
                x0 + w + paper_w + shadow_expand,
                base_bottom_y + 7.0 + shadow_expand * 0.5,
            ),
        ),
        6.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, (42.0 + 36.0 * hover_t) as u8),
    );

    let s_tl = Pos2::new(x0 - spine_w, y0 + 5.0);
    let s_bl = Pos2::new(x0 - spine_w, y0 + h - 4.0);
    let top_back_r = Pos2::new(tr.x + paper_w - 4.0, tr.y - 6.0);
    p.add(Shape::convex_polygon(
        vec![s_tl, tl, tr, top_back_r],
        sc.paper_edge,
        Stroke::NONE,
    ));
    p.line_segment(
        [lerp_pos(s_tl, tl, 0.45), lerp_pos(top_back_r, tr, 0.45)],
        Stroke::new(0.8_f32, sc.paper_line),
    );

    let r_tr = Pos2::new(tr.x + paper_w, tr.y - 2.0);
    let r_br = Pos2::new(br.x + paper_w, br.y - 2.0);
    p.add(Shape::convex_polygon(
        vec![tr, r_tr, r_br, br],
        sc.paper_edge,
        Stroke::new(0.6_f32, sc.paper_line),
    ));
    for f in [0.33, 0.66] {
        p.line_segment(
            [lerp_pos(tr, r_tr, f), lerp_pos(br, r_br, f)],
            Stroke::new(0.6_f32, sc.paper_line),
        );
    }

    let spine_col = binding_color(&book.path);
    p.add(Shape::convex_polygon(
        vec![s_tl, tl, bl, s_bl],
        shade_color(spine_col, 0.82),
        Stroke::new(0.8_f32, shade_color(spine_col, 0.55)),
    ));
    p.line_segment(
        [tl + Vec2::new(-2.0, 2.0), bl + Vec2::new(-2.0, -2.0)],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 60)),
    );

    if let Some((tex_id, _)) = cache.get_cover(&book.path) {
        paint_perspective_texture(p, [tl, tr, br, bl], tex_id);
    } else {
        paint_paper_cover(p, [tl, tr, br, bl], book, spine_col, is_pending);
    }
    paint_spine_crease_and_sheen(p, [tl, tr, br, bl], hover_t);
    p.add(Shape::closed_line(
        vec![tl, tr, br, bl],
        Stroke::new(1.0_f32, pal.border),
    ));

    if hovered {
        let rm_bg = if rm_resp.hovered() {
            pal.error_bg
        } else {
            Color32::from_rgba_unmultiplied(20, 20, 24, 185)
        };
        let rm_fg = if rm_resp.hovered() {
            pal.error_fg
        } else {
            Color32::WHITE
        };
        p.circle_filled(rm_rect.center(), 9.0, rm_bg);
        p.text(
            rm_rect.center(),
            Align2::CENTER_CENTER,
            "×",
            FontId::proportional(13.0),
            rm_fg,
        );
    }

    let label_y = base_bottom_y + 33.0;
    p.text(
        Pos2::new(cell.center().x, label_y),
        Align2::CENTER_TOP,
        truncate_chars(&book.title, 20),
        FontId::proportional(12.5),
        pal.text,
    );
    let meta = if book.total_pages > 0 {
        format!(
            "{} · {} pág.",
            book.format_ext.to_uppercase(),
            book.total_pages
        )
    } else {
        format!(
            "{} · Cap. {}",
            book.format_ext.to_uppercase(),
            book.chapter_index + 1
        )
    };
    p.text(
        Pos2::new(cell.center().x, label_y + 16.0),
        Align2::CENTER_TOP,
        meta,
        FontId::proportional(10.5),
        pal.muted,
    );

    if rm_resp.clicked() {
        *action = Some(ShelfAction::RemoveBook(PathBuf::from(&book.path)));
    } else if card_resp.clicked() {
        *action = Some(ShelfAction::OpenBook(PathBuf::from(&book.path)));
    }
}

fn paint_perspective_texture(p: &Painter, corners: [Pos2; 4], tex_id: egui::TextureId) {
    const N: usize = 6;
    let mut mesh = Mesh::with_texture(tex_id);
    for iy in 0..=N {
        let v = iy as f32 / N as f32;
        for ix in 0..=N {
            let u = ix as f32 / N as f32;
            let top = lerp_pos(corners[0], corners[1], u);
            let bot = lerp_pos(corners[3], corners[2], u);
            mesh.vertices.push(Vertex {
                pos: lerp_pos(top, bot, v),
                uv: Pos2::new(u, v),
                color: Color32::WHITE,
            });
        }
    }
    let stride = (N + 1) as u32;
    for iy in 0..N as u32 {
        for ix in 0..N as u32 {
            let i0 = iy * stride + ix;
            mesh.add_triangle(i0, i0 + 1, i0 + stride + 1);
            mesh.add_triangle(i0, i0 + stride + 1, i0 + stride);
        }
    }
    p.add(Shape::mesh(mesh));
}

fn paint_paper_cover(
    p: &Painter,
    corners: [Pos2; 4],
    book: &RecentBook,
    accent: Color32,
    pending: bool,
) {
    let paper = Color32::from_rgb(0xFB, 0xF7, 0xEC);
    let ink = Color32::from_rgb(0x23, 0x20, 0x1B);
    let muted = Color32::from_rgb(0x6B, 0x61, 0x55);
    p.add(Shape::convex_polygon(corners.to_vec(), paper, Stroke::NONE));

    let inner = [
        corners[0] + Vec2::new(8.0, 9.0),
        corners[1] + Vec2::new(-8.0, 7.0),
        corners[2] + Vec2::new(-8.0, -7.0),
        corners[3] + Vec2::new(8.0, -9.0),
    ];
    p.add(Shape::closed_line(
        inner.to_vec(),
        Stroke::new(0.8_f32, Color32::from_rgb(0xD8, 0xCE, 0xBA)),
    ));

    let pill = Rect::from_min_size(inner[0] + Vec2::new(5.0, 5.0), Vec2::new(42.0, 15.0));
    p.rect_filled(pill, 3.0, accent);
    p.text(
        pill.center(),
        Align2::CENTER_CENTER,
        format!(".{}", book.format_ext.to_uppercase()),
        FontId::proportional(9.5),
        Color32::WHITE,
    );

    let wrap_w = (corners[1].x - corners[0].x - 26.0).max(60.0);
    let title_g = p.layout(
        truncate_chars(&book.title, 42),
        FontId::proportional(12.5),
        ink,
        wrap_w,
    );
    let title_pos = inner[0] + Vec2::new(5.0, 26.0);
    let title_h = title_g.size().y;
    p.galley(title_pos, title_g, ink);

    let mut cur_y = title_pos.y + title_h + 3.0;
    if let Some(author) = book.author.as_deref().filter(|a| !a.trim().is_empty()) {
        p.text(
            Pos2::new(title_pos.x, cur_y),
            Align2::LEFT_TOP,
            truncate_chars(author, 22),
            FontId::proportional(10.0),
            muted,
        );
        cur_y += 14.0;
    }
    p.line_segment(
        [
            Pos2::new(title_pos.x, cur_y + 2.0),
            Pos2::new(inner[1].x - 5.0, cur_y + 2.0),
        ],
        Stroke::new(0.8_f32, accent),
    );

    let excerpt = if !book.first_page_excerpt.is_empty() {
        truncate_chars(&book.first_page_excerpt, 92)
    } else if pending {
        "Generando tapa...".to_owned()
    } else {
        "Toca para abrir libro".to_owned()
    };
    let ex_g = p.layout(excerpt, FontId::proportional(9.5), muted, wrap_w);
    p.galley(Pos2::new(title_pos.x, cur_y + 8.0), ex_g, muted);
}

fn paint_spine_crease_and_sheen(p: &Painter, c: [Pos2; 4], hover_t: f32) {
    let crease_top = lerp_pos(c[0], c[1], 0.08);
    let crease_bot = lerp_pos(c[3], c[2], 0.08);
    let mut mesh = Mesh::default();
    let dark = Color32::from_rgba_unmultiplied(0, 0, 0, 72);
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

    if hover_t > 0.01 {
        let alpha = (28.0 * hover_t) as u8;
        let band = vec![
            lerp_pos(c[0], c[1], 0.15 + 0.12 * hover_t),
            lerp_pos(c[0], c[1], 0.42 + 0.12 * hover_t),
            lerp_pos(c[3], c[2], 0.22 + 0.12 * hover_t),
            lerp_pos(c[3], c[2], 0.02 + 0.12 * hover_t),
        ];
        p.add(Shape::convex_polygon(
            band,
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            Stroke::NONE,
        ));
    }
}

fn binding_color(key: &str) -> Color32 {
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(0x1E, 0x3A, 0x5F),
        Color32::from_rgb(0x6B, 0x1D, 0x2F),
        Color32::from_rgb(0x1F, 0x4E, 0x3D),
        Color32::from_rgb(0x6E, 0x47, 0x2B),
        Color32::from_rgb(0x3B, 0x45, 0x59),
        Color32::from_rgb(0x4E, 0x2A, 0x5A),
    ];
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.as_bytes() {
        hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    PALETTE[(hash as usize) % PALETTE.len()]
}

fn shade_color(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * factor).clamp(0.0, 255.0) as u8,
        (c.g() as f32 * factor).clamp(0.0, 255.0) as u8,
        (c.b() as f32 * factor).clamp(0.0, 255.0) as u8,
    )
}

fn lerp_pos(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    Pos2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.trim().chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}
