use std::f32::consts::PI;

use egui::{Pos2, Rect, Vec2};

const FLIP_SPEED_PER_SEC: f32 = 3.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlipDirection {
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlipEvent {
    Completed(FlipDirection),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum PageFlipState {
    #[default]
    Idle,
    Dragging {
        dir: FlipDirection,
        progress: f32,
        pointer_y: f32,
    },
    Animating {
        dir: FlipDirection,
        progress: f32,
        target: f32,
        pointer_y: f32,
    },
}

impl PageFlipState {
    pub fn start_click(&mut self, dir: FlipDirection) {
        *self = Self::Animating {
            dir,
            progress: 0.0,
            target: 1.0,
            pointer_y: 0.5,
        };
    }

    pub fn begin_drag(&mut self, dir: FlipDirection, pointer_y: f32) {
        *self = Self::Dragging {
            dir,
            progress: 0.0,
            pointer_y: pointer_y.clamp(0.0, 1.0),
        };
    }

    pub fn update_drag(&mut self, progress: f32, pointer_y: f32) {
        if let Self::Dragging {
            progress: p,
            pointer_y: py,
            ..
        } = self
        {
            *p = progress.clamp(0.0, 1.0);
            *py = pointer_y.clamp(0.0, 1.0);
        }
    }

    pub fn release_drag(&mut self, threshold: f32) {
        if let Self::Dragging {
            dir,
            progress,
            pointer_y,
        } = *self
        {
            let target = if progress >= threshold.clamp(0.0, 1.0) {
                1.0
            } else {
                0.0
            };
            *self = Self::Animating {
                dir,
                progress,
                target,
                pointer_y,
            };
        }
    }

    pub fn advance(&mut self, dt: f32) -> Option<FlipEvent> {
        let Self::Animating {
            dir,
            progress,
            target,
            ..
        } = self
        else {
            return None;
        };

        let step = dt.max(0.0) * FLIP_SPEED_PER_SEC;
        if *target >= 0.5 {
            *progress = (*progress + step).min(1.0);
            if *progress >= 1.0 {
                let completed_dir = *dir;
                *self = Self::Idle;
                return Some(FlipEvent::Completed(completed_dir));
            }
        } else {
            *progress = (*progress - step).max(0.0);
            if *progress <= 0.0 {
                *self = Self::Idle;
                return Some(FlipEvent::Cancelled);
            }
        }
        None
    }

    pub fn is_active(&self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn active_params(&self) -> Option<(FlipDirection, f32, f32)> {
        match *self {
            Self::Idle => None,
            Self::Dragging {
                dir,
                progress,
                pointer_y,
            }
            | Self::Animating {
                dir,
                progress,
                pointer_y,
                ..
            } => Some((dir, progress, pointer_y)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeafColumn {
    pub x0: f32,
    pub x1: f32,
    pub top_y0: f32,
    pub top_y1: f32,
    pub bottom_y0: f32,
    pub bottom_y1: f32,
    pub u0: f32,
    pub u1: f32,
    pub shade: f32,
}

/// Computes curved horizontal strip columns for a 3D page leaf hinged at `spine_x`.
#[allow(clippy::too_many_arguments)]
pub fn compute_leaf_columns(
    spine_x: f32,
    top_y: f32,
    page_w: f32,
    page_h: f32,
    dir: FlipDirection,
    progress: f32,
    pointer_y: f32,
    strips: usize,
) -> (Vec<LeafColumn>, bool) {
    let n = strips.max(1);
    let p = progress.clamp(0.0, 1.0);
    let py = pointer_y.clamp(0.0, 1.0);
    let theta = p * PI;
    let cos_t = theta.cos();
    let sin_t = theta.sin();
    let showing_back = p > 0.5;
    let dir_sign = match dir {
        FlipDirection::Forward => 1.0_f32,
        FlipDirection::Backward => -1.0_f32,
    };

    // Pointer height biases vertical corner lift toward top or bottom edge while lifting both.
    let top_bias = 1.0 + 0.5 * (1.0 - py);
    let bot_bias = 1.0 + 0.5 * py;
    let max_lift = page_h * 0.065 * sin_t;

    let sample = |t: f32| -> (f32, f32, f32) {
        // Mid-span bow gives paper curvature while anchoring spine (t=0) and outer edge (t=1).
        let bow = (t * (1.0 - t) * 4.0) * sin_t * (page_w * 0.05) * (1.0 - 2.0 * p);
        let x = spine_x + dir_sign * (t * page_w * cos_t + bow);
        let lift = max_lift * t;
        let y_top = top_y - lift * top_bias;
        let y_bot = top_y + page_h + lift * 0.35 * bot_bias;
        (x, y_top, y_bot)
    };

    let mut cols = Vec::with_capacity(n);
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let (x0, top_y0, bottom_y0) = sample(t0);
        let (x1, top_y1, bottom_y1) = sample(t1);
        let t_mid = 0.5 * (t0 + t1);
        let shade = (0.76 + 0.24 * (1.0 - sin_t * (1.0 - t_mid * 0.6))).clamp(0.6, 1.0);
        let spine_is_right_edge = matches!(
            (dir, showing_back),
            (FlipDirection::Forward, true) | (FlipDirection::Backward, false)
        );
        let (u0, u1) = if spine_is_right_edge {
            (1.0 - t0, 1.0 - t1)
        } else {
            (t0, t1)
        };
        cols.push(LeafColumn {
            x0,
            x1,
            top_y0,
            top_y1,
            bottom_y0,
            bottom_y1,
            u0,
            u1,
            shade,
        });
    }

    (cols, showing_back)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BookSpreadLayout {
    pub page_w: f32,
    pub page_h: f32,
    pub spine_x: f32,
    pub book_top: f32,
    pub left_rect: Rect,
    pub right_rect: Rect,
    /// Visual and interactive bounds: solo centered cover at spread 0, two-page spread when open.
    pub book_rect: Rect,
    /// `0.0` = closed solo cover, `1.0` = open two-page spread.
    pub open_t: f32,
    /// True only when a left page face belongs underneath (false on cover and cover open/close).
    pub show_left_face: bool,
}

/// Computes responsive virtual-book geometry: centered solo front cover on spread 0,
/// smoothly gliding into a centered two-page spread as the cover opens.
pub fn compute_book_spread_layout(
    desk_rect: Rect,
    spread_index: usize,
    active_flip: Option<(FlipDirection, f32)>,
) -> BookSpreadLayout {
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

    let (open_t, show_left_face) = match (spread_index, active_flip) {
        (0, None) => (0.0_f32, false),
        (0, Some((FlipDirection::Forward, p))) => (p.clamp(0.0, 1.0), false),
        (1, Some((FlipDirection::Backward, p))) => ((1.0 - p).clamp(0.0, 1.0), false),
        _ => (1.0_f32, true),
    };

    let center_x = desk_rect.center().x;
    let spine_x = (center_x - page_w * 0.5 * (1.0 - open_t)).round();
    let book_top = (desk_rect.center().y - page_h * 0.5).round();
    let left_rect = Rect::from_min_size(
        Pos2::new(spine_x - page_w, book_top),
        Vec2::new(page_w, page_h),
    );
    let right_rect = Rect::from_min_size(Pos2::new(spine_x, book_top), Vec2::new(page_w, page_h));
    let left_board_frac = if show_left_face {
        1.0
    } else {
        ((open_t - 0.48) / 0.52).clamp(0.0, 1.0)
    };
    let book_rect = Rect::from_min_max(
        Pos2::new(spine_x - page_w * left_board_frac, book_top),
        right_rect.right_bottom(),
    );

    BookSpreadLayout {
        page_w,
        page_h,
        spine_x,
        book_top,
        left_rect,
        right_rect,
        book_rect,
        open_t,
        show_left_face,
    }
}
