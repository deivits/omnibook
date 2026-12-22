use egui::{Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2};

use crate::ui::bookshelf_3d::ShelfAction;
use crate::ui::theme::{serif_font, ThemePalette};

/// Verbatim opening verses of Jorge Luis Borges, *Un lector* (*Elogio de la sombra*, 1969).
pub const SIDEBAR_QUOTE_TEXT: &str =
    "“Que otros se jacten de las\npáginas que han escrito;\na mí me enorgullecen\nlas que he leído.”";
pub const SIDEBAR_QUOTE_AUTHOR: &str = "— Jorge Luis Borges";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HomeSection {
    #[default]
    Library,
    Collections,
    Bookmarks,
    Notes,
    Stats,
    Settings,
}

impl HomeSection {
    pub const ALL: [Self; 6] = [
        Self::Library,
        Self::Collections,
        Self::Bookmarks,
        Self::Notes,
        Self::Stats,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Library => "Biblioteca",
            Self::Collections => "Colecciones",
            Self::Bookmarks => "Marcadores",
            Self::Notes => "Notas",
            Self::Stats => "Estadísticas",
            Self::Settings => "Configuración",
        }
    }
}

pub fn render_home_sidebar(
    ctx: &egui::Context,
    pal: ThemePalette,
    section: &mut HomeSection,
    active_collection: &mut Option<String>,
    action: &mut Option<ShelfAction>,
) {
    egui::SidePanel::left("omnibook_home_nav")
        .resizable(false)
        .exact_width(210.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(pal.panel_bg)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .inner_margin(egui::Margin::symmetric(15, 8)),
        )
        .show(ctx, |ui| {
            if brand_button(ui, pal).clicked() {
                *section = HomeSection::Library;
                *active_collection = None;
            }
            ui.add_space(20.0);

            for item in HomeSection::ALL {
                let selected = *section == item;
                let fill = if selected {
                    pal.accent_soft
                } else {
                    Color32::TRANSPARENT
                };
                let text_col = if selected { pal.text } else { pal.muted };
                let icon_col = if selected { pal.accent } else { pal.muted };
                let btn = egui::Frame::new()
                    .fill(fill)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            paint_nav_icon(ui, item, icon_col);
                            ui.add_space(6.0);
                            ui.label(RichText::new(item.label()).size(13.5).color(text_col));
                        });
                    })
                    .response
                    .interact(Sense::click());
                if btn.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if btn.clicked() {
                    *section = item;
                    if item == HomeSection::Library {
                        *active_collection = None;
                    }
                }
                ui.add_space(3.0);
            }

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);
            if ui
                .add_sized(
                    [ui.available_width(), 30.0],
                    egui::Button::new(RichText::new("+ Cargar libros").size(12.5)),
                )
                .clicked()
            {
                *action = Some(ShelfAction::LoadBooks);
            }
            ui.add_space(4.0);
            if ui
                .add_sized(
                    [ui.available_width(), 30.0],
                    egui::Button::new(RichText::new("+ Importar carpeta").size(12.5)),
                )
                .clicked()
            {
                *action = Some(ShelfAction::LoadFolder);
            }

            if ui.available_height() < 122. {
                return;
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(SIDEBAR_QUOTE_AUTHOR)
                        .size(10.5)
                        .color(pal.muted),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(SIDEBAR_QUOTE_TEXT)
                        .font(serif_font(11.5))
                        .italics()
                        .color(pal.muted),
                );
                ui.add_space(8.0);
                paint_diamond_rule(ui, 130.0, pal.border, pal.accent);
            });
        });
}

pub fn paint_diamond_rule(ui: &mut Ui, width: f32, line_col: Color32, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 12.0), Sense::hover());
    let p = ui.painter();
    let (cx, cy) = (rect.center().x, rect.center().y);
    p.line_segment(
        [Pos2::new(rect.left(), cy), Pos2::new(cx - 8.0, cy)],
        Stroke::new(1.0_f32, line_col),
    );
    p.line_segment(
        [Pos2::new(cx + 8.0, cy), Pos2::new(rect.right(), cy)],
        Stroke::new(1.0_f32, line_col),
    );
    let d = 3.5;
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(cx, cy - d),
            Pos2::new(cx + d, cy),
            Pos2::new(cx, cy + d),
            Pos2::new(cx - d, cy),
        ],
        accent,
        Stroke::NONE,
    ));
}

pub fn paint_search_icon(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(15.0, 15.0), Sense::hover());
    let p = ui.painter();
    let at = |x, y| rect.left_top() + Vec2::new(x, y);
    p.circle_stroke(at(6.25, 6.25), 4.8, Stroke::new(1.45_f32, color));
    p.add(Shape::convex_polygon(
        vec![at(9.0, 10.4), at(10.4, 9.0), at(14.0, 12.6), at(12.6, 14.0)],
        color,
        Stroke::NONE,
    ));
    p.circle_filled(at(13.3, 13.3), 1.0, color);
}

fn paint_nav_icon(ui: &mut Ui, section: HomeSection, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
    draw_nav_icon(ui.painter(), rect, section, color);
}

pub(super) fn draw_nav_icon(p: &egui::Painter, rect: Rect, section: HomeSection, color: Color32) {
    let at = |x, y| rect.left_top() + Vec2::new(x, y);
    let stroke = Stroke::new(1.4_f32, color);
    match section {
        HomeSection::Library => {
            p.rect_filled(Rect::from_min_max(at(1.0, 2.5), at(4.0, 14.5)), 1.0, color);
            p.rect_stroke(
                Rect::from_min_max(at(5.5, 1.5), at(9.0, 14.5)),
                1.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            p.add(Shape::convex_polygon(
                vec![at(9.7, 4.0), at(12.4, 3.3), at(15.2, 13.8), at(12.5, 14.5)],
                color,
                Stroke::NONE,
            ));
        }
        HomeSection::Collections => {
            for (x, y) in [(1.0, 1.0), (9.0, 1.0), (1.0, 9.0), (9.0, 9.0)] {
                let tile = Rect::from_min_size(at(x, y), Vec2::splat(6.0));
                if x == y {
                    p.rect_filled(tile, 2.0, color);
                } else {
                    p.rect_stroke(tile, 2.0, stroke, egui::StrokeKind::Inside);
                }
            }
        }
        HomeSection::Bookmarks => {
            p.add(Shape::closed_line(
                vec![
                    at(3.5, 14.5),
                    at(3.5, 1.5),
                    at(12.5, 1.5),
                    at(12.5, 14.5),
                    at(8.0, 11.0),
                ],
                stroke,
            ));
            p.circle_filled(at(8.0, 5.5), 1.5, color);
        }
        HomeSection::Notes => {
            p.add(Shape::line(
                vec![
                    at(7.5, 14.0),
                    at(2.0, 14.0),
                    at(2.0, 2.0),
                    at(11.0, 2.0),
                    at(11.0, 4.0),
                ],
                stroke,
            ));
            p.line_segment([at(4.8, 5.4), at(8.0, 5.4)], stroke);
            p.add(Shape::convex_polygon(
                vec![
                    at(6.0, 11.5),
                    at(6.6, 8.8),
                    at(13.0, 2.4),
                    at(15.1, 4.5),
                    at(8.7, 10.9),
                ],
                color,
                Stroke::NONE,
            ));
        }
        HomeSection::Stats => {
            for (x, top) in [(1.0, 9.0), (6.25, 5.5), (11.5, 1.5)] {
                p.rect_filled(
                    Rect::from_min_max(at(x, top), at(x + 3.5, 14.5)),
                    1.5,
                    color,
                );
            }
        }
        HomeSection::Settings => {
            for (x, y) in [(5.0, 3.0), (11.0, 8.0), (5.0, 13.0)] {
                p.line_segment([at(1.5, y), at(14.5, y)], stroke);
                p.circle_filled(at(x, y), 1.9, color);
            }
        }
    }
}

pub(crate) const BRAND_HEIGHT: f32 = 36.0;

pub(crate) fn brand_button(ui: &mut Ui, pal: ThemePalette) -> egui::Response {
    let name =
        ui.painter()
            .layout_no_wrap("OmniBook".into(), egui::FontId::monospace(20.0), pal.text);
    let size = Vec2::new(36.0 + name.size().x, BRAND_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            "OmniBook · Biblioteca",
        )
    });
    let p = ui.painter();
    if response.hovered() || response.has_focus() {
        p.rect_filled(rect.expand2(Vec2::new(6., 0.)), 7., pal.accent_soft);
    }
    p.galley(
        rect.right_center() - Vec2::new(name.size().x, name.size().y / 2.),
        name,
        pal.text,
    );

    draw_emblem(p, rect.left_center(), pal);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn draw_emblem(p: &egui::Painter, left: Pos2, pal: ThemePalette) {
    let at = |x, y| left + Vec2::new(12. + x, y);
    let stroke = Stroke::new(1.5_f32, pal.text);
    p.add(Shape::closed_line(
        vec![
            at(-11., 10.),
            at(-11., -9.),
            at(-4., -11.),
            at(0., -10.),
            at(4., -11.),
            at(11., -9.),
            at(11., 10.),
        ],
        stroke,
    ));
    for side in [-1., 1.] {
        let page = |x: f32, y| at(side * x, y);
        p.add(Shape::closed_line(
            vec![page(2., -7.), page(7., -6.), page(7., 2.), page(2., 2.)],
            stroke,
        ));
        p.line_segment([page(1., 6.), page(8., 5.)], stroke);
        p.rect_filled(
            Rect::from_center_size(page(4.5, 2.), Vec2::new(5., 1.5)),
            0.,
            pal.accent,
        );
    }
    p.add(Shape::convex_polygon(
        vec![at(0., -11.), at(2., -8.), at(0., -5.), at(-2., -8.)],
        pal.accent,
        Stroke::NONE,
    ));
}
