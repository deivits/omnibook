use std::f32::consts::PI;

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::model::Book;
use crate::ui::book_cover_art::shade_color;
use crate::ui::page_cache::{PageLoadStatus, PageTextureCache};
use crate::ui::page_flip::{compute_leaf_columns, FlipDirection, LeafColumn};
use crate::ui::paginator::VirtualTextPage;
use crate::ui::virtual_book::VirtualBookState;
use crate::ui::virtual_book_pages::{paint_reader_cover, BookColors};

pub(crate) fn paint_book_boards_and_edges(
    p: &Painter,
    book_rect: Rect,
    bc: &BookColors,
    spread_idx: usize,
    total_spreads: usize,
    show_left_stack: bool,
) {
    let shadow_rect = book_rect
        .expand2(Vec2::new(16.0, 14.0))
        .translate(Vec2::new(0.0, 6.0));
    p.rect_filled(
        shadow_rect,
        10.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 72),
    );
    let board_rect = book_rect.expand2(Vec2::new(10.0, 8.0));
    p.rect_filled(board_rect, 5.0, bc.board);
    p.rect_stroke(
        board_rect,
        5.0,
        Stroke::new(1.5_f32, bc.board_edge),
        egui::StrokeKind::Inside,
    );

    let max_s = total_spreads.saturating_sub(1).max(1) as f32;
    let frac = (spread_idx as f32 / max_s).clamp(0.0, 1.0);
    let left_thick = 3.0 + 10.0 * frac;
    let right_thick = 3.0 + 10.0 * (1.0 - frac);

    if show_left_stack {
        let left_stack = Rect::from_min_max(
            Pos2::new(book_rect.left() - left_thick, book_rect.top() + 2.0),
            Pos2::new(book_rect.left(), book_rect.bottom() - 2.0),
        );
        p.rect_filled(left_stack, 1.0, bc.paper_edge);
        for i in 1..=((left_thick / 2.6) as i32) {
            let x = book_rect.left() - i as f32 * 2.5;
            p.line_segment(
                [
                    Pos2::new(x, left_stack.top()),
                    Pos2::new(x, left_stack.bottom()),
                ],
                Stroke::new(0.6_f32, bc.board_edge),
            );
        }
    } else {
        let spine_bar = Rect::from_min_max(
            Pos2::new(board_rect.left(), board_rect.top()),
            Pos2::new(book_rect.left(), board_rect.bottom()),
        );
        p.rect_filled(spine_bar, 4.0, bc.board_edge);
    }

    let right_stack = Rect::from_min_max(
        Pos2::new(book_rect.right(), book_rect.top() + 2.0),
        Pos2::new(book_rect.right() + right_thick, book_rect.bottom() - 2.0),
    );
    p.rect_filled(right_stack, 1.0, bc.paper_edge);
    for i in 1..=((right_thick / 2.6) as i32) {
        let x = book_rect.right() + i as f32 * 2.5;
        p.line_segment(
            [
                Pos2::new(x, right_stack.top()),
                Pos2::new(x, right_stack.bottom()),
            ],
            Stroke::new(0.6_f32, bc.board_edge),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle_book_pointer(
    ui: &egui::Ui,
    ctx: &egui::Context,
    resp: &egui::Response,
    book_rect: Rect,
    desk_center_x: f32,
    spine_x: f32,
    page_w: f32,
    edge_col: Color32,
    state: &mut VirtualBookState,
    total_sp: usize,
    can_prev: bool,
    can_next: bool,
) {
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    if !state.flip.is_active() {
        if let Some(pos) = pointer.filter(|p| book_rect.contains(*p)) {
            let outer_margin = page_w * 0.18;
            if can_next && pos.x >= book_rect.right() - outer_margin {
                paint_dog_ear(ui.painter(), book_rect, false, pos.y, edge_col);
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            } else if can_prev && pos.x <= book_rect.left() + outer_margin {
                paint_dog_ear(ui.painter(), book_rect, true, pos.y, edge_col);
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
    }

    if resp.drag_started() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let rel_y = ((pos.y - book_rect.top()) / book_rect.height()).clamp(0.0, 1.0);
            if pos.x >= spine_x && can_next {
                state.flip.begin_drag(FlipDirection::Forward, rel_y);
            } else if pos.x < spine_x && can_prev {
                state.flip.begin_drag(FlipDirection::Backward, rel_y);
            }
        }
    }
    if resp.dragged() {
        if let Some((dir, _, _)) = state.flip.active_params() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let rel_y = ((pos.y - book_rect.top()) / book_rect.height()).clamp(0.0, 1.0);
                let prog = match dir {
                    FlipDirection::Forward if !can_prev || book_rect.width() <= page_w + 1. => {
                        (desk_center_x + page_w * 0.5 - pos.x) / page_w.max(1.0)
                    }
                    FlipDirection::Forward => {
                        (desk_center_x + page_w - pos.x) / (page_w * 2.0).max(1.0)
                    }
                    FlipDirection::Backward if book_rect.width() <= page_w + 1. => {
                        (pos.x - book_rect.left()) / page_w.max(1.)
                    }
                    FlipDirection::Backward => {
                        (pos.x - (desk_center_x - page_w)) / (page_w * 2.0).max(1.0)
                    }
                };
                state.flip.update_drag(prog, rel_y);
            }
        }
    }
    if resp.drag_stopped() {
        state.flip.release_drag(0.32);
    }
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            if pos.x >= spine_x && can_next {
                state.start_flip(FlipDirection::Forward, total_sp);
            } else if pos.x < spine_x && can_prev {
                state.start_flip(FlipDirection::Backward, total_sp);
            }
        }
    }
}

fn paint_dog_ear(p: &Painter, book_rect: Rect, is_left: bool, pointer_y: f32, edge_col: Color32) {
    let sz = 24.0;
    let at_top = pointer_y < book_rect.center().y;
    let corner = match (is_left, at_top) {
        (false, true) => book_rect.right_top(),
        (false, false) => book_rect.right_bottom(),
        (true, true) => book_rect.left_top(),
        (true, false) => book_rect.left_bottom(),
    };
    let dx = if is_left { sz } else { -sz };
    let dy = if at_top { sz } else { -sz };
    let pts = vec![
        corner,
        corner + Vec2::new(dx, 0.0),
        corner + Vec2::new(0.0, dy),
    ];
    p.add(Shape::convex_polygon(
        pts,
        Color32::from_rgba_unmultiplied(0, 0, 0, 32),
        Stroke::NONE,
    ));
    let fold = vec![
        corner + Vec2::new(dx, 0.0),
        corner + Vec2::new(0.0, dy),
        corner + Vec2::new(dx * 0.42, dy * 0.42),
    ];
    p.add(Shape::convex_polygon(
        fold,
        edge_col,
        Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 60)),
    ));
}

pub(crate) fn paint_gutter_shadow(p: &Painter, spine_x: f32, top: f32, height: f32) {
    for (w, a) in [(22.0, 14), (12.0, 26), (5.0, 44)] {
        let col = Color32::from_rgba_unmultiplied(0, 0, 0, a);
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(spine_x - w, top),
                Pos2::new(spine_x + w, top + height),
            ),
            0.0,
            col,
        );
    }
    p.line_segment(
        [Pos2::new(spine_x, top), Pos2::new(spine_x, top + height)],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 85)),
    );
}

pub(crate) fn paint_cover_hinge_shadow(p: &Painter, spine_x: f32, top: f32, height: f32) {
    for (w, a) in [(14.0, 16), (7.0, 28), (3.0, 48)] {
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(spine_x, top),
                Pos2::new(spine_x + w, top + height),
            ),
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, a),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_turning_leaf(
    p: &Painter,
    cache: &mut PageTextureCache,
    bc: &BookColors,
    book: &Book,
    text_pages: &[VirtualTextPage],
    uses_visual: bool,
    spine_x: f32,
    book_top: f32,
    page_w: f32,
    page_h: f32,
    dir: FlipDirection,
    progress: f32,
    pointer_y: f32,
    front_page: Option<usize>,
    back_page: Option<usize>,
) {
    let (cols, showing_back) = compute_leaf_columns(
        spine_x, book_top, page_w, page_h, dir, progress, pointer_y, 14,
    );
    let leaf_page = if showing_back { back_page } else { front_page };

    if let Some(outer) = cols.last() {
        let shadow_alpha = (68.0 * (progress * PI).sin()) as u8;
        let dir_sign = if outer.x1 >= spine_x { 1.0 } else { -1.0 };
        let sx0 = outer.x1;
        let sx1 = (outer.x1 + dir_sign * 22.0).clamp(spine_x - page_w, spine_x + page_w);
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(sx0.min(sx1), book_top),
                Pos2::new(sx0.max(sx1), book_top + page_h),
            ),
            0.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
        );
    }

    if !uses_visual && leaf_page == Some(0) {
        let Some(edge) = cols.last() else { return };
        let front = [
            Pos2::new(spine_x, book_top),
            Pos2::new(edge.x1, edge.top_y1),
            Pos2::new(edge.x1, edge.bottom_y1),
            Pos2::new(spine_x, book_top + page_h),
        ];
        paint_reader_cover(p, cache, book, front, Vec2::new(page_w, page_h));
        return;
    }

    let mut base_mesh = Mesh::default();
    let mut border_top = Vec::with_capacity(cols.len() + 1);
    let mut border_bot = Vec::with_capacity(cols.len() + 1);
    let crest = (progress * PI).sin();
    for (idx, col) in cols.iter().enumerate() {
        let t_mid = (idx as f32 + 0.5) / cols.len() as f32;
        let highlight = 0.04 * crest * (1.0 - (t_mid - 0.5).abs() * 2.0).max(0.0);
        let c0 = shade_color(bc.paper, (col.shade + highlight).min(1.0));
        let c1 = shade_color(bc.paper, (col.shade + highlight + 0.03).min(1.0));
        let base_v = base_mesh.vertices.len() as u32;
        base_mesh.colored_vertex(Pos2::new(col.x0, col.top_y0), c0);
        base_mesh.colored_vertex(Pos2::new(col.x1, col.top_y1), c1);
        base_mesh.colored_vertex(Pos2::new(col.x1, col.bottom_y1), c1);
        base_mesh.colored_vertex(Pos2::new(col.x0, col.bottom_y0), c0);
        base_mesh.add_triangle(base_v, base_v + 1, base_v + 2);
        base_mesh.add_triangle(base_v, base_v + 2, base_v + 3);
        if idx == 0 {
            border_top.push(Pos2::new(col.x0, col.top_y0));
            border_bot.push(Pos2::new(col.x0, col.bottom_y0));
        }
        border_top.push(Pos2::new(col.x1, col.top_y1));
        border_bot.push(Pos2::new(col.x1, col.bottom_y1));
    }
    p.add(Shape::mesh(base_mesh));

    if uses_visual {
        if let Some(pg_idx) = leaf_page {
            if let Some(vpage) = book.visual_pages.get(pg_idx) {
                if let PageLoadStatus::Ready(tex_id, [w, h]) =
                    cache.request_spread_page(pg_idx, &vpage.source, 115)
                {
                    paint_leaf_texture(p, &cols, page_w, page_h, tex_id, w, h);
                }
            }
        }
    } else if let Some(pg_idx) = leaf_page {
        if let Some(page) = text_pages.get(pg_idx) {
            paint_leaf_text_preview(p, bc, &cols, page, progress);
        }
    }

    let edge_stroke = Stroke::new(1.0_f32, bc.paper_edge);
    p.add(Shape::line(border_top, edge_stroke));
    p.add(Shape::line(border_bot, edge_stroke));
    if let Some(outer) = cols.last() {
        p.line_segment(
            [
                Pos2::new(outer.x1, outer.top_y1),
                Pos2::new(outer.x1, outer.bottom_y1),
            ],
            edge_stroke,
        );
    }
}

fn paint_leaf_texture(
    p: &Painter,
    cols: &[LeafColumn],
    page_w: f32,
    page_h: f32,
    tex_id: egui::TextureId,
    img_w: u32,
    img_h: u32,
) {
    let content = Rect::from_min_max(
        Pos2::new(12.0, 12.0),
        Pos2::new(page_w - 12.0, page_h - 26.0),
    );
    let fitted = fit_aspect_rect(content, img_w, img_h);
    let mx0 = (fitted.left() / page_w).clamp(0.0, 1.0);
    let mx1 = (fitted.right() / page_w).clamp(0.0, 1.0);
    let my0 = (fitted.top() / page_h).clamp(0.0, 1.0);
    let my1 = (fitted.bottom() / page_h).clamp(0.0, 1.0);
    if mx1 <= mx0 || my1 <= my0 {
        return;
    }

    let mut mesh = Mesh::with_texture(tex_id);
    for col in cols {
        let u_min = col.u0.min(col.u1);
        let u_max = col.u0.max(col.u1);
        let ia = u_min.max(mx0);
        let ib = u_max.min(mx1);
        if ib <= ia + 1e-4 || (col.u1 - col.u0).abs() <= 1e-5 {
            continue;
        }
        let fa = ((ia - col.u0) / (col.u1 - col.u0)).clamp(0.0, 1.0);
        let fb = ((ib - col.u0) / (col.u1 - col.u0)).clamp(0.0, 1.0);
        let (f0, f1, u_a, u_b) = if col.u1 >= col.u0 {
            (fa, fb, (ia - mx0) / (mx1 - mx0), (ib - mx0) / (mx1 - mx0))
        } else {
            (fb, fa, (ib - mx0) / (mx1 - mx0), (ia - mx0) / (mx1 - mx0))
        };
        let x_a = col.x0 + (col.x1 - col.x0) * f0;
        let x_b = col.x0 + (col.x1 - col.x0) * f1;
        let top_a = col.top_y0 + (col.top_y1 - col.top_y0) * f0;
        let top_b = col.top_y0 + (col.top_y1 - col.top_y0) * f1;
        let bot_a = col.bottom_y0 + (col.bottom_y1 - col.bottom_y0) * f0;
        let bot_b = col.bottom_y0 + (col.bottom_y1 - col.bottom_y0) * f1;

        let tint = shade_color(Color32::WHITE, col.shade);
        let v = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: Pos2::new(x_a, top_a + (bot_a - top_a) * my0),
            uv: Pos2::new(u_a, 0.0),
            color: tint,
        });
        mesh.vertices.push(Vertex {
            pos: Pos2::new(x_b, top_b + (bot_b - top_b) * my0),
            uv: Pos2::new(u_b, 0.0),
            color: tint,
        });
        mesh.vertices.push(Vertex {
            pos: Pos2::new(x_b, top_b + (bot_b - top_b) * my1),
            uv: Pos2::new(u_b, 1.0),
            color: tint,
        });
        mesh.vertices.push(Vertex {
            pos: Pos2::new(x_a, top_a + (bot_a - top_a) * my1),
            uv: Pos2::new(u_a, 1.0),
            color: tint,
        });
        mesh.add_triangle(v, v + 1, v + 2);
        mesh.add_triangle(v, v + 2, v + 3);
    }
    if !mesh.vertices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
}

fn paint_leaf_text_preview(
    p: &Painter,
    bc: &BookColors,
    cols: &[LeafColumn],
    page: &VirtualTextPage,
    progress: f32,
) {
    let foreshorten = (progress * PI).cos().abs();
    if foreshorten < 0.08 || cols.is_empty() {
        return;
    }
    let outer_x = cols[cols.len() - 1].x1;
    let min_x = cols[0].x0.min(outer_x);
    let max_x = cols[0].x0.max(outer_x);
    let span_w = (max_x - min_x).max(0.0);
    if span_w < 14.0 {
        return;
    }
    let alpha = (foreshorten * 190.0).clamp(0.0, 210.0) as u8;
    let ink = Color32::from_rgba_unmultiplied(bc.ink.r(), bc.ink.g(), bc.ink.b(), alpha);
    let top_y = cols[0]
        .top_y0
        .min(cols.last().map_or(cols[0].top_y0, |c| c.top_y1));
    let bot_y = cols[0].bottom_y0;
    let max_lines = page.lines.len().min(18);
    let usable_h = (bot_y - top_y - 52.0).max(40.0);
    let step_y = (usable_h / 18.0).max(10.0);
    for (idx, line) in page.lines.iter().take(max_lines).enumerate() {
        let frac = (line.text.chars().count() as f32 / 54.0).clamp(0.18, 0.86);
        let y = top_y + 32.0 + idx as f32 * step_y;
        let x0 = min_x + span_w * 0.08;
        let x1 = x0 + span_w * 0.82 * frac;
        p.line_segment(
            [Pos2::new(x0, y), Pos2::new(x1, y)],
            Stroke::new(1.5_f32, ink),
        );
    }
}

pub(crate) fn fit_aspect_rect(bounds: Rect, img_w: u32, img_h: u32) -> Rect {
    let w = img_w.max(1) as f32;
    let h = img_h.max(1) as f32;
    let scale = (bounds.width() / w).min(bounds.height() / h);
    Rect::from_center_size(bounds.center(), Vec2::new(w * scale, h * scale))
}
