use super::*;
const STORIES: &str = include_str!("../../features/experiencia_lectura.feature");

#[test]
fn pagina_invalida_y_correccion() {
    for row in examples(STORIES, "ancho de página,alto de página,número incorrecto") {
        let mut s = Screen::reader(
            row[0].parse().unwrap(),
            row[1].parse().unwrap(),
            ViewMode::VisualPages,
        );
        s.tap("Índice");
        s.tap("1");
        s.draw(vec![Event::Text(row[2].into())]);
        s.rest();
        s.tap("Ir");
        assert_eq!(s.app.page_index, 0);
        s.bounds("Elegí una página del 1 al 3.");
        let ir = s.bounds("Ir");
        let entry = s.bounds(row[2]);
        for label in [ir, entry] {
            assert!(
                s.fills.iter().any(|(r, _)| r.contains_rect(label)
                    && (47.5..=55.).contains(&r.height())
                    && r.width() >= 48.),
                "Área táctil insuficiente en {label:?}"
            );
        }
        s.tap_at(entry.right_center() + vec2(6., 0.));
        for _ in row[2].chars() {
            for pressed in [true, false] {
                s.draw(vec![Event::Key {
                    key: egui::Key::Backspace,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                }]);
            }
        }
        s.draw(vec![Event::Text("3".into())]);
        s.rest();
        assert!(!s.visible("Elegí una página del 1 al 3."));
        s.tap("Ir");
        s.bounds("3 de 3");
        assert_eq!(s.app.page_index, 2);
        assert!(!s.app.sidebar_open);
    }
}

#[test]
fn formato_sin_duplicar() {
    for row in examples(STORIES, "tipo") {
        let mut s = Screen::reader(320., 680., ViewMode::VisualPages);
        s.app.book.as_mut().unwrap().format = BookFormat::Pdf;
        s.tap("Índice");
        assert_eq!(
            s.labels
                .iter()
                .filter(|(l, _, _)| l.trim_start_matches('.') == row[0])
                .count(),
            1
        );
    }
}

#[test]
fn escala_relativa_al_ancho_visible() {
    for row in examples(STORIES, "píxeles") {
        let mut s = Screen::reader(320., 640., ViewMode::VisualPages);
        let w: u32 = row[0].parse().unwrap();
        s.app.book.as_mut().unwrap().visual_pages[1].source =
            VisualPageSource::InMemory(PageImage {
                width: w,
                height: w * 3 / 2,
                rgba: vec![255; (w * w * 6) as usize],
            });
        s.app.page_cache.clear_pages();
        s.tap("Siguiente");
        s.wait_for(|s| !s.images.is_empty() && !s.app.page_cache.has_pending_renders());
        s.rest();
        let before = s.images[0];
        assert!((290.0..=305.).contains(&before.width()), "{before:?}");
        s.tap("Vista");
        s.tap("+");
        s.tap("Cerrar");
        s.bounds("115%");
        s.wait_for(|s| !s.images.is_empty());
        let after = s.images[0];
        assert!(
            (after.width() - before.width() * 1.15).abs() < 1.,
            "Escala inesperada {before:?} -> {after:?}"
        );
        assert!(after.left() >= 4., "Se perdió el borde izquierdo {after:?}");
        s.tap("115%");
        s.wait_for(|s| !s.images.is_empty());
        assert!((s.images[0].width() - before.width()).abs() < 1.);
        assert_eq!(s.app.page_index, 1);
    }
}
