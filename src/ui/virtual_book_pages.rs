use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Ui, Vec2};

use crate::model::{Book, VisualPageSource};
use crate::ui::book_cover_art::{
    book_binding_style, lerp_quad, paint_geometric_cover, paint_perspective_texture,
};
use crate::ui::page_cache::{PageLoadStatus, PageTextureCache};
use crate::ui::paginator::{PageLineKind, VirtualTextPage};
pub(crate) use crate::ui::theme::{book_colors, BookColors};
use crate::ui::toolbar::SearchState;
use crate::ui::virtual_book_leaf::fit_aspect_rect;

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_static_page_face(
    ui: &mut Ui,
    cache: &mut PageTextureCache,
    bc: &BookColors,
    book: &Book,
    text_pages: &[VirtualTextPage],
    uses_visual: bool,
    page_idx: Option<usize>,
    is_left: bool,
    rect: Rect,
    font_size: f32,
    search: &SearchState,
) {
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, bc.paper);
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(0.8_f32, bc.paper_edge),
        egui::StrokeKind::Inside,
    );

    match page_idx {
        None if is_left => {}
        None => paint_colophon(&p, bc, book, rect),
        Some(idx) if uses_visual => paint_visual_page_face(&p, cache, bc, book, idx, rect),
        Some(0) => paint_reader_cover(
            &p,
            cache,
            book,
            [
                rect.left_top(),
                rect.right_top(),
                rect.right_bottom(),
                rect.left_bottom(),
            ],
            rect.size(),
        ),
        Some(idx) => {
            if let Some(page) = text_pages.get(idx) {
                paint_text_page_face(
                    &p,
                    bc,
                    book,
                    page,
                    idx,
                    text_pages.len(),
                    rect,
                    font_size,
                    search,
                );
            }
        }
    }
}

pub(crate) fn paint_reader_cover(
    p: &Painter,
    cache: &mut PageTextureCache,
    book: &Book,
    front: [Pos2; 4],
    page_size: Vec2,
) {
    // The cover has no chapter or block, so it cannot alias a paragraph image.
    const COVER_KEY: (usize, usize) = (usize::MAX, 0);
    if let Some(VisualPageSource::InMemory(img)) = book.visual_pages.first().map(|v| &v.source) {
        if let Some((texture, [w, h])) = cache.get_or_load_inline(p.ctx(), COVER_KEY, img) {
            let bounds = Rect::from_min_size(Pos2::ZERO, page_size);
            let fitted = fit_aspect_rect(bounds, w, h);
            let uv = |pos: Pos2| lerp_quad(front, pos.x / page_size.x, pos.y / page_size.y);
            paint_perspective_texture(
                p,
                [
                    uv(fitted.left_top()),
                    uv(fitted.right_top()),
                    uv(fitted.right_bottom()),
                    uv(fitted.left_bottom()),
                ],
                texture.id(),
            );
            return;
        }
    }
    paint_geometric_cover(
        p,
        front,
        book.display_title(),
        book.metadata.author.as_deref(),
        book_binding_style(&book.source_path.to_string_lossy()),
    );
}

fn paint_colophon(p: &Painter, bc: &BookColors, book: &Book, rect: Rect) {
    let inner = rect.shrink(20.0);
    p.rect_stroke(
        inner,
        2.0,
        Stroke::new(1.0_f32, bc.paper_edge),
        egui::StrokeKind::Inside,
    );
    p.text(
        Pos2::new(inner.center().x, inner.center().y - 24.0),
        Align2::CENTER_CENTER,
        "Fin del libro",
        FontId::proportional(18.0),
        bc.ink,
    );
    p.text(
        Pos2::new(inner.center().x, inner.center().y + 4.0),
        Align2::CENTER_CENTER,
        book.display_title(),
        FontId::proportional(12.5),
        bc.muted,
    );
    p.text(
        Pos2::new(inner.center().x, inner.bottom() - 18.0),
        Align2::CENTER_BOTTOM,
        "OmniBook · Edición virtual",
        FontId::proportional(10.5),
        bc.muted,
    );
}

fn paint_visual_page_face(
    p: &Painter,
    cache: &mut PageTextureCache,
    bc: &BookColors,
    book: &Book,
    page_idx: usize,
    rect: Rect,
) {
    let Some(vpage) = book.visual_pages.get(page_idx) else {
        return;
    };
    let content_rect = Rect::from_min_max(
        rect.left_top() + Vec2::new(12.0, 12.0),
        rect.right_bottom() - Vec2::new(12.0, 26.0),
    );
    match cache.request_spread_page(page_idx, &vpage.source, 115) {
        PageLoadStatus::Ready(tex_id, [w, h]) => {
            let fitted = fit_aspect_rect(content_rect, w, h);
            p.image(
                tex_id,
                fitted,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        PageLoadStatus::Loading => {
            p.text(
                content_rect.center(),
                Align2::CENTER_CENTER,
                format!("Renderizando página {}...", page_idx + 1),
                FontId::proportional(12.5),
                bc.muted,
            );
        }
        PageLoadStatus::Error(err) => {
            let g = p.layout(
                format!("No se pudo cargar la página {}: {err}", page_idx + 1),
                FontId::proportional(12.0),
                bc.muted,
                content_rect.width(),
            );
            p.galley(content_rect.left_top(), g, bc.muted);
        }
    }
    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 10.0),
        Align2::CENTER_BOTTOM,
        format!("{} / {}", page_idx + 1, book.visual_pages.len()),
        FontId::proportional(10.5),
        bc.muted,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_text_page_face(
    p: &Painter,
    bc: &BookColors,
    book: &Book,
    page: &VirtualTextPage,
    page_idx: usize,
    total_pages: usize,
    rect: Rect,
    font_size: f32,
    search: &SearchState,
) {
    let header_text = if page.chapter_title.trim().is_empty() {
        book.display_title()
    } else {
        page.chapter_title.trim()
    };
    p.text(
        Pos2::new(rect.center().x, rect.top() + 12.0),
        Align2::CENTER_TOP,
        header_text,
        FontId::proportional(10.5),
        bc.muted,
    );
    p.line_segment(
        [
            Pos2::new(rect.left() + 24.0, rect.top() + 27.0),
            Pos2::new(rect.right() - 24.0, rect.top() + 27.0),
        ],
        Stroke::new(0.6_f32, bc.paper_edge),
    );

    let line_h = (font_size * 1.38).max(15.0);
    let left_x = rect.left() + 24.0;
    let right_x = rect.right() - 24.0;
    let mut y = rect.top() + 34.0;
    for line in &page.lines {
        if y + line_h > rect.bottom() - 22.0 {
            break;
        }
        if let Some(blk_idx) = line.block_index {
            if search.is_match(page.chapter_index, blk_idx) {
                let is_active = search.active_hit().is_some_and(|h| {
                    h.chapter_index == page.chapter_index && h.block_index == blk_idx
                });
                let fill = if is_active {
                    bc.highlight_bg
                } else {
                    Color32::from_rgba_unmultiplied(
                        bc.highlight_bg.r(),
                        bc.highlight_bg.g(),
                        bc.highlight_bg.b(),
                        110,
                    )
                };
                p.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(left_x - 3.0, y),
                        Pos2::new(right_x + 3.0, y + line_h - 1.0),
                    ),
                    2.0,
                    fill,
                );
            }
        }
        match line.kind {
            PageLineKind::ChapterTitle => {
                p.text(
                    Pos2::new(left_x, y),
                    Align2::LEFT_TOP,
                    &line.text,
                    FontId::proportional(font_size * 1.15),
                    bc.accent,
                );
            }
            PageLineKind::Heading(lvl) => {
                let sz = if lvl <= 1 {
                    font_size * 1.12
                } else {
                    font_size * 1.05
                };
                p.text(
                    Pos2::new(left_x, y),
                    Align2::LEFT_TOP,
                    &line.text,
                    FontId::proportional(sz),
                    bc.ink,
                );
            }
            PageLineKind::Body => {
                p.text(
                    Pos2::new(left_x, y),
                    Align2::LEFT_TOP,
                    &line.text,
                    FontId::proportional(font_size),
                    bc.ink,
                );
            }
            PageLineKind::Quote => {
                p.line_segment(
                    [
                        Pos2::new(left_x + 2.0, y + 2.0),
                        Pos2::new(left_x + 2.0, y + line_h - 3.0),
                    ],
                    Stroke::new(2.0_f32, bc.quote_bar),
                );
                p.text(
                    Pos2::new(left_x + 10.0, y),
                    Align2::LEFT_TOP,
                    &line.text,
                    FontId::proportional(font_size * 0.96),
                    bc.muted,
                );
            }
            PageLineKind::Code => {
                p.rect_filled(
                    Rect::from_min_max(Pos2::new(left_x, y), Pos2::new(right_x, y + line_h - 1.0)),
                    2.0,
                    bc.code_bg,
                );
                p.text(
                    Pos2::new(left_x + 4.0, y + 1.0),
                    Align2::LEFT_TOP,
                    &line.text,
                    FontId::monospace((font_size * 0.85).max(10.0)),
                    bc.ink,
                );
            }
            PageLineKind::ListItem => {
                p.text(
                    Pos2::new(left_x + 4.0, y),
                    Align2::LEFT_TOP,
                    format!("• {}", line.text),
                    FontId::proportional(font_size),
                    bc.ink,
                );
            }
            PageLineKind::Separator => {
                p.line_segment(
                    [
                        Pos2::new(left_x + 18.0, y + line_h * 0.5),
                        Pos2::new(right_x - 18.0, y + line_h * 0.5),
                    ],
                    Stroke::new(0.8_f32, bc.paper_edge),
                );
            }
        }
        y += line_h;
    }

    p.text(
        Pos2::new(rect.center().x, rect.bottom() - 10.0),
        Align2::CENTER_BOTTOM,
        format!("{} / {}", page_idx + 1, total_pages),
        FontId::proportional(10.5),
        bc.muted,
    );
}
