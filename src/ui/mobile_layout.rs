use egui::{RichText, Stroke, Ui, Vec2};

use crate::model::{Book, ViewMode};
use crate::ui::home_sidebar::HomeSection;
use crate::ui::theme::ThemePalette;
use crate::ui::virtual_book::VirtualBookState;

pub const COMPACT_WIDTH_BREAKPOINT: f32 = 640.0;
pub const MIN_PINCH_ZOOM: f32 = 0.5;
pub const MAX_PINCH_ZOOM: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewportClass {
    Compact,
    #[default]
    Desktop,
}

impl ViewportClass {
    pub fn from_width(width: f32) -> Self {
        if width > 0.0 && width < COMPACT_WIDTH_BREAKPOINT {
            Self::Compact
        } else {
            Self::Desktop
        }
    }

    pub fn from_screen(ctx: &egui::Context) -> Self {
        let size = ctx.screen_rect().size();
        if ctx.os() == egui::os::OperatingSystem::Android || (size.x < 960. && size.y < 500.) {
            Self::Compact
        } else {
            Self::from_width(size.x)
        }
    }

    pub fn is_compact(self) -> bool {
        self == Self::Compact
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SafeInsets {
    pub top: f32,
    pub bottom: f32,
}

impl SafeInsets {
    pub fn from_values(top: Option<&str>, bottom: Option<&str>) -> Self {
        let parse = |raw: Option<&str>| {
            raw.and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map_or(0.0, |v| v.clamp(0.0, 160.0))
        };
        Self {
            top: parse(top),
            bottom: parse(bottom),
        }
    }

    pub fn from_env() -> Self {
        let top = std::env::var("OMNIBOOK_INSET_TOP_DP").ok();
        let bottom = std::env::var("OMNIBOOK_INSET_BOTTOM_DP").ok();
        Self::from_values(top.as_deref(), bottom.as_deref())
    }

    pub fn top_margin_i8(self, base: i8) -> i8 {
        let sum = f32::from(base) + self.top;
        sum.clamp(0.0, 120.0).round() as i8
    }

    pub fn bottom_margin_i8(self, base: i8) -> i8 {
        let sum = f32::from(base) + self.bottom;
        sum.clamp(0.0, 120.0).round() as i8
    }
}

pub fn default_reader_view_mode(viewport: ViewportClass, book: &Book) -> ViewMode {
    if !viewport.is_compact() {
        return ViewMode::VirtualBook;
    }
    if VirtualBookState::uses_visual_spreads(book) {
        ViewMode::VisualPages
    } else {
        ViewMode::ReflowText
    }
}

pub fn visual_page_display_size(
    img_w: u32,
    img_h: u32,
    avail_w: f32,
    zoom: f32,
    fit_width: bool,
) -> Vec2 {
    let w = img_w.max(1) as f32;
    let h = img_h.max(1) as f32;
    let clamped_zoom = zoom.clamp(MIN_PINCH_ZOOM, MAX_PINCH_ZOOM);
    let scale = if fit_width {
        (avail_w.max(120.0) / w) * clamped_zoom
    } else {
        clamped_zoom
    };
    egui::vec2(w * scale, h * scale)
}

pub fn apply_pinch_zoom(current_zoom: f32, zoom_delta: f32) -> f32 {
    if !zoom_delta.is_finite() || zoom_delta <= 0.0 {
        return current_zoom.clamp(MIN_PINCH_ZOOM, MAX_PINCH_ZOOM);
    }
    (current_zoom * zoom_delta).clamp(MIN_PINCH_ZOOM, MAX_PINCH_ZOOM)
}

pub fn home_content_max_width(available_width: f32) -> f32 {
    if available_width < COMPACT_WIDTH_BREAKPOINT {
        (available_width - 16.0).max(240.0)
    } else {
        1040.0_f32.min(available_width - 36.0).max(360.0)
    }
}

pub fn shelf_columns(available_width: f32) -> usize {
    if available_width < 300.0 {
        1
    } else if available_width < COMPACT_WIDTH_BREAKPOINT {
        2
    } else {
        ((available_width - 24.0) / 196.0).floor().clamp(2.0, 5.0) as usize
    }
}

pub fn render_mobile_top_spacer(ctx: &egui::Context, pal: ThemePalette, top_inset: f32) {
    if top_inset <= 0.5 {
        return;
    }
    egui::TopBottomPanel::top("omnibook_mobile_safe_top")
        .exact_height(top_inset)
        .frame(egui::Frame::NONE.fill(pal.bg))
        .show(ctx, |_| {});
}

const MOBILE_NAV_ITEMS: [(HomeSection, &str); 5] = [
    (HomeSection::Library, "Biblioteca"),
    (HomeSection::Collections, "Colecciones"),
    (HomeSection::Bookmarks, "Marcadores"),
    (HomeSection::Notes, "Notas"),
    (HomeSection::Settings, "Ajustes"),
];

pub fn render_mobile_bottom_nav(
    ctx: &egui::Context,
    pal: ThemePalette,
    insets: SafeInsets,
    section: &mut HomeSection,
    active_collection: &mut Option<String>,
) {
    egui::TopBottomPanel::bottom("omnibook_mobile_nav")
        .frame(
            egui::Frame::new()
                .fill(pal.surface)
                .inner_margin(egui::Margin {
                    left: 4,
                    right: 4,
                    top: 2,
                    bottom: insets.bottom_margin_i8(2),
                }),
        )
        .show(ctx, |ui| {
            let width = ui.available_width();
            let label_size = if width < 340. { 11.5 } else { 12.5 };
            let spare = (width - 304.).max(0.) / 5.;
            ui.painter().hline(
                0.0..=ctx.screen_rect().right(),
                ui.min_rect().top() - 2.,
                Stroke::new(1_f32, pal.border),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                for ((dest, label), base) in
                    MOBILE_NAV_ITEMS.into_iter().zip([64., 72., 72., 48., 48.])
                {
                    let selected = *section == dest
                        || (*section == HomeSection::Stats && dest == HomeSection::Settings);
                    let w = if width >= 500. {
                        width / 5.
                    } else {
                        (base + spare) * (width / 304.).min(1.)
                    };
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(w, 60.), egui::Sense::click());
                    resp.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            selected,
                            label,
                        )
                    });
                    let c = egui::pos2(r.center().x, r.top() + 19.);
                    let p = ui.painter();
                    if selected || resp.hovered() || resp.has_focus() {
                        let tile = egui::Rect::from_center_size(c, egui::vec2(44., 29.));
                        p.rect_filled(
                            tile,
                            15.,
                            if selected {
                                pal.accent_soft
                            } else {
                                pal.panel_bg
                            },
                        );
                    }
                    super::home_sidebar::draw_nav_icon(
                        p,
                        egui::Rect::from_center_size(c, Vec2::splat(16.)),
                        dest,
                        if selected { pal.accent } else { pal.muted },
                    );
                    p.text(
                        egui::pos2(c.x, r.bottom() - 8.),
                        egui::Align2::CENTER_BOTTOM,
                        label,
                        egui::FontId::proportional(label_size),
                        if selected { pal.text } else { pal.muted },
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        *section = dest;
                        if dest == HomeSection::Library {
                            *active_collection = None;
                        }
                    }
                }
            });
        });
}

pub fn render_visual_page_bar(
    ui: &mut Ui,
    pal: ThemePalette,
    pg_idx: usize,
    total: usize,
    zoom: f32,
    compact: bool,
) -> (Option<usize>, Option<f32>) {
    let mut go_page = None;
    if compact {
        return super::reader_controls::visual_controls(ui, pal, pg_idx, total, zoom);
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(pg_idx > 0, egui::Button::new("« Anterior"))
            .clicked()
        {
            go_page = Some(pg_idx - 1);
        }
        ui.label(RichText::new(format!("Página {} / {}", pg_idx + 1, total)).strong());
        if ui
            .add_enabled(pg_idx + 1 < total, egui::Button::new("Siguiente »"))
            .clicked()
        {
            go_page = Some(pg_idx + 1);
        }
        if total > 1 {
            let mut page_num = pg_idx + 1;
            if ui
                .add(egui::Slider::new(&mut page_num, 1..=total).show_value(false))
                .changed()
            {
                go_page = Some(page_num - 1);
            }
        }
    });
    (go_page, None)
}

pub enum VisualTouchGesture {
    GoPage(usize),
    SetZoom(f32),
    ToggleFocus,
}

pub fn handle_visual_touch_gestures(
    ui: &Ui,
    resp: &egui::Response,
    pg_idx: usize,
    total: usize,
    zoom: f32,
    compact: bool,
) -> Option<VisualTouchGesture> {
    if let Some(mt) = ui.ctx().input(|i| i.multi_touch()) {
        if (mt.zoom_delta - 1.0).abs() > 0.002 {
            return Some(VisualTouchGesture::SetZoom(apply_pinch_zoom(
                zoom,
                mt.zoom_delta,
            )));
        }
    }
    if compact && resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let rel_x = (pos.x - resp.rect.left()) / resp.rect.width().max(1.0);
            if zoom <= 1.05 && rel_x < 0.22 && pg_idx > 0 {
                return Some(VisualTouchGesture::GoPage(pg_idx - 1));
            } else if zoom <= 1.05 && rel_x > 0.78 && pg_idx + 1 < total {
                return Some(VisualTouchGesture::GoPage(pg_idx + 1));
            }
            return Some(VisualTouchGesture::ToggleFocus);
        }
    }
    None
}

pub fn render_compact_reader_nav(ui: &mut Ui, pal: ThemePalette) -> (bool, bool) {
    let back = ui
        .add_sized([48., 48.], egui::Button::new(""))
        .on_hover_text("Volver a la biblioteca");
    back.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Volver a la biblioteca")
    });
    let c = back.rect.center();
    let ink = Stroke::new(2_f32, pal.text);
    let tip = c - egui::vec2(9., 0.);
    ui.painter()
        .line_segment([tip, c + egui::vec2(9., 0.)], ink);
    for dy in [-7., 7.] {
        ui.painter()
            .line_segment([tip, tip + egui::vec2(7., dy)], ink);
    }
    let back = back.clicked();
    let toc = ui.button("Índice").clicked();
    (back, toc)
}

pub enum CompactMenuAction {
    ToggleBookmark,
    ToggleSearch,
    NewNote,
}

pub fn render_desktop_reader_actions(
    ui: &mut Ui,
    search_open: bool,
    bookmarked: bool,
) -> Option<CompactMenuAction> {
    let mut act = None;
    if ui
        .selectable_label(search_open, "Buscar")
        .on_hover_text("Buscar en el libro (Ctrl+F)")
        .clicked()
    {
        act = Some(CompactMenuAction::ToggleSearch);
    }
    if ui
        .button("Notas")
        .on_hover_text("Nueva nota de estudio (Ctrl+N)")
        .clicked()
    {
        act = Some(CompactMenuAction::NewNote);
    }
    let star = if bookmarked { "★" } else { "☆" };
    if ui
        .selectable_label(bookmarked, RichText::new(star).size(19.))
        .on_hover_text("Marcador (Ctrl+B)")
        .clicked()
    {
        act = Some(CompactMenuAction::ToggleBookmark);
    }
    ui.separator();
    act
}

pub fn render_theme_combo(ui: &mut Ui, theme: &mut crate::library::ReaderTheme) -> bool {
    let prev = *theme;
    egui::ComboBox::from_id_salt("theme_select")
        .selected_text(crate::ui::theme::theme_label(prev))
        .show_ui(ui, |ui| {
            for t in crate::ui::theme::ALL_THEMES {
                ui.selectable_value(theme, t, crate::ui::theme::theme_label(t));
            }
        });
    *theme != prev
}

pub fn visual_render_dpi(zoom: f32) -> u16 {
    if zoom <= 1.25 {
        144
    } else if zoom <= 2.0 {
        216
    } else {
        288
    }
}

pub(crate) fn upload_rgba_texture(
    ctx: &egui::Context,
    name: &str,
    img: &crate::model::PageImage,
) -> Option<(egui::TextureHandle, [u32; 2])> {
    if img.width == 0 || img.height == 0 {
        return None;
    }
    let expected = (img.width as usize)
        .checked_mul(img.height as usize)?
        .checked_mul(4)?;
    if img.rgba.len() != expected {
        return None;
    }
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, img.height as usize],
        &img.rgba,
    );
    let texture = ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR);
    Some((texture, [img.width, img.height]))
}
