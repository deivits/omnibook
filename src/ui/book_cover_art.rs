use std::f32::consts::PI;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

use crate::ui::theme::serif_font;
use egui::epaint::{Mesh, Vertex};

pub const SHELF_BOOK_W: f32 = 148.0;
pub const SHELF_BOOK_H: f32 = 216.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GeometricMotif {
    DotGrid,
    HorizontalBars,
    DoubleRings,
    DiagonalHatch,
    Triangle,
}

#[derive(Debug, Clone, Copy)]
pub struct BookBindingStyle {
    pub cover_bg: Color32,
    pub ink: Color32,
    pub muted_ink: Color32,
    pub motif_color: Color32,
    pub motif: GeometricMotif,
}

#[derive(Debug, Clone, Copy)]
pub struct Book3DGeometry {
    pub front: [Pos2; 4],
    pub spine: [Pos2; 4],
    pub right_pages: [Pos2; 4],
    pub shadow_rect: Rect,
    pub hit_rect: Rect,
    pub eased_hover: f32,
}

/// Projects a 3D book rotating around the Y axis from 27° (angled spine) to 0° (front-facing + lifted).
pub fn compute_book_3d_geometry(
    cell: Rect,
    base_bottom_y: f32,
    hover_t: f32,
    thickness_px: f32,
) -> Book3DGeometry {
    let t = hover_t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    let yaw = (27.0_f32 * (1.0 - eased)).to_radians();
    let cos_y = yaw.cos();
    let sin_y = yaw.sin();

    let front_w = SHELF_BOOK_W * cos_y;
    let spine_w = (thickness_px * 1.15 * sin_y).max(2.0 * (1.0 - eased));
    let right_paper_w = 4.5 + 3.5 * (1.0 - eased);
    let total_vis_w = spine_w + front_w;
    let left_x = cell.center().x - total_vis_w * 0.5 + spine_w;
    let lift_y = 14.0 * eased;
    let top_y = base_bottom_y - SHELF_BOOK_H - lift_y;
    let far_taper = 8.5 * sin_y;
    let spine_taper = 3.5 * sin_y;

    let tl = Pos2::new(left_x, top_y);
    let bl = Pos2::new(left_x, top_y + SHELF_BOOK_H);
    let tr = Pos2::new(left_x + front_w, top_y + far_taper);
    let br = Pos2::new(left_x + front_w, top_y + SHELF_BOOK_H - far_taper);

    let s_tl = Pos2::new(left_x - spine_w, top_y + spine_taper);
    let s_bl = Pos2::new(left_x - spine_w, top_y + SHELF_BOOK_H - spine_taper * 0.7);

    let r_tr = Pos2::new(tr.x + right_paper_w, tr.y + 1.5);
    let r_br = Pos2::new(br.x + right_paper_w, br.y - 1.5);

    let shadow_expand = 8.0 * eased;
    let shadow_rect = Rect::from_min_max(
        Pos2::new(left_x - spine_w + 2.0 - shadow_expand, base_bottom_y - 4.0),
        Pos2::new(
            tr.x + right_paper_w + shadow_expand,
            base_bottom_y + 8.0 + shadow_expand * 0.5,
        ),
    );

    let hit_rect = Rect::from_min_max(
        Pos2::new(
            cell.center().x - SHELF_BOOK_W * 0.5 - 18.0,
            base_bottom_y - SHELF_BOOK_H - 18.0,
        ),
        Pos2::new(
            cell.center().x + SHELF_BOOK_W * 0.5 + 14.0,
            base_bottom_y + 6.0,
        ),
    );

    Book3DGeometry {
        front: [tl, tr, br, bl],
        spine: [s_tl, tl, bl, s_bl],
        right_pages: [tr, r_tr, r_br, br],
        shadow_rect,
        hit_rect,
        eased_hover: eased,
    }
}

/// Deterministically selects one of 10 editorial bookbindings and 5 geometric motifs from `key`.
pub fn book_binding_style(key: &str) -> BookBindingStyle {
    const BINDINGS: [(Color32, bool); 10] = [
        (Color32::from_rgb(0x1F, 0x4E, 0x8C), false), // Deep Cobalt
        (Color32::from_rgb(0xA3, 0x4A, 0x1F), false), // Burnt Terracotta
        (Color32::from_rgb(0x5B, 0x31, 0x68), false), // Plum
        (Color32::from_rgb(0xE9, 0xE6, 0xDC), true),  // Warm Ivory
        (Color32::from_rgb(0x8E, 0x1F, 0x2C), false), // Crimson
        (Color32::from_rgb(0x2E, 0x6B, 0x4F), false), // Forest Emerald
        (Color32::from_rgb(0xD9, 0xA6, 0x2E), true),  // Editorial Ochre
        (Color32::from_rgb(0x3B, 0x3F, 0x46), false), // Charcoal Slate
        (Color32::from_rgb(0x1D, 0x66, 0x70), false), // Deep Teal
        (Color32::from_rgb(0x6B, 0x42, 0x26), false), // Warm Walnut
    ];
    const MOTIFS: [GeometricMotif; 5] = [
        GeometricMotif::DotGrid,
        GeometricMotif::HorizontalBars,
        GeometricMotif::DoubleRings,
        GeometricMotif::DiagonalHatch,
        GeometricMotif::Triangle,
    ];

    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.as_bytes() {
        hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    let (cover_bg, is_light) = BINDINGS[(hash as usize) % BINDINGS.len()];
    let motif = MOTIFS[((hash >> 8) as usize) % MOTIFS.len()];
    let (ink, muted_ink, motif_color) = if is_light {
        (
            Color32::from_rgb(0x1B, 0x1A, 0x18),
            Color32::from_rgb(0x4E, 0x49, 0x41),
            Color32::from_rgba_unmultiplied(0x1B, 0x1A, 0x18, 128),
        )
    } else {
        (
            Color32::from_rgb(0xF7, 0xF4, 0xEC),
            Color32::from_rgba_unmultiplied(0xF7, 0xF4, 0xEC, 196),
            Color32::from_rgba_unmultiplied(0xF7, 0xF4, 0xEC, 130),
        )
    };

    BookBindingStyle {
        cover_bg,
        ink,
        muted_ink,
        motif_color,
        motif,
    }
}

pub(crate) fn paint_perspective_texture(p: &Painter, corners: [Pos2; 4], tex_id: egui::TextureId) {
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

pub fn paint_geometric_cover(
    p: &Painter,
    front: [Pos2; 4],
    title: &str,
    author: Option<&str>,
    style: BookBindingStyle,
) {
    paint_binding(p, front, title, author, style, false);
}

pub(super) fn paint_binding(
    p: &Painter,
    front: [Pos2; 4],
    title: &str,
    author: Option<&str>,
    style: BookBindingStyle,
    ribbon: bool,
) {
    p.add(Shape::convex_polygon(
        front.to_vec(),
        style.cover_bg,
        Stroke::NONE,
    ));
    let width = front[1].x - front[0].x;
    let height = front[3].y - front[0].y;
    let scale = (width / SHELF_BOOK_W).min(height / SHELF_BOOK_H);
    if width < height * 0.16 {
        return;
    }
    let title_top = if ribbon { 0.19 } else { 0.085 };
    let title_pos = lerp_quad(front, 0.09, title_top);
    let title_height = if ribbon { 0.22 } else { 0.29 };
    let wrap = width * 0.82;
    let mut size = 18. * scale;
    let title_g = loop {
        let mut job =
            egui::text::LayoutJob::simple(title.to_owned(), serif_font(size), style.ink, wrap);
        job.wrap.max_rows = if ribbon { 3 } else { 4 };
        let g = p.layout_job(job);
        if (!g.elided && g.size().y <= height * title_height) || size <= 10. * scale {
            break g;
        }
        size *= 0.90;
    };
    let author_y = title_pos.y + title_g.size().y + 5. * scale;
    p.galley(title_pos, title_g, style.ink);
    if let Some(author) = author.filter(|a| !a.trim().is_empty()) {
        let mut job = egui::text::LayoutJob::simple(
            author.to_owned(),
            FontId::proportional(8.5 * scale),
            style.muted_ink,
            wrap,
        );
        job.wrap.max_rows = 1;
        p.galley(
            Pos2::new(title_pos.x, author_y),
            p.layout_job(job),
            style.muted_ink,
        );
    }
    paint_motif(p, front, style.motif, style.motif_color, scale);
}

fn paint_motif(p: &Painter, front: [Pos2; 4], motif: GeometricMotif, color: Color32, scale: f32) {
    let u0 = 0.22;
    let u1 = 0.78;
    let v0 = 0.50;
    let v1 = 0.86;

    match motif {
        GeometricMotif::DotGrid => {
            for iy in 0..5 {
                let v = v0 + (v1 - v0) * (iy as f32 / 4.0);
                for ix in 0..5 {
                    let u = u0 + (u1 - u0) * (ix as f32 / 4.0);
                    p.circle_filled(lerp_quad(front, u, v), 2.1 * scale, color);
                }
            }
        }
        GeometricMotif::HorizontalBars => {
            for i in 0..6 {
                let v = v0 + (v1 - v0) * (i as f32 / 5.0);
                p.line_segment(
                    [lerp_quad(front, u0, v), lerp_quad(front, u1, v)],
                    Stroke::new(2.2 * scale, color),
                );
            }
        }
        GeometricMotif::DoubleRings => {
            let cu = (u0 + u1) * 0.5;
            let cv = (v0 + v1) * 0.5;
            // A circle on the flat page narrows with the cover as it turns.
            let rv = (v1 - v0) * 0.46;
            let height = front[3].y - front[0].y;
            let width = (front[1].x - front[0].x).max(height * 0.70);
            let ru = rv * height / width;
            for (radius, width) in [(1.0_f32, 2.2_f32), (0.68_f32, 1.8_f32)] {
                let pts: Vec<Pos2> = (0..96)
                    .map(|k| {
                        let a = (k as f32 / 96.0) * 2.0 * PI;
                        lerp_quad(
                            front,
                            cu + ru * radius * a.cos(),
                            cv + rv * radius * a.sin(),
                        )
                    })
                    .collect();
                p.add(Shape::closed_line(pts, Stroke::new(width * scale, color)));
            }
        }
        GeometricMotif::DiagonalHatch => {
            for step in -3..=3 {
                let offset = step as f32 * 0.16;
                let (mut pts, samples) = (Vec::with_capacity(2), [0.0_f32, 1.0]);
                for s in samples {
                    let du = (s + offset).clamp(0.0, 1.0);
                    let dv = (1.0 - (du - offset)).clamp(0.0, 1.0);
                    pts.push(lerp_quad(front, u0 + (u1 - u0) * du, v0 + (v1 - v0) * dv));
                }
                if pts.len() == 2 && pts[0].distance(pts[1]) > 4.0 {
                    p.line_segment([pts[0], pts[1]], Stroke::new(2.6 * scale, color));
                }
            }
        }
        GeometricMotif::Triangle => {
            let apex = lerp_quad(front, (u0 + u1) * 0.5, v0 + 0.02);
            let bl = lerp_quad(front, u0 + 0.03, v1);
            let br = lerp_quad(front, u1 - 0.03, v1);
            p.add(Shape::convex_polygon(
                vec![apex, br, bl],
                color,
                Stroke::NONE,
            ));
        }
    }
}

/// Paints a golden bookmark progress ribbon hanging from the top-right corner of the book cover.
pub fn paint_progress_ribbon(p: &Painter, front: [Pos2; 4], percent: u8) {
    let ribbon_bg = Color32::from_rgb(0xF5, 0xCE, 0x4E);
    let ribbon_ink = Color32::from_rgb(0x16, 0x22, 0x1E);
    let tl = lerp_quad(front, 0.67, -0.02);
    let tr = lerp_quad(front, 0.91, -0.02);
    let br = lerp_quad(front, 0.91, 0.16);
    let notch = lerp_quad(front, 0.79, 0.125);
    let bl = lerp_quad(front, 0.67, 0.16);

    p.add(Shape::convex_polygon(
        vec![tl, tr, br, notch],
        ribbon_bg,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![tl, notch, bl],
        ribbon_bg,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![tl, tr, notch],
        ribbon_bg,
        Stroke::NONE,
    ));
    let center = lerp_quad(front, 0.79, 0.062);
    p.text(
        center,
        Align2::CENTER_CENTER,
        format!("{percent}%"),
        FontId::proportional(9.5),
        ribbon_ink,
    );
}

pub fn lerp_pos(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    Pos2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

pub fn lerp_quad(corners: [Pos2; 4], u: f32, v: f32) -> Pos2 {
    let top = lerp_pos(corners[0], corners[1], u);
    let bot = lerp_pos(corners[3], corners[2], u);
    lerp_pos(top, bot, v)
}

pub fn shade_color(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgb(
        (c.r() as f32 * factor).clamp(0.0, 255.0) as u8,
        (c.g() as f32 * factor).clamp(0.0, 255.0) as u8,
        (c.b() as f32 * factor).clamp(0.0, 255.0) as u8,
    )
}

pub fn hover_sheen_alpha(eased_hover: f32) -> u8 {
    (10.0 * eased_hover.clamp(0.0, 1.0)).round() as u8
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.trim().chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}
