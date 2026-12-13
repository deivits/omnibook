use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Ui, Vec2};

use crate::library::ReaderTheme;
use crate::model::Book;
use crate::ui::page_cache::PageTextureCache;
use crate::ui::paginator::{PageLineKind, VirtualTextPage};
use crate::ui::theme::ThemePalette;
use crate::ui::virtual_book_leaf::fit_aspect_rect;

pub(crate) struct BookColors {
    pub board: Color32,
    pub board_edge: Color32,
    pub paper: Color32,
    pub paper_edge: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub quote_bar: Color32,
    pub code_bg: Color32,
}

pub(crate) fn book_colors(theme: ReaderTheme, pal: ThemePalette) -> BookColors {
    match theme {
        ReaderTheme::Paper => BookColors {
            board: Color32::from_rgb(0x4E, 0x38, 0x29),
            board_edge: Color32::from_rgb(0x36, 0x25, 0x1A),
            paper: Color32::from_rgb(0xFC, 0xF9, 0xF1),
            paper_edge: Color32::from_rgb(0xDE, 0xD5, 0xC3),
            ink: Color32::from_rgb(0x1E, 0x1D, 0x1B),
            muted: Color32::from_rgb(0x6B, 0x64, 0x5A),
            accent: pal.accent,
            quote_bar: pal.accent,
            code_bg: Color32::from_rgb(0xEE, 0xE9, 0xDD),
        },
        ReaderTheme::Sepia => BookColors {
            board: Color32::from_rgb(0x4A, 0x2E, 0x1D),
            board_edge: Color32::from_rgb(0x30, 0x1D, 0x11),
            paper: Color32::from_rgb(0xF8, 0xF0, 0xDC),
            paper_edge: Color32::from_rgb(0xD3, 0xC3, 0xA4),
            ink: Color32::from_rgb(0x38, 0x2B, 0x22),
            muted: Color32::from_rgb(0x73, 0x5E, 0x4E),
            accent: pal.accent,
            quote_bar: pal.accent,
            code_bg: Color32::from_rgb(0xEC, 0xE0, 0xC6),
        },
        ReaderTheme::Obsidian => BookColors {
            board: Color32::from_rgb(0x28, 0x2D, 0x39),
            board_edge: Color32::from_rgb(0x18, 0x1B, 0x23),
            paper: Color32::from_rgb(0x1C, 0x1F, 0x27),
            paper_edge: Color32::from_rgb(0x31, 0x36, 0x43),
            ink: Color32::from_rgb(0xE2, 0xE2, 0xE6),
            muted: Color32::from_rgb(0x94, 0x9C, 0xAA),
            accent: pal.accent,
            quote_bar: pal.accent,
            code_bg: Color32::from_rgb(0x25, 0x29, 0x34),
        },
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_static_page_face(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    bc: &BookColors,
    book: &Book,
    text_pages: &[VirtualTextPage],
    uses_visual: bool,
    page_idx: Option<usize>,
    is_left: bool,
    rect: Rect,
    font_size: f32,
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
        None if is_left => paint_ex_libris(&p, ctx, cache, bc, book, uses_visual, rect),
        None => paint_colophon(&p, bc, book, rect),
        Some(idx) if uses_visual => paint_visual_page_face(&p, ctx, cache, bc, book, idx, rect),
        Some(idx) => {
            if let Some(page) = text_pages.get(idx) {
                paint_text_page_face(&p, bc, book, page, idx, text_pages.len(), rect, font_size);
            }
        }
    }
}

fn paint_ex_libris(
    p: &Painter,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    bc: &BookColors,
    book: &Book,
    uses_visual: bool,
    rect: Rect,
) {
    let inner = rect.shrink(18.0);
    p.rect_stroke(
        inner,
        2.0,
        Stroke::new(1.0_f32, bc.paper_edge),
        egui::StrokeKind::Inside,
    );

    if !uses_visual {
        if let Some(cover) = book.visual_pages.first() {
            if let Ok((tex_id, [w, h])) = cache.get_or_load_spread_page(ctx, 0, &cover.source, 115)
            {
                let img_area = Rect::from_min_max(
                    inner.left_top() + Vec2::new(16.0, 14.0),
                    inner.right_bottom() - Vec2::new(16.0, 68.0),
                );
                let fitted = fit_aspect_rect(img_area, w, h);
                p.image(
                    tex_id,
                    fitted,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                p.text(
                    Pos2::new(inner.center().x, inner.bottom() - 34.0),
                    Align2::CENTER_CENTER,
                    book.display_title(),
                    FontId::proportional(14.0),
                    bc.ink,
                );
                if let Some(author) = &book.metadata.author {
                    p.text(
                        Pos2::new(inner.center().x, inner.bottom() - 16.0),
                        Align2::CENTER_CENTER,
                        author,
                        FontId::proportional(11.5),
                        bc.muted,
                    );
                }
                return;
            }
        }
    }

    p.text(
        Pos2::new(inner.center().x, inner.top() + inner.height() * 0.25),
        Align2::CENTER_CENTER,
        "EX LIBRIS · OMNIBOOK",
        FontId::proportional(10.5),
        bc.muted,
    );
    let title_g = p.layout(
        book.display_title().to_owned(),
        FontId::proportional(20.0),
        bc.ink,
        (inner.width() - 32.0).max(80.0),
    );
    let title_sz = title_g.size();
    p.galley(
        Pos2::new(
            inner.center().x - title_sz.x * 0.5,
            inner.center().y - title_sz.y * 0.5 - 12.0,
        ),
        title_g,
        bc.ink,
    );
    if let Some(author) = &book.metadata.author {
        p.text(
            Pos2::new(inner.center().x, inner.center().y + title_sz.y * 0.5 + 8.0),
            Align2::CENTER_TOP,
            author,
            FontId::proportional(13.0),
            bc.muted,
        );
    }
    p.text(
        Pos2::new(inner.center().x, inner.bottom() - 18.0),
        Align2::CENTER_BOTTOM,
        format!(".{}", book.format.extension().to_uppercase()),
        FontId::proportional(11.0),
        bc.accent,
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
    ctx: &egui::Context,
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
    match cache.get_or_load_spread_page(ctx, page_idx, &vpage.source, 115) {
        Ok((tex_id, [w, h])) => {
            let fitted = fit_aspect_rect(content_rect, w, h);
            p.image(
                tex_id,
                fitted,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        Err(err) => {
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
