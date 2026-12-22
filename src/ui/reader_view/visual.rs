use egui::{Align, RichText, ScrollArea, Ui};

use super::{ReaderAction, ReaderViewParams};
use crate::model::Book;
use crate::ui::controls::{primary, touch_spacing};
use crate::ui::feedback::page_error;
use crate::ui::mobile_layout::{
    handle_visual_touch_gestures, render_visual_page_bar, visual_page_display_size, ViewportClass,
    VisualTouchGesture,
};
use crate::ui::page_cache::{PageLoadStatus, PageTextureCache};

pub(super) fn render_visual(
    ui: &mut Ui,
    cache: &mut PageTextureCache,
    book: &Book,
    params: ReaderViewParams<'_>,
) -> Option<ReaderAction> {
    if book.visual_pages.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new("Este libro no tiene páginas visuales.").color(params.pal.muted),
            );
        });
        return None;
    }

    let total = book.visual_pages.len();
    let pg_idx = params.page_index.min(total - 1);
    let mut action = None;
    let compact = ViewportClass::from_screen(ui.ctx()).is_compact() || ui.available_width() < 530.;

    if !params.focus_mode {
        let (go_page, new_zoom) =
            render_visual_page_bar(ui, params.pal, pg_idx, total, params.zoom, compact);
        action = go_page
            .map(ReaderAction::GoPage)
            .or(new_zoom.map(ReaderAction::SetZoom));
        ui.separator();
    }
    let dpi = crate::ui::mobile_layout::visual_render_dpi(params.zoom);
    let source = &book.visual_pages[pg_idx].source;
    let avail_w = (ui.available_width() - if compact { 8.0 } else { 24.0 }).max(160.0);

    let status = cache.request_page_smooth(pg_idx, source, dpi);
    for neighbor in [
        (pg_idx + 1 < total).then_some(pg_idx + 1),
        pg_idx.checked_sub(1),
    ]
    .into_iter()
    .flatten()
    {
        cache.prefetch_page(neighbor, &book.visual_pages[neighbor].source, dpi);
    }

    ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| match status {
            PageLoadStatus::Ready(tex_id, [w, h]) => {
                let size = visual_page_display_size(w, h, avail_w, params.zoom, params.fit_width);
                if params.focus_mode {
                    let pad = ((ui.available_height() - size.y) * 0.5).max(0.0);
                    if pad > 0.0 {
                        ui.add_space(pad);
                    }
                }
                let align = if size.x > ui.available_width() {
                    Align::Min
                } else {
                    Align::Center
                };
                ui.with_layout(egui::Layout::top_down(align), |ui| {
                    let resp = ui.add(egui::Image::new((tex_id, size)).sense(egui::Sense::click()));
                    if let Some(g) =
                        handle_visual_touch_gestures(ui, &resp, pg_idx, total, params.zoom, compact)
                    {
                        action = Some(match g {
                            VisualTouchGesture::GoPage(p) => ReaderAction::GoPage(p),
                            VisualTouchGesture::SetZoom(z) => ReaderAction::SetZoom(z),
                            VisualTouchGesture::ToggleFocus => ReaderAction::ToggleFocus,
                        });
                    }
                });
            }
            PageLoadStatus::Loading => {
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(format!("Cargando página {}…", pg_idx + 1))
                            .color(params.pal.muted),
                    );
                });
            }
            PageLoadStatus::Error(_) => {
                let pal = params.pal;
                egui::Frame::new()
                    .fill(pal.error_bg)
                    .corner_radius(12.)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_width((avail_w - 24.).min(460.));
                        touch_spacing(ui);
                        ui.label(
                            RichText::new(page_error(pg_idx))
                                .color(pal.error_fg)
                                .strong(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(primary("Reintentar", pal)).clicked() {
                                cache.clear_pages();
                                ui.ctx().request_repaint();
                            }
                            if !book.chapters.is_empty() && ui.button("Ver texto").clicked() {
                                action = Some(ReaderAction::SwitchToReflow);
                            }
                        });
                    });
            }
        });

    action
}
