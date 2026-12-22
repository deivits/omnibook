use egui::{Button, Context, RichText, Ui};

use super::mobile_layout::ViewportClass;
use super::theme::ThemePalette;

pub(super) fn tapped_to_exit(ctx: &Context, focused: bool) -> bool {
    focused
        && ViewportClass::from_screen(ctx).is_compact()
        && ctx.input(|i| {
            let screen = i.screen_rect();
            i.pointer.primary_clicked()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|tap| (tap.x - screen.center().x).abs() <= screen.width() * 0.25)
        })
}

pub(super) fn chapter_navigation(
    ui: &mut Ui,
    pal: ThemePalette,
    index: usize,
    total: usize,
) -> Option<usize> {
    let label = format!("Capítulo {} / {total}", index + 1);
    if ViewportClass::from_screen(ui.ctx()).is_compact() || ui.available_width() < 430. {
        return page_stepper(ui, pal, index, total, &label);
    }
    let mut go = None;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(index > 0, Button::new("« Capítulo anterior"))
            .clicked()
        {
            go = Some(index - 1);
        }
        ui.label(RichText::new(label).color(pal.muted));
        if ui
            .add_enabled(index + 1 < total, Button::new("Siguiente capítulo »"))
            .clicked()
        {
            go = Some(index + 1);
        }
    });
    go
}

pub(super) fn page_stepper(
    ui: &mut Ui,
    pal: ThemePalette,
    index: usize,
    total: usize,
    label: &str,
) -> Option<usize> {
    let mut go = None;
    let width = ui.available_width();
    let button_w = (width * 0.29).clamp(76., 112.);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.spacing_mut().button_padding.x = 4.;
        let button = |text| {
            Button::new(RichText::new(text).size(14.).color(pal.text))
                .min_size(egui::vec2(button_w, 48.))
                .corner_radius(12.)
        };
        if ui.add_enabled(index > 0, button("Anterior")).clicked() {
            go = Some(index - 1);
        }
        ui.add_sized(
            [width - 2. * button_w - 8., 48.],
            egui::Label::new(RichText::new(label).size(13.).color(pal.muted)).wrap(),
        );
        if ui
            .add_enabled(index + 1 < total, button("Siguiente"))
            .clicked()
        {
            go = Some(index + 1);
        }
    });
    go
}

pub(super) fn go_to_page(
    ui: &mut Ui,
    pal: ThemePalette,
    page_index: usize,
    total: usize,
    input: &mut String,
) -> Option<usize> {
    let compact = ViewportClass::from_screen(ui.ctx()).is_compact();
    let height = if compact { super::controls::TOUCH } else { 32. };
    let mut target = None;
    let mut invalid = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Ir a página").size(14.).color(pal.text));
        let width = (ui.available_width() - 68.).clamp(52., 108.);
        let edit = ui.add(
            egui::TextEdit::singleline(input)
                .desired_width(width - 16.)
                .min_size(egui::vec2(width, height))
                .margin(egui::Margin::symmetric(8, 4))
                .vertical_align(egui::Align::Center)
                .font(egui::FontId::proportional(15.))
                .hint_text((page_index + 1).to_string()),
        );
        let requested = input
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=total).contains(n));
        invalid = !input.is_empty() && requested.is_none();
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let go = ui.add_enabled(
            requested.is_some(),
            Button::new("Ir").min_size(egui::vec2(54., height)),
        );
        if go.clicked() || enter {
            target = requested.map(|n| n - 1);
            if target.is_some() {
                input.clear();
            }
        }
    });
    if invalid {
        ui.label(RichText::new(format!("Elegí una página del 1 al {total}.")).color(pal.error_fg));
    }
    target
}

pub(super) fn visual_controls(
    ui: &mut Ui,
    pal: ThemePalette,
    index: usize,
    total: usize,
    zoom: f32,
) -> (Option<usize>, Option<f32>) {
    let mut go = None;
    let mut scale = None;
    let label = format!("{} de {total}", index + 1);
    let wide = ui.available_width() >= 540.;
    let height = super::controls::TOUCH;
    if !wide {
        go = page_stepper(ui, pal, index, total, &label);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = height;
        if wide {
            let size = egui::vec2(302., height);
            go = ui
                .allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                    page_stepper(ui, pal, index, total, &label)
                })
                .inner;
        }
        if total > 1 {
            let mut number = index + 1;
            ui.spacing_mut().slider_width = ui.available_width() - 76.;
            let selector = egui::Slider::new(&mut number, 1..=total).show_value(false);
            if super::controls::slider(ui, pal, selector).changed() {
                go = Some(number - 1);
            }
        }
        let pct = format!("{:.0}%", zoom * 100.);
        if ui
            .add_sized([64., height], Button::new(pct))
            .on_hover_text("Ajustar al ancho")
            .clicked()
        {
            scale = Some(1.);
        }
    });
    (go, scale)
}
