use egui::{FontId, Rect, Ui};

use crate::{
    model::Book,
    ui::{
        page_flip::{compute_book_spread_layout, BookSpreadLayout, FlipDirection},
        paginator::{paginate_with, push_wrapped_lines, PageLineKind, VirtualTextPage},
        theme::serif_font,
    },
};

pub(super) fn layout(
    desk: Rect,
    single: bool,
    index: usize,
    turn: Option<(FlipDirection, f32)>,
) -> BookSpreadLayout {
    if !single {
        return compute_book_spread_layout(desk, index, turn);
    }
    let landscape = desk.height() < 340. && desk.width() >= 360.;
    let height = (desk.height() - if landscape { 16. } else { 32. })
        .clamp(88., (desk.width() * 1.6).max(88.))
        .floor();
    let ratio = if landscape { 2.8 } else { 1.8 };
    let width = (desk.width() - 32.)
        .clamp(80., (height * ratio).max(80.))
        .floor();
    let page = Rect::from_center_size(desk.center(), egui::vec2(width, height));
    BookSpreadLayout {
        page_w: width,
        page_h: height,
        spine_x: page.left(),
        book_top: page.top(),
        left_rect: Rect::NOTHING,
        right_rect: page,
        book_rect: page,
        open_t: 0.,
        show_left_face: false,
    }
}

pub(super) fn front_cover(layout: &BookSpreadLayout) -> BookSpreadLayout {
    let width = (layout.page_h * 0.72).min(layout.page_w);
    let page = Rect::from_center_size(layout.book_rect.center(), egui::vec2(width, layout.page_h));
    BookSpreadLayout {
        page_w: width,
        spine_x: page.left(),
        right_rect: page,
        book_rect: page,
        ..*layout
    }
}

pub(in crate::ui) fn line_font(kind: PageLineKind, size: f32) -> FontId {
    match kind {
        PageLineKind::ChapterTitle => FontId::proportional(size * 1.16),
        PageLineKind::Heading(level) => {
            FontId::proportional(size * if level <= 1 { 1.12 } else { 1.05 })
        }
        PageLineKind::Code => FontId::monospace((size * 0.85).max(10.)),
        PageLineKind::Quote => serif_font(size * 0.96),
        _ => serif_font(size),
    }
}

pub(in crate::ui) fn line_height(size: f32) -> f32 {
    (size * 1.48).ceil()
}

pub(super) fn paginate(
    ui: &Ui,
    book: &Book,
    layout: &BookSpreadLayout,
    size: f32,
) -> Vec<VirtualTextPage> {
    let rows = ((layout.page_h - 60.) / line_height(size)).floor().max(1.) as usize;
    let mut widths = std::collections::HashMap::new();
    ui.fonts(|fonts| {
        paginate_with(book, rows, |lines, kind, index, text| {
            let font = line_font(kind, size);
            let inset = match kind {
                PageLineKind::Quote => 10.,
                PageLineKind::ListItem => size + 6.,
                PageLineKind::Code => 8.,
                _ => 0.,
            };
            let width = (layout.page_w - 48. - inset).max(12.);
            let cache = widths.entry(kind).or_insert([0.; 256]);
            push_wrapped_lines(lines, kind, index, text, width, |ch| {
                if let Some(w) = cache.get_mut(ch as usize) {
                    if *w == 0. {
                        *w = fonts.glyph_width(&font, ch);
                    }
                    *w
                } else {
                    fonts.glyph_width(&font, ch)
                }
            });
        })
    })
}
