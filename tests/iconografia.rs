use egui::{pos2, vec2, Color32, Rect, Shape};
use omnibook::ui::home_sidebar::{paint_search_icon, render_home_sidebar, HomeSection};
use omnibook::ui::theme::{apply_theme, install_editorial_fonts, palette, ALL_THEMES};

fn solid_bounds(shape: &Shape, ink: Color32) -> Option<Rect> {
    match shape {
        Shape::Path(path) if path.fill == ink => Some(Rect::from_points(&path.points)),
        Shape::Rect(rect) if rect.fill == ink => Some(rect.rect),
        Shape::Circle(circle) if circle.fill == ink => Some(circle.visual_bounding_rect()),
        _ => None,
    }
}

#[test]
fn reconocer_el_menu_en_todos_los_temas() {
    let sections: Vec<_> = include_str!("../features/iconografia.feature")
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix('|')?
                .strip_suffix('|')
                .map(str::trim)
        })
        .collect();
    assert_eq!(sections, HomeSection::ALL.map(HomeSection::label));
    let ctx = egui::Context::default();
    install_editorial_fonts(&ctx);
    for theme in ALL_THEMES {
        apply_theme(&ctx, theme);
        let pal = palette(theme);
        let mut section = HomeSection::Library;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(900., 760.))),
                ..Default::default()
            },
            |ctx| {
                render_home_sidebar(ctx, pal, &mut section, &mut None, &mut None);
                egui::CentralPanel::default().show(ctx, |ui| paint_search_icon(ui, pal.muted));
            },
        );
        let shapes = || output.shapes.iter().map(|item| &item.shape);
        let label = |name: &str| {
            shapes()
                .find_map(|s| match s {
                    Shape::Text(text) if text.galley.text() == name => {
                        Some(Rect::from_min_size(text.pos, text.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Falta {name}"))
        };
        let ink_in = |zone: Rect, ink| {
            shapes()
                .filter_map(|s| solid_bounds(s, ink))
                .filter(|r| zone.contains_rect(*r))
                .collect::<Vec<_>>()
        };
        let brand = label("OmniBook");
        let y = brand.center().y;
        let cx = brand.left() - ctx.style().spacing.item_spacing.x - 4. - 12.;
        let logo = ink_in(
            Rect::from_center_size(pos2(cx, y), vec2(26., 24.)),
            pal.accent,
        );
        assert!(
            logo.iter()
                .any(|r| r.center().y < y - 3. && (r.center().x - cx).abs() < 2.),
            "{theme:?}: falta la estrella sobre el libro"
        );
        for x in [cx - 6., cx + 6.] {
            assert!(
                logo.iter().any(|r| r.contains(pos2(x, y + 2.))),
                "{theme:?}: falta una página"
            );
        }
        for name in &sections {
            let row = label(name);
            let center = row.left_center() - vec2(ctx.style().spacing.item_spacing.x + 6. + 8., 0.);
            let ink = if *name == "Biblioteca" {
                pal.accent
            } else {
                pal.muted
            };
            let icon = ink_in(Rect::from_center_size(center, vec2(18., 20.)), ink);
            assert!(
                !icon.is_empty(),
                "{theme:?}: falta detalle sólido en {name}"
            );
        }
        let search = ink_in(
            Rect::from_min_max(pos2(210., 0.), pos2(270., 40.)),
            pal.muted,
        );
        assert!(
            search.iter().any(|r| r.width() >= 3. && r.height() >= 3.),
            "Falta el mango de la lupa"
        );
    }
}
