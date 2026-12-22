mod nav;
pub(super) mod paper;
mod position;

use std::path::PathBuf;

use egui::{RichText, Sense, Ui};

use crate::library::ReaderTheme;
use crate::model::{Book, ViewMode};
use crate::ui::page_cache::PageTextureCache;
use crate::ui::page_flip::{FlipDirection, FlipEvent, PageFlipState};
use crate::ui::paginator::{spread_pages, VirtualTextPage};
use crate::ui::theme::ThemePalette;
use crate::ui::toolbar::SearchState;
use crate::ui::virtual_book_leaf::{
    handle_book_pointer, paint_book_boards_and_edges, paint_cover_hinge_shadow,
    paint_gutter_shadow, paint_turning_leaf,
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
    single: bool,
    selected_page: Option<usize>,
    pending_chapter: Option<(usize, Option<usize>)>,
    layout_key: Option<(PathBuf, u32, u32, u32)>,
}

impl VirtualBookState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_for_book(&mut self, page_index: usize) {
        self.single = false;
        self.sync_to_page(page_index);
        self.text_pages.clear();
        self.layout_key = None;
    }

    pub fn sync_to_page(&mut self, page_index: usize) {
        self.selected_page = Some(page_index);
        self.pending_chapter = None;
        self.spread_index = self.index_of(page_index);
        self.flip = PageFlipState::Idle;
    }

    pub fn sync_to_chapter(&mut self, chapter_index: usize) -> Option<usize> {
        if self.text_pages.is_empty() {
            self.pending_chapter = Some((chapter_index, None));
            return None;
        }
        let page_idx = self
            .text_pages
            .iter()
            .skip(1)
            .find(|p| p.chapter_index >= chapter_index)
            .or_else(|| self.text_pages.last())?
            .page_index;
        self.sync_to_page(page_idx);
        Some(page_idx)
    }

    pub fn sync_to_block(&mut self, chapter_index: usize, block_index: usize) -> Option<usize> {
        if self.text_pages.is_empty() {
            self.pending_chapter = Some((chapter_index, Some(block_index)));
            return None;
        }
        let page_idx = self
            .text_pages
            .iter()
            .find(|p| {
                p.chapter_index == chapter_index
                    && p.lines.iter().any(|l| l.block_index == Some(block_index))
            })
            .or_else(|| {
                self.text_pages
                    .iter()
                    .skip(1)
                    .find(|p| p.chapter_index >= chapter_index)
            })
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
            self.count(book.visual_pages.len())
        } else {
            self.count(self.text_pages.len())
        }
    }

    pub fn current_location(&self, book: &Book) -> (usize, usize) {
        let uses_visual = Self::uses_visual_spreads(book);
        let total = if uses_visual {
            book.visual_pages.len()
        } else {
            self.text_pages.len()
        };
        let page_index = self.active_page(total);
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
    search: &SearchState,
    state: &mut VirtualBookState,
    focus_mode: bool,
) -> Option<VirtualBookAction> {
    let mut action = None;
    let mut desk_rect = ui.available_rect_before_wrap();
    let compact = super::mobile_layout::ViewportClass::from_screen(ctx).is_compact()
        || desk_rect.width() < 580.;
    let side_nav = compact && !focus_mode && desk_rect.width() >= 560. && desk_rect.height() < 340.;
    let nav_h = if focus_mode || side_nav {
        0.
    } else if compact && desk_rect.height() >= 420. {
        94.
    } else if compact {
        55.
    } else {
        44.
    };
    desk_rect.set_height((desk_rect.height() - nav_h).max(100.));
    let full_desk = desk_rect;
    if side_nav {
        desk_rect = desk_rect.shrink2(egui::vec2(nav::SIDE_WIDTH, 0.));
    }
    let single = desk_rect.width() < 580. || desk_rect.height() < 340.;
    let initial = paper::layout(desk_rect, single, state.spread_index, None);
    let uses_visual = VirtualBookState::uses_visual_spreads(book);
    if state.prepare(ui, book, &initial, font_size, single) {
        let (page_index, chapter_index) = state.current_location(book);
        action = Some(VirtualBookAction::SpreadChanged {
            page_index,
            chapter_index,
        });
    }
    let total_pages = if uses_visual {
        book.visual_pages.len()
    } else {
        state.text_pages.len()
    };
    let total_sp = state.count(total_pages);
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
        state.selected_page = None;
        let (page_index, chapter_index) = state.current_location(book);
        action = Some(VirtualBookAction::SpreadChanged {
            page_index,
            chapter_index,
        });
    }
    if state.flip.is_active() {
        ctx.request_repaint();
    }

    let active_flip = state.flip.active_params();
    let layout = paper::layout(
        desk_rect,
        single,
        state.spread_index,
        active_flip.map(|(dir, prog, _)| (dir, prog)),
    );

    let separate_cover = single && !uses_visual && layout.page_w > layout.page_h;
    let cover = paper::front_cover(&layout);
    let layout = if separate_cover && state.spread_index == 0 && active_flip.is_none() {
        cover
    } else {
        layout
    };
    ui.allocate_rect(desk_rect, Sense::hover());
    let book_resp = ui.interact(
        layout.book_rect,
        ui.make_persistent_id("virtual_book_area"),
        Sense::click_and_drag(),
    );

    let (cur_left, cur_right) = state.pages_at(state.spread_index, total_pages);
    let (under_left, under_right) = match active_flip {
        None => (cur_left, cur_right),
        Some((FlipDirection::Forward, _, _)) => {
            let (_, next_right) =
                state.pages_at((state.spread_index + 1).min(total_sp - 1), total_pages);
            (cur_left, next_right)
        }
        Some((FlipDirection::Backward, _, _)) => {
            let (prev_left, _) = state.pages_at(state.spread_index.saturating_sub(1), total_pages);
            (prev_left, cur_right)
        }
    };

    let bc = book_colors(theme, pal);
    paint_book_boards_and_edges(
        ui.painter(),
        layout.book_rect,
        &bc,
        state.spread_index,
        total_sp,
        layout.show_left_face,
    );

    if layout.show_left_face {
        paint_static_page_face(
            ui,
            cache,
            &bc,
            book,
            &state.text_pages,
            uses_visual,
            under_left,
            true,
            layout.left_rect,
            font_size,
            search,
        );
    }
    paint_static_page_face(
        ui,
        cache,
        &bc,
        book,
        &state.text_pages,
        uses_visual,
        under_right,
        false,
        layout.right_rect,
        font_size,
        search,
    );
    if layout.show_left_face {
        paint_gutter_shadow(ui.painter(), layout.spine_x, layout.book_top, layout.page_h);
    } else {
        paint_cover_hinge_shadow(ui.painter(), layout.spine_x, layout.book_top, layout.page_h);
    }

    if let Some((dir, progress, pointer_y)) = active_flip {
        let (dir, progress, front_pg, back_pg) = if single {
            match dir {
                FlipDirection::Forward => (dir, progress * 0.5, cur_right, None),
                FlipDirection::Backward => (
                    FlipDirection::Forward,
                    (1. - progress) * 0.5,
                    state.spread_index.checked_sub(1),
                    None,
                ),
            }
        } else {
            let (front_pg, back_pg) = match dir {
                FlipDirection::Forward => {
                    let (next_left, _) =
                        state.pages_at((state.spread_index + 1).min(total_sp - 1), total_pages);
                    (cur_right, next_left)
                }
                FlipDirection::Backward => {
                    let (_, prev_right) =
                        spread_pages(state.spread_index.saturating_sub(1), total_pages);
                    (cur_left, prev_right)
                }
            };
            (dir, progress, front_pg, back_pg)
        };
        let leaf = if separate_cover && front_pg == Some(0) {
            cover
        } else {
            layout
        };
        paint_turning_leaf(
            ui.painter(),
            cache,
            &bc,
            book,
            &state.text_pages,
            uses_visual,
            leaf.spine_x,
            leaf.book_top,
            leaf.page_w,
            leaf.page_h,
            dir,
            progress,
            pointer_y,
            front_pg,
            back_pg,
        );
    }

    let can_prev = state.spread_index > 0;
    let can_next = state.spread_index + 1 < total_sp;
    if !crate::ui::reader_controls::tapped_to_exit(ctx, focus_mode) {
        handle_book_pointer(
            ui,
            ctx,
            &book_resp,
            layout.book_rect,
            desk_rect.center().x,
            if single {
                layout.book_rect.center().x
            } else {
                layout.spine_x
            },
            layout.page_w,
            bc.paper_edge,
            state,
            total_sp,
            can_prev,
            can_next,
        );
    }

    if uses_visual && !state.flip.is_active() {
        prefetch_neighbor_spreads(cache, book, state, total_sp, total_pages);
    }

    if !focus_mode {
        if side_nav {
            nav::side_nav(ui, pal, full_desk, state, total_sp);
        } else if compact {
            nav::compact_nav(ui, pal, state, book, total_sp, nav_h > 60., &mut action);
        } else {
            nav::render_bottom_nav(ui, pal, state, total_sp, total_pages, book, &mut action);
        }
    }
    action
}

fn prefetch_neighbor_spreads(
    cache: &mut PageTextureCache,
    book: &Book,
    state: &VirtualBookState,
    total_sp: usize,
    total_pages: usize,
) {
    let spread_idx = state.spread_index;
    let next_sp = (spread_idx + 1 < total_sp).then_some(spread_idx + 1);
    let prev_sp = spread_idx.checked_sub(1);
    for sp in next_sp.into_iter().chain(prev_sp) {
        let (left, right) = state.pages_at(sp, total_pages);
        for pg_idx in left.into_iter().chain(right) {
            if let Some(vpage) = book.visual_pages.get(pg_idx) {
                cache.prefetch_spread_page(pg_idx, &vpage.source, 115);
            }
        }
    }
}
