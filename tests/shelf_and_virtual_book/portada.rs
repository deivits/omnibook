use super::fixtures::{build_zip, make_fb2, TempWorkDir};
use egui::{pos2, vec2, Rect, Shape};
use omnibook::{
    formats::open_book,
    library::ReaderTheme,
    model::Book,
    ui::{
        book_cover_art::{book_binding_style, GeometricMotif},
        page_cache::PageTextureCache,
        page_flip::FlipDirection,
        theme::{install_editorial_fonts, palette},
        virtual_book::{render_virtual_book, VirtualBookState},
        SearchState,
    },
};

fn render(book: &Book, state: &mut VirtualBookState) -> Vec<Shape> {
    let ctx = egui::Context::default();
    install_editorial_fonts(&ctx);
    let mut cache = PageTextureCache::new();
    let theme = ReaderTheme::Botanical;
    ctx.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1240., 820.))),
            ..Default::default()
        },
        |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_virtual_book(
                    ui,
                    ctx,
                    &mut cache,
                    palette(theme),
                    theme,
                    book,
                    17.,
                    &SearchState::default(),
                    state,
                    true,
                );
            });
        },
    )
    .shapes
    .into_iter()
    .map(|s| s.shape)
    .collect()
}

fn text(shapes: &[Shape]) -> String {
    shapes
        .iter()
        .filter_map(|s| {
            if let Shape::Text(t) = s {
                Some(t.galley.text())
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn tapa_geometrica_y_primera_pagina() {
    let work = TempWorkDir::new("portadas");
    let titles: Vec<_> = include_str!("../../features/portada.feature")
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix('|')?
                .strip_suffix('|')
                .map(str::trim)
        })
        .skip(1)
        .collect();
    assert_eq!(titles.len(), 2);
    for title in titles {
        let path = work.write(&format!("{title}.txt"), "Primera frase intacta.".as_bytes());
        let book = open_book(&path).unwrap();
        let mut state = VirtualBookState::new();
        let cover = render(&book, &mut state);
        assert!(!text(&cover).contains("Primera frase"), "{}", text(&cover));
        let style = book_binding_style(&path.to_string_lossy());
        let face = cover
            .iter()
            .find_map(|s| match s {
                Shape::Path(p) if p.fill == style.cover_bg => Some(Rect::from_points(&p.points)),
                _ => None,
            })
            .expect("fondo de la tapa");
        assert!(face.width() > 300.);
        let heading = cover
            .iter()
            .find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == title => Some(t),
                _ => None,
            })
            .expect("título del libro");
        let bounds = heading.galley.rect.translate(heading.pos.to_vec2());
        assert!(face.contains_rect(bounds) && bounds.bottom() < face.center().y);
        assert!(heading.galley.job.sections[0].format.font_id.size >= 26.);
        assert!(
            cover.iter().any(|s| {
                let motif = match s {
                    Shape::LineSegment { stroke, .. } => stroke.color == style.motif_color,
                    Shape::Path(p) => {
                        p.fill == style.motif_color
                            || p.stroke.color == egui::epaint::ColorMode::Solid(style.motif_color)
                    }
                    Shape::Circle(c) => c.fill == style.motif_color,
                    _ => false,
                };
                motif && s.visual_bounding_rect().center().y > face.center().y
            }),
            "falta el motivo"
        );
        assert_eq!(state.current_total_spreads(&book), 2);
        assert_eq!(state.sync_to_chapter(0), Some(1));
        assert_eq!(state.spread_index, 1);
        assert!(text(&render(&book, &mut state)).contains("Primera frase intacta."));
        state.sync_to_page(0);
        assert_eq!(state.sync_to_block(0, 0), Some(1));
        assert_eq!(state.spread_index, 1);
    }
}

#[test]
fn imagen_incrustada_precede_al_texto() {
    let work = TempWorkDir::new("fb2_portada");
    let book = open_book(&work.write("libro.fb2", &make_fb2("INICIO_FB2"))).unwrap();
    let mut state = VirtualBookState::new();
    let cover = render(&book, &mut state);
    assert!(cover.iter().any(|s| matches!(
        s, Shape::Mesh(m)
            if m.texture_id != egui::TextureId::default() && m.calc_bounds().width() > 200.
    )));
    assert!(!text(&cover).contains("INICIO_FB2"));
    state.sync_to_page(1);
    assert!(text(&render(&book, &mut state)).contains("INICIO_FB2"));
}

#[test]
fn no_exponer_rutas_de_conversion() {
    let work = TempWorkDir::new("epub_convertido");
    let html = b"<html><head><title>/tmp/tmp.123/archivo.pdf</title></head><body><p>Inicio</p></body></html>";
    let epub = build_zip(&[("mimetype", b"application/epub+zip"), ("index.xhtml", html)]);
    let book = open_book(&work.write("Meditaciones.epub", &epub)).unwrap();
    assert_eq!(book.chapters[0].title, "Capítulo 1");
    assert!(book.full_plain_text().contains("Inicio"));
}

#[test]
fn los_anillos_de_la_tapa_son_circulares_y_se_mueven_con_ella() {
    let work = TempWorkDir::new("anillos");
    let mut book = open_book(&work.write("circulos.txt", b"Inicio")).unwrap();
    let path = (0..200)
        .map(|n| format!("tapa-{n}.txt"))
        .find(|s| book_binding_style(s).motif == GeometricMotif::DoubleRings)
        .unwrap();
    let style = book_binding_style(&path);
    book.source_path = path.into();
    let mut state = VirtualBookState::new();
    let rings = |shapes: Vec<Shape>| {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Path(p)
                    if p.stroke.color == egui::epaint::ColorMode::Solid(style.motif_color) =>
                {
                    Some(Rect::from_points(&p.points))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let closed = rings(render(&book, &mut state));
    assert_eq!(closed.len(), 2);
    for r in &closed {
        assert!((r.width() - r.height()).abs() < 1., "{r:?}");
    }
    state.flip.begin_drag(FlipDirection::Forward, 0.5);
    state.flip.update_drag(0.25, 0.5);
    let turning = rings(render(&book, &mut state));
    assert_eq!(turning.len(), 2);
    assert!(turning[0].width() < closed[0].width());
    state.flip.update_drag(0.9, 0.5);
    state.flip.release_drag(0.5);
    for _ in 0..10 {
        if !state.flip.is_active() {
            break;
        }
        render(&book, &mut state);
    }
    assert_eq!(state.current_location(&book), (1, 0));
    assert!(text(&render(&book, &mut state)).contains("Inicio"));
}
