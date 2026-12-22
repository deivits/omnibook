use super::*;
use omnibook::ui::home_sidebar::{SIDEBAR_QUOTE_AUTHOR, SIDEBAR_QUOTE_TEXT};
const STORIES: &str = include_str!("../../features/experiencia_escritorio.feature");

#[test]
fn inicio_sin_solapamientos() {
    for row in examples(STORIES, "ancho,alto") {
        let mut s = Screen::new(row[0].parse().unwrap(), row[1].parse().unwrap());
        s.rest();
        let button = s.bounds("+ Importar carpeta");
        if s.size.y >= 800. {
            s.bounds(SIDEBAR_QUOTE_AUTHOR);
            s.bounds(SIDEBAR_QUOTE_TEXT);
        }
        for text in [SIDEBAR_QUOTE_TEXT, SIDEBAR_QUOTE_AUTHOR] {
            assert!(
                !s.visible(text) || s.bounds(text).top() >= button.bottom() + 12.,
                "La cita pisa Importar carpeta"
            );
        }
        assert!(!s.visible("Importar una carpeta"));
        let title = s.bounds("Tu primer libro");
        let import = s.bounds("Importar libros");
        assert!((title.center().x - import.center().x).abs() < 1.);
        assert!(import.top() > title.bottom());
    }
}

#[test]
fn restablecer_busqueda_desde_el_mensaje() {
    for row in examples(STORIES, "búsqueda sin resultados") {
        let mut s = Screen::new(760., 520.);
        s.app.library.record_open(
            std::path::Path::new("/pruebas/El faro.txt"),
            "El faro",
            "txt",
        );
        s.rest();
        s.tap("Buscar en tu biblioteca...");
        s.draw(vec![Event::Text(row[0].into())]);
        s.rest();
        s.bounds("Sin resultados");
        s.tap("Borrar búsqueda");
        s.bounds("Buscar en tu biblioteca...");
        assert!(s.visible("Tu Biblioteca"));
    }
}

#[test]
fn muestra_de_lectura_en_configuracion() {
    let mut previous_height = 0.;
    for row in examples(STORIES, "puntos") {
        let mut s = Screen::new(760., 520.);
        s.app.library.font_size = row[0].parse().unwrap();
        s.rest();
        s.tap("Configuración");
        for label in [
            "Papel",
            "Obsidiana",
            "Bosque",
            "Sepia",
            "20 formatos compatibles",
        ] {
            s.bounds(label);
        }
        let preview = s.bounds("Un capítulo más.");
        assert!(preview.height() > previous_height + 10.);
        assert!(
            preview.left() > s.bounds("Tamaño de letra").right()
                || preview.top() > s.bounds("Tamaño de letra").bottom()
        );
        previous_height = preview.height();
    }
}
