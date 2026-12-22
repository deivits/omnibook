use super::{
    spread_pages, Book, FlipDirection, PageFlipState, ThemePalette, VirtualBookAction,
    VirtualBookState,
};
use egui::{RichText, Ui};

pub(super) const SIDE_WIDTH: f32 = 98.;

pub(super) fn side_nav(
    ui: &mut Ui,
    pal: ThemePalette,
    desk: egui::Rect,
    state: &mut VirtualBookState,
    total: usize,
) {
    let index = state.spread_index;
    let size = egui::vec2(SIDE_WIDTH - 8., crate::ui::controls::TOUCH);
    let thumb_y = ui
        .ctx()
        .screen_rect()
        .center()
        .y
        .clamp(desk.top() + size.y * 0.5, desk.bottom() - size.y * 0.5);
    for (label, direction, x, enabled) in [
        ("Anterior", FlipDirection::Backward, desk.left(), index > 0),
        (
            "Siguiente",
            FlipDirection::Forward,
            desk.right() - SIDE_WIDTH,
            index + 1 < total,
        ),
    ] {
        let center = egui::pos2(x + SIDE_WIDTH * 0.5, thumb_y);
        let rect = egui::Rect::from_center_size(center, size);
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        let button = egui::Button::new(RichText::new(label).size(14.).color(pal.text))
            .min_size(size)
            .corner_radius(12.);
        if side
            .add_enabled(enabled && !state.flip.is_active(), button)
            .clicked()
        {
            state.start_flip(direction, total);
        }
    }
}

pub(super) fn compact_nav(
    ui: &mut Ui,
    pal: ThemePalette,
    state: &mut VirtualBookState,
    book: &Book,
    total: usize,
    slider: bool,
    action: &mut Option<VirtualBookAction>,
) {
    let index = state.spread_index;
    let label = if index == 0 && !VirtualBookState::uses_visual_spreads(book) {
        "Portada".into()
    } else {
        format!("{} de {total}", index + 1)
    };
    if let Some(go) = crate::ui::reader_controls::page_stepper(ui, pal, index, total, &label) {
        let dir = if go > index {
            FlipDirection::Forward
        } else {
            FlipDirection::Backward
        };
        state.start_flip(dir, total);
    }
    if slider && total > 1 {
        ui.spacing_mut().slider_width = ui.available_width() - 2.;
        ui.spacing_mut().interact_size.y = 30.;
        scrub(ui, pal, state, total, book, action);
    }
}

fn scrub(
    ui: &mut Ui,
    pal: ThemePalette,
    state: &mut VirtualBookState,
    total: usize,
    book: &Book,
    action: &mut Option<VirtualBookAction>,
) {
    let mut number = state.spread_index + 1;
    if crate::ui::controls::slider(
        ui,
        pal,
        egui::Slider::new(&mut number, 1..=total).show_value(false),
    )
    .changed()
    {
        state.spread_index = number - 1;
        state.flip = PageFlipState::Idle;
        state.selected_page = None;
        let (page_index, chapter_index) = state.current_location(book);
        *action = Some(VirtualBookAction::SpreadChanged {
            page_index,
            chapter_index,
        });
    }
}

pub(super) fn render_bottom_nav(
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
            scrub(ui, pal, state, total_sp, book, action);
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
