use egui::{Button, Frame, RichText, Stroke, Ui, Vec2};

use super::theme::ThemePalette;

pub(super) const TOUCH: f32 = 48.0;

pub(super) fn short_landscape(ctx: &egui::Context) -> bool {
    let size = ctx.screen_rect().size();
    size.x >= 590. && size.y < 500.
}

pub(super) fn touch_spacing(ui: &mut Ui) {
    ui.spacing_mut().interact_size.y = TOUCH;
    ui.spacing_mut().button_padding = egui::vec2(9., 6.);
    ui.spacing_mut().item_spacing = egui::vec2(6., 6.);
}

pub(super) fn primary(label: &str, pal: ThemePalette) -> Button<'static> {
    Button::new(
        RichText::new(label.to_owned())
            .size(15.)
            .color(pal.bg)
            .strong(),
    )
    .fill(pal.accent)
    .stroke(Stroke::NONE)
    .corner_radius(12.)
    .min_size(Vec2::splat(TOUCH))
}

pub(super) fn panel(pal: ThemePalette) -> Frame {
    Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1_f32, pal.border))
        .corner_radius(15.)
        .inner_margin(14)
}

pub(super) fn sheet(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    pal: ThemePalette,
    content: impl FnOnce(&mut Ui),
) -> bool {
    let size = ctx.screen_rect().size();
    let sheet = egui::Modal::new(egui::Id::new(id))
        .frame(panel(pal))
        .show(ctx, |ui| {
            ui.set_width((size.x - 60.).clamp(186., width));
            ui.set_max_height((size.y - 96.).max(116.));
            touch_spacing(ui);
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, true])
                .max_height((size.y - 96.).max(116.))
                .show(ui, content);
        });
    sheet.should_close()
}

pub(super) fn slider(ui: &mut Ui, pal: ThemePalette, control: egui::Slider<'_>) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().slider_rail_height = 5.;
        ui.visuals_mut().widgets.inactive.bg_fill = pal.muted;
        ui.visuals_mut().widgets.inactive.fg_stroke = Stroke::new(2_f32, pal.surface);
        ui.visuals_mut().selection.bg_fill = pal.accent;
        let control = if ui.spacing().interact_size.y >= 30. {
            control.handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.25 })
        } else {
            control
        };
        ui.add(control.trailing_fill(true))
    })
    .inner
}
