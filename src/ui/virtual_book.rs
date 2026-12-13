use std::path::PathBuf;

use egui::{Pos2, Rect, RichText, Sense, Ui, Vec2};

use crate::library::ReaderTheme;
use crate::model::{Book, ViewMode};
use crate::ui::page_cache::PageTextureCache;
use crate::ui::page_flip::{FlipDirection, FlipEvent, PageFlipState};
use crate::ui::paginator::{
    page_to_spread, paginate_book, spread_pages, total_spreads, VirtualTextPage,
};
use crate::ui::theme::ThemePalette;
use crate::ui::virtual_book_leaf::{
    handle_book_pointer, paint_book_boards_and_edges, paint_gutter_shadow, paint_turning_leaf,
};
use crate::ui::virtual_book_pages::{book_colors, paint_static_page_face};

#[derive(Debug, Clone)]
pub enum VirtualBookAction {
    SpreadChanged {
        page_index: usize,
        chapter_index: usize,
    },
    BackToShelf,
}

#[derive(Debug, Default)]
pub struct VirtualBookState {
    pub spread_index: usize,
    pub flip: PageFlipState,
    pub text_pages: Vec<VirtualTextPage>,
    layout_key: Option<(PathBuf, u32, u32, u32)>,
}

impl VirtualBookState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_for_book(&mut self, page_index: usize) {
        self.spread_index = page_to_spread(page_index);
        self.flip = PageFlipState::Idle;
        self.text_pages.clear();
        self.layout_key = None;
    }

    pub fn sync_to_page(&mut self, page_index: usize) {
        self.spread_index = page_to_spread(page_index);
        self.flip = PageFlipState::Idle;
    }

    pub fn sync_to_chapter(&mut self, chapter_index: usize) -> Option<usize> {
        let page_idx = self
            .text_pages
            .iter()
            .find(|p| p.chapter_index >= chapter_index)
            .or_else(|| self.text_pages.last())?
            .page_index;
        self.sync_to_page(page_idx);
        Some(page_idx)
    }

    pub fn start_flip(&mut self, dir: FlipDirection, total: usize) {
        if self.flip.is_active() {
            return;
        }
        let allowed = match dir {
            FlipDirection::Forward => self.spread_index + 1 < total,
            FlipDirection::Backward => self.spread_index > 0,
        };
        if allowed {
            self.flip.start_click(dir);
        }
    }

    pub fn uses_visual_spreads(book: &Book) -> bool {
        !book.visual_pages.is_empty()
            && (book.preferred_view == ViewMode::VisualPages || book.chapters.is_empty())
    }

    pub fn current_total_spreads(&self, book: &Book) -> usize {
        if Self::uses_visual_spreads(book) {
            total_spreads(book.visual_pages.len())
        } else {
            total_spreads(self.text_pages.len())
        }
    }

    pub fn current_location(&self, book: &Book) -> (usize, usize) {
        let uses_visual = Self::uses_visual_spreads(book);
        let total = if uses_visual {
            book.visual_pages.len()
        } else {
            self.text_pages.len()
        };
        let (left, right) = spread_pages(self.spread_index, total);
        let page_index = left.or(right).unwrap_or(0);
        let chapter_index = if uses_visual {
            0
        } else {
            self.text_pages
                .get(page_index)
                .map_or(0, |p| p.chapter_index)
        };
        (page_index, chapter_index)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_virtual_book(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    theme: ReaderTheme,
    book: &Book,
    font_size: f32,
    state: &mut VirtualBookState,
) -> Option<VirtualBookAction> {
    let mut action = None;
    let avail = ui.available_rect_before_wrap();
    let nav_h = 44.0;
    let desk_rect = Rect::from_min_max(
        avail.left_top(),
        Pos2::new(
            avail.right(),
            (avail.bottom() - nav_h).max(avail.top() + 240.0),
        ),
    );

    let max_w = (desk_rect.width() - 56.0).max(320.0);
    let max_h = (desk_rect.height() - 32.0).max(220.0);
    let mut book_w = max_w;
    let mut book_h = book_w / 1.42;
    if book_h > max_h {
        book_h = max_h;
        book_w = book_h * 1.42;
    }
    let page_w = (book_w * 0.5).floor();
    let page_h = book_h.floor();
    let spine_x = desk_rect.center().x.round();
    let book_top = (desk_rect.center().y - page_h * 0.5).round();
    let left_rect = Rect::from_min_size(
        Pos2::new(spine_x - page_w, book_top),
        Vec2::new(page_w, page_h),
    );
    let right_rect = Rect::from_min_size(Pos2::new(spine_x, book_top), Vec2::new(page_w, page_h));
    let book_rect = Rect::from_min_max(left_rect.left_top(), right_rect.right_bottom());

    let uses_visual = VirtualBookState::uses_visual_spreads(book);
    if !uses_visual {
        ensure_text_pagination(book, state, page_w, page_h, font_size);
    }

    let total_pages = if uses_visual {
        book.visual_pages.len()
    } else {
        state.text_pages.len()
    };
    let total_sp = total_spreads(total_pages);
    if total_sp == 0 {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Este libro no contiene páginas visibles.").color(pal.muted));
            if ui.button("« Volver a la biblioteca").clicked() {
                action = Some(VirtualBookAction::BackToShelf);
            }
        });
        return action;
    }
    state.spread_index = state.spread_index.min(total_sp - 1);

    let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.05);
    if let Some(FlipEvent::Completed(dir)) = state.flip.advance(dt) {
        match dir {
            FlipDirection::Forward if state.spread_index + 1 < total_sp => state.spread_index += 1,
            FlipDirection::Backward if state.spread_index > 0 => state.spread_index -= 1,
            _ => {}
        }
        let (page_index, chapter_index) = state.current_location(book);
        action = Some(VirtualBookAction::SpreadChanged {
            page_index,
            chapter_index,
        });
    }
    if state.flip.is_active() {
        ctx.request_repaint();
    }

    ui.allocate_rect(desk_rect, Sense::hover());
    let book_resp = ui.interact(
        book_rect,
        ui.make_persistent_id("virtual_book_area"),
        Sense::click_and_drag(),
    );

    let (cur_left, cur_right) = spread_pages(state.spread_index, total_pages);
    let active_flip = state.flip.active_params();
    let (under_left, under_right) = match active_flip {
        None => (cur_left, cur_right),
        Some((FlipDirection::Forward, _, _)) => {
            let (_, next_right) =
                spread_pages((state.spread_index + 1).min(total_sp - 1), total_pages);
            (cur_left, next_right)
        }
        Some((FlipDirection::Backward, _, _)) => {
            let (prev_left, _) = spread_pages(state.spread_index.saturating_sub(1), total_pages);
            (prev_left, cur_right)
        }
    };

    let bc = book_colors(theme, pal);
    paint_book_boards_and_edges(ui.painter(), book_rect, &bc, state.spread_index, total_sp);

    paint_static_page_face(
        ui,
        ctx,
        cache,
        &bc,
        book,
        &state.text_pages,
        uses_visual,
        under_left,
        true,
        left_rect,
        font_size,
    );
    paint_static_page_face(
        ui,
        ctx,
        cache,
        &bc,
        book,
        &state.text_pages,
        uses_visual,
        under_right,
        false,
        right_rect,
        font_size,
    );
    paint_gutter_shadow(ui.painter(), spine_x, book_top, page_h);

    if let Some((dir, progress, pointer_y)) = active_flip {
        let (front_pg, back_pg) = match dir {
            FlipDirection::Forward => {
                let (next_left, _) =
                    spread_pages((state.spread_index + 1).min(total_sp - 1), total_pages);
                (cur_right, next_left)
            }
            FlipDirection::Backward => {
                let (_, prev_right) =
                    spread_pages(state.spread_index.saturating_sub(1), total_pages);
                (cur_left, prev_right)
            }
        };
        paint_turning_leaf(
            ui.painter(),
            ctx,
            cache,
            &bc,
            book,
            &state.text_pages,
            uses_visual,
            spine_x,
            book_top,
            page_w,
            page_h,
            dir,
            progress,
            pointer_y,
            front_pg,
            back_pg,
        );
    }

    let can_prev = state.spread_index > 0;
    let can_next = state.spread_index + 1 < total_sp;
    handle_book_pointer(
        ui,
        ctx,
        &book_resp,
        book_rect,
        spine_x,
        page_w,
        bc.paper_edge,
        state,
        total_sp,
        can_prev,
        can_next,
    );

    render_bottom_nav(ui, pal, state, total_sp, total_pages, book, &mut action);
    action
}

fn ensure_text_pagination(
    book: &Book,
    state: &mut VirtualBookState,
    page_w: f32,
    page_h: f32,
    font_size: f32,
) {
    let key = (
        book.source_path.clone(),
        (page_w / 16.0).round() as u32,
        (page_h / 16.0).round() as u32,
        (font_size * 2.0).round() as u32,
    );
    if state.layout_key.as_ref() == Some(&key) {
        return;
    }
    let was_initialized = state.layout_key.is_some();
    let old_total = state.text_pages.len();
    let (ol, or) = spread_pages(state.spread_index, old_total);
    let old_page = ol.or(or).unwrap_or(0);

    let usable_w = (page_w - 48.0).max(120.0);
    let usable_h = (page_h - 64.0).max(120.0);
    let chars_per_line = (usable_w / (font_size * 0.52).max(6.0))
        .floor()
        .clamp(24.0, 92.0) as usize;
    let lines_per_page = (usable_h / (font_size * 1.38).max(15.0))
        .floor()
        .clamp(8.0, 48.0) as usize;

    state.text_pages = paginate_book(book, chars_per_line, lines_per_page);
    state.layout_key = Some(key);
    let new_total = state.text_pages.len();
    if was_initialized && old_total > 0 && new_total > 0 {
        let mapped = (old_page * new_total) / old_total;
        state.spread_index = page_to_spread(mapped.min(new_total - 1));
    } else if new_total > 0 {
        state.spread_index = state.spread_index.min(total_spreads(new_total) - 1);
    } else {
        state.spread_index = 0;
    }
}

fn render_bottom_nav(
    ui: &mut Ui,
    pal: ThemePalette,
    state: &mut VirtualBookState,
    total_sp: usize,
    total_pages: usize,
    book: &Book,
    action: &mut Option<VirtualBookAction>,
) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                state.spread_index > 0,
                egui::Button::new("« Página anterior"),
            )
            .clicked()
        {
            state.start_flip(FlipDirection::Backward, total_sp);
        }

        let label = match spread_pages(state.spread_index, total_pages) {
            (None, Some(0)) => format!("Portada · Pág. 1 de {total_pages}"),
            (Some(l), Some(r)) => format!("Páginas {}–{} de {total_pages}", l + 1, r + 1),
            (Some(l), None) => format!("Página {} de {total_pages} · Fin", l + 1),
            _ => format!("{} / {}", state.spread_index + 1, total_sp),
        };
        ui.label(RichText::new(label).strong().color(pal.text));

        if total_sp > 1 {
            let mut sp_num = state.spread_index + 1;
            if ui
                .add(egui::Slider::new(&mut sp_num, 1..=total_sp).show_value(false))
                .changed()
            {
                state.spread_index = sp_num - 1;
                state.flip = PageFlipState::Idle;
                let (page_index, chapter_index) = state.current_location(book);
                *action = Some(VirtualBookAction::SpreadChanged {
                    page_index,
                    chapter_index,
                });
            }
        }

        if ui
            .add_enabled(
                state.spread_index + 1 < total_sp,
                egui::Button::new("Siguiente página »"),
            )
            .clicked()
        {
            state.start_flip(FlipDirection::Forward, total_sp);
        }
    });
}
