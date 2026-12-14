use eframe::App;
use egui::{pos2, vec2, Event, Key, Rect, Shape};
use omnibook::{
    model::*,
    ui::{AppScreen, OmniBookApp},
};

#[test]
fn lectura_sin_distracciones() {
    std::env::set_var(
        "XDG_DATA_HOME",
        std::env::temp_dir().join(format!("omnibook-foco-{}", std::process::id())),
    );
    let ctx = egui::Context::default();
    let mut app = OmniBookApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    app.screen = AppScreen::Reader;
    app.book = Some(Book {
        source_path: "ejemplo.txt".into(),
        format: BookFormat::Txt,
        metadata: Default::default(),
        chapters: vec![Chapter {
            title: "Inicio".into(),
            page_index: None,
            blocks: vec![Block::Paragraph("Una historia".into())],
        }],
        visual_pages: vec![VisualPageRef {
            label: "Uno".into(),
            source: VisualPageSource::InMemory(PageImage {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            }),
        }],
        toc: vec![],
        preferred_view: ViewMode::ReflowText,
        warnings: vec![],
    });
    comprobar_barra(&ctx, &mut app);
    app.sidebar_open = true;
    app.status_info = Some("Aviso".into());
    let draw = |app: &mut OmniBookApp, key: Option<Key>| {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200., 800.),
            )),
            ..Default::default()
        };
        if let Some(key) = key {
            for pressed in [true, false] {
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                });
            }
        }
        ctx.run(input, |ctx| {
            app.update(ctx, &mut eframe::Frame::_new_kittest())
        })
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
    };
    for row in include_str!("../features/foco.feature")
        .lines()
        .filter(|l| l.trim().starts_with('|'))
        .skip(1)
    {
        let mut cells = row.split('|').skip(1).map(str::trim);
        app.view_mode = match cells.next().unwrap() {
            "Texto" => ViewMode::ReflowText,
            "Libro 3D" => ViewMode::VirtualBook,
            "Páginas" => ViewMode::VisualPages,
            _ => panic!(),
        };
        let nav = cells.next().unwrap();
        draw(&mut app, None);
        let normal = draw(&mut app, None);
        assert!(normal.contains(nav) && normal.contains("Aviso"), "{normal}");
        for exit in [Key::Escape, Key::F11] {
            let focused = draw(&mut app, Some(Key::F11));
            for label in [
                nav,
                "OmniBook",
                "Biblioteca",
                "Aviso",
                "Buscar",
                "Contenido",
            ] {
                assert!(!focused.contains(label), "{focused}");
            }
            if app.view_mode == ViewMode::ReflowText {
                assert!(focused.contains("Una historia"));
            }
            let restored = draw(&mut app, Some(exit));
            assert!(
                restored.contains(nav) && restored.contains("Aviso") && app.sidebar_open,
                "{restored}"
            );
        }
        for label in ["Biblioteca", "OmniBook", "Vista", "Buscar", "Foco", "F11"] {
            assert!(normal.contains(label), "{normal}");
        }
        assert!(!normal
            .lines()
            .any(|s| matches!(s, "Ir" | "Abrir" | "Ruta de archivo...")));
    }
}

fn comprobar_barra(ctx: &egui::Context, app: &mut OmniBookApp) {
    let widths: Vec<_> = include_str!("../features/barra.feature")
        .lines()
        .filter(|line| line.trim().starts_with('|'))
        .skip(1)
        .map(|line| line.trim().trim_matches('|').trim().parse::<f32>().unwrap())
        .collect();
    assert_eq!(widths, [1878., 1240., 760.]);
    for width in widths {
        let draw = |app: &mut OmniBookApp, events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                app.update(ctx, &mut eframe::Frame::_new_kittest())
            })
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Text(t) if t.pos.y < 55. => Some((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>()
        };
        app.screen = AppScreen::Reader;
        draw(app, vec![]);
        let bar = draw(app, vec![]);
        assert!(
            (bar["Vista"].center().y - bar["Notas"].center().y).abs() <= 1.,
            "Desnivel a {width}: {bar:?}"
        );
        assert!(
            bar.contains_key("OmniBook") && !bar.keys().any(|l| l.contains("Biblioteca")),
            "{bar:?}"
        );
        let logo = bar["OmniBook"];
        let title = bar["ejemplo"];
        if width >= 1240. {
            assert!((title.center().x - width / 2.).abs() <= 1., "{bar:?}");
        }
        let mut right = 0.;
        for item in [
            "OmniBook",
            "☰",
            "ejemplo",
            "Vista",
            "☆",
            "Notas",
            "Buscar",
            "Foco   F11",
        ] {
            let r = bar[item];
            assert!(
                (r.center().y - logo.center().y).abs() <= 1.
                    && r.left() > right
                    && r.right() < width,
                "{item} a {width}: {bar:?}"
            );
            right = r.right();
        }
        let pos = if width == 760. {
            logo.center()
        } else {
            pos2(logo.left() - 24., logo.center().y)
        };
        let click = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(app, vec![Event::PointerMoved(pos), click(true)]);
        draw(app, vec![click(false)]);
        assert_eq!(app.screen, AppScreen::Home);
        let home = draw(app, vec![Event::PointerGone]);
        assert_eq!(home["OmniBook"], logo);
    }
    app.screen = AppScreen::Reader;
}
