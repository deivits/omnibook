use super::*;
use omnibook::ui::theme::palette;
const LIBRARY: &str = include_str!("../../features/experiencia_biblioteca.feature");
const READING: &str = include_str!("../../features/experiencia_lectura.feature");
const DESKTOP: &str = include_str!("../../features/experiencia_escritorio.feature");

fn started_book(s: &mut Screen, title: &str) {
    let path = s._storage.0.join("Faro.txt");
    std::fs::write(&path, "El tren cruzó la última vía.").unwrap();
    s.app.library.record_open(&path, title, "txt");
    let first = &mut s.app.library.recent[0];
    first.page_index = 4;
    first.total_pages = 25;
    first.author = Some("Vera Luna".into());
    s.rest();
}

#[test]
fn opciones_del_libro_sin_borrar() {
    for row in examples(LIBRARY, "libro con título largo") {
        let mut s = Screen::new(320., 640.);
        started_book(&mut s, row[0]);
        s.tap("Más");
        assert!(s.bounds(row[0]).height() > 38.);
        s.bounds("Vera Luna · TXT · 20%");
        assert!(s.bounds("Quitar libro").top() > s.bounds("Abrir libro").bottom() + 12.);
        s.tap("Abrir libro");
        s.wait_for(|s| s.app.book.is_some());
        assert_eq!(s.app.screen, AppScreen::Reader);
        assert_eq!(s.app.library.recent.len(), 1);
    }
}

#[test]
fn continuar_junto_al_progreso() {
    for row in examples(LIBRARY, "ancho de ficha") {
        let mut s = Screen::new(row[0].parse().unwrap(), 390.);
        s.ctx.set_os(egui::os::OperatingSystem::Android);
        started_book(&mut s, "El faro");
        let label = s.bounds("Continuar");
        let accent = palette(s.app.library.theme).accent;
        let button = s
            .fills
            .iter()
            .find_map(|(r, c)| (*c == accent && r.contains_rect(label)).then_some(*r))
            .unwrap();
        assert!(
            (120.0..=200.).contains(&button.width()),
            "Botón demasiado ancho {button:?}"
        );
        assert!(s.bounds("20%").right() < button.left());
        assert!(button.right() < s.bounds("Más").left());
    }
}

#[test]
fn indicador_delgado_con_area_tactil_amplia() {
    for row in examples(LIBRARY, "ancho del ajuste") {
        let mut s = Screen::new(row[0].parse().unwrap(), 700.);
        s.rest();
        s.tap("Ajustes");
        let y = s.bounds("17 pt").center().y;
        let track = s
            .fills
            .iter()
            .map(|(r, _)| *r)
            .find(|r| {
                r.width() > 60. && (r.height() - 5.).abs() < 0.5 && (r.center().y - y).abs() < 2.
            })
            .unwrap();
        assert!(
            s.fills
                .iter()
                .any(|(r, _)| r.height() > 30. && r.width() <= 14. && r.intersects(track)),
            "Falta el indicador fino en {track:?}"
        );
        s.tap_at(track.center() + vec2(0., -18.));
        assert!(s.app.library.font_size > 19.);
    }
}

#[test]
fn porcentaje_fuera_del_titulo() {
    for row in examples(DESKTOP, "libro de la estantería") {
        let mut s = Screen::new(1240., 820.);
        started_book(&mut s, row[0]);
        let ribbon = s.bounds("20%");
        let title = s.bounds(row[0]);
        assert!(
            !ribbon.expand(4.).intersects(title),
            "El avance {ribbon:?} tapa {title:?}"
        );
    }
}

#[test]
fn tapa_vertical_en_horizontal() {
    for row in examples(READING, "ancho de portada,alto de portada") {
        let mut s = Screen::reader(
            row[0].parse().unwrap(),
            row[1].parse().unwrap(),
            ViewMode::VirtualBook,
        );
        s.app.book.as_mut().unwrap().visual_pages.clear();
        s.rest();
        let check = |s: &Screen| {
            let (_, _, clip) = s
                .labels
                .iter()
                .find(|(name, r, _)| name == "El faro" && r.top() > 90.)
                .expect("Falta la tapa");
            assert!(
                (0.62..=0.82).contains(&(clip.width() / clip.height())),
                "Tapa deformada {clip:?}"
            );
        };
        check(&s);
        s.tap("Siguiente");
        s.wait_for(|s| !s.app.virtual_book.flip.is_active());
        s.bounds("La orilla");
        assert_eq!(s.app.page_index, 1);
        s.tap("Anterior");
        s.wait_for(|s| !s.app.virtual_book.flip.is_active());
        check(&s);
    }
}
