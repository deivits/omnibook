use super::*;
use omnibook::study::{NoteColor, StudyNote};
use omnibook::ui::theme::theme_label;
use std::path::Path;
const STORIES: &str = include_str!("../../features/experiencia_biblioteca.feature");
const BOOK: &str = "/ejemplos/Ensayos/El faro.epub";
const QUERY: &str = "Buscar por título, autor o formato";
const NOTE: &str = "Revisar el mapa azul.";

fn fill(s: &mut Screen) {
    s.app
        .library
        .record_open(Path::new("/ejemplos/Viajes/Costas.txt"), "Costas", "txt");
    s.app
        .library
        .record_open(Path::new(BOOK), "El faro", "epub");
    let book = &mut s.app.library.recent[0];
    book.page_index = 39;
    book.total_pages = 100;
    book.author = Some("Vera Luna".into());
    annotate(s, Path::new(BOOK));
    s.rest();
}

fn annotate(s: &mut Screen, path: &Path) {
    s.app.library.add_note(
        path,
        StudyNote {
            id: 0,
            chapter_index: 0,
            page_index: 0,
            block_index: Some(1),
            quote: "Vera abrió el mapa.".into(),
            note: NOTE.into(),
            color: NoteColor::Cobalt,
            created_at: "2026-12-01".into(),
        },
    );
    s.app
        .library
        .toggle_bookmark(path, "La orilla".into(), 0, 0);
}

#[test]
fn cinco_destinos_y_acceso_a_estadisticas() {
    for row in examples(STORIES, "ancho,alto") {
        let mut s = Screen::new(row[0].parse().unwrap(), row[1].parse().unwrap());
        fill(&mut s);
        let mut right = 0.;
        for label in [
            "Biblioteca",
            "Colecciones",
            "Marcadores",
            "Notas",
            "Ajustes",
        ] {
            let r = s.bounds(label);
            assert!(
                r.left() > right && r.bottom() <= s.size.y - 22. && r.top() > s.size.y - 108.,
                "{label} fuera de la barra {r:?}"
            );
            right = r.right();
        }
        s.bounds(QUERY);
        for (label, heading) in [
            ("Colecciones", "Ensayos"),
            ("Marcadores", "La orilla"),
            ("Notas", NOTE),
            ("Ajustes", "Estadísticas"),
        ] {
            s.tap(label);
            assert!(!s.visible(QUERY));
            assert!(s.visible(heading), "{label} no muestra {heading}");
        }
        s.tap("Estadísticas");
        s.bounds("En progreso");
        s.tap("Volver a ajustes");
        s.bounds("Estadísticas");
        s.tap("Biblioteca");
        s.bounds(QUERY);
    }
}

#[test]
fn vacios_con_una_salida() {
    for row in examples(STORIES, "acción") {
        let mut s = Screen::new(320., 640.);
        s.rest();
        s.bounds(row[0]);
        assert!(!s.visible(QUERY));
        for destination in ["Colecciones", "Marcadores", "Notas"] {
            s.tap(destination);
            s.tap("Ir a la biblioteca");
            assert!(s.visible(row[0]));
        }
    }
}

#[test]
fn progreso_filtros_y_colecciones() {
    for row in examples(STORIES, "progreso,consulta,colección") {
        let mut s = Screen::new(390., 844.);
        fill(&mut s);
        s.bounds(row[0]);
        s.bounds("Continuar");
        s.tap(QUERY);
        s.draw(vec![Event::Text(row[1].into())]);
        s.rest();
        s.bounds("Sin resultados");
        s.tap("Borrar búsqueda");
        assert!(!s.visible("Sin resultados"));
        s.tap("Colecciones");
        s.tap(row[2]);
        assert!(s.visible("El faro") && !s.visible("Costas"));
        s.tap("Ver todos");
        assert!(s.visible("Costas"));
    }
}

#[test]
fn la_nota_se_puede_abrir_desde_el_texto() {
    for row in examples(STORIES, "nota,filtro") {
        let mut s = Screen::new(320., 700.);
        fill(&mut s);
        s.tap("Notas");
        s.tap(row[1]);
        assert!(!s.visible(row[0]));
        s.tap("Ver todas");
        s.tap(row[0]);
        assert_eq!(s.app.screen, AppScreen::Reader);
    }
}

#[test]
fn ajustes_con_muestra_y_formatos() {
    for row in examples(STORIES, "tema") {
        let mut s = Screen::new(390., 844.);
        s.rest();
        s.tap("Ajustes");
        s.tap(row[0]);
        assert_eq!(theme_label(s.app.library.theme), row[0]);
        s.bounds("17 pt");
        let before = s.bounds("Un capítulo más.").height();
        s.tap("A+");
        s.bounds("19 pt");
        assert!(s.bounds("Un capítulo más.").height() > before);
        s.tap("20 formatos compatibles");
        s.bounds(".EPUB");
        assert!(!s.labels.iter().any(|(l, _, _)| l.contains("cursor")));
    }
}

#[test]
fn quitar_libro_requiere_confirmar() {
    for row in examples(STORIES, "acción final") {
        let mut s = Screen::new(360., 740.);
        s.app
            .library
            .record_open(Path::new(BOOK), "El faro", "epub");
        annotate(&mut s, Path::new(BOOK));
        s.rest();
        s.tap("Más");
        assert!(s
            .labels
            .iter()
            .any(|(l, _, _)| l.contains("archivo original") && l.contains("notas")));
        s.tap("Cancelar");
        assert!(
            !s.visible(row[0]) && !s.visible("Cancelar"),
            "La ficha sigue abierta"
        );
        assert_eq!(s.app.library.recent.len(), 1);
        assert_eq!(s.app.library.notes_for(Path::new(BOOK)).len(), 1);
        s.tap("Más");
        s.bounds("¿Quitar el libro?");
        s.tap(row[0]);
        assert!(s.app.library.recent.is_empty());
    }
}

#[test]
fn borrado_de_estudio_exige_confirmacion() {
    for row in examples(STORIES, "acción de estudio") {
        let mut s = Screen::reader(390., 900., ViewMode::ReflowText);
        let path = s.app.book.as_ref().unwrap().source_path.clone();
        annotate(&mut s, &path);
        s.tap("Índice");
        s.tap("Estudio");
        s.tap(row[0]);
        s.tap("Cancelar");
        assert!(!s.visible("Confirmar") && !s.visible("Cancelar"));
        assert_eq!(s.app.library.notes_for(&path).len(), 1);
        assert_eq!(s.app.library.bookmarks_for(&path).len(), 1);
        s.tap(row[0]);
        s.tap("Confirmar");
        assert_eq!(
            s.app.library.notes_for(&path).is_empty(),
            row[0] == "Eliminar"
        );
        assert_eq!(
            s.app.library.bookmarks_for(&path).is_empty(),
            row[0] == "Quitar"
        );
    }
}

#[test]
fn aviso_largo_no_expande_la_pantalla() {
    for row in examples(STORIES, "tipo,control") {
        let mut s = Screen::new(320., 690.);
        let message = "No se pudo abrir el documento. Comprobá que el archivo siga en la carpeta desde la que lo importaste.";
        match row[0] {
            "error" => s.app.status_error = Some(message.into()),
            "información" => s.app.status_info = Some(message.into()),
            "advertencia" => s.app.status_warnings.push(message.into()),
            _ => unreachable!(),
        }
        s.rest();
        s.bounds(message);
        s.tap(row[1]);
        assert!(!s.visible(message));
        assert!(s.visible("Biblioteca"));
    }
}

#[test]
fn importar_con_resultado_visible() {
    for row in examples(STORIES, "archivo,respuesta,libros") {
        let mut s = Screen::new(360., 710.);
        s.rest();
        let dir = omnibook::library::default_state_path()
            .parent()
            .unwrap()
            .join("Importaciones");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(row[0]);
        std::fs::write(&path, "Un relato de la isla.").unwrap();
        s.input(
            vec![],
            vec![egui::DroppedFile {
                path: Some(path),
                ..Default::default()
            }],
        );
        s.bounds("Importando libros…");
        s.wait_for(|s| s.visible(row[1]));
        assert_eq!(s.app.library.recent.len(), row[2].parse::<usize>().unwrap());
        s.tap("Cerrar");
        assert!(!s.visible(row[1]));
    }
}

#[test]
fn libro_ausente_ofrece_volver() {
    for row in examples(STORIES, "regresar") {
        let mut s = Screen::new(320., 640.);
        let path = omnibook::library::default_state_path().with_file_name("Ausente.epub");
        s.app.open_book_path(&path);
        s.wait_for(|s| s.app.status_error.is_some());
        s.bounds("No se pudo abrir el libro");
        s.tap(row[0]);
        assert_eq!(s.app.screen, AppScreen::Home);
        assert!(s.app.status_error.is_none());
    }
}

#[test]
fn buscar_por_autor_sin_tildes() {
    for row in examples(STORIES, "autor,texto buscado") {
        let mut s = Screen::new(390., 844.);
        fill(&mut s);
        s.app.library.recent[0].author = Some(row[0].into());
        s.rest();
        s.tap(QUERY);
        s.draw(vec![Event::Text(row[1].into())]);
        s.rest();
        assert!(s.visible("El faro") && !s.visible("Costas"));
        s.tap("Borrar búsqueda");
        assert!(s.visible("Costas"));
    }
}

#[test]
fn continuar_en_horizontal() {
    for row in examples(STORIES, "ancho horizontal,alto horizontal") {
        let mut s = Screen::new(row[0].parse().unwrap(), row[1].parse().unwrap());
        fill(&mut s);
        s.bounds(QUERY);
        s.bounds("+ Importar");
        s.bounds("Continuar");
        s.tap("Continuar");
        assert_eq!(s.app.screen, AppScreen::Reader);
    }
}

#[test]
fn portadas_de_la_fila_alineadas() {
    for row in examples(STORIES, "libro,otro") {
        let mut s = Screen::new(390., 844.);
        fill(&mut s);
        s.app.library.recent[0].page_index = 0;
        s.rest();
        let top = |name: &str| s.labels.iter().find(|(l, _, _)| l == name).unwrap().1.top();
        assert!(
            (top(row[0]) - top(row[1])).abs() < 1.,
            "Portadas desalineadas: {} y {}",
            top(row[0]),
            top(row[1])
        );
    }
}

#[test]
fn abrir_la_nota_en_el_parrafo_guardado() {
    for row in examples(STORIES, "párrafo") {
        let mut s = Screen::new(390., 844.);
        let path = omnibook::library::default_state_path().with_file_name("La isla.txt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut body = "Capítulo 1. El faro\n\n".to_string();
        for i in 1..=50 {
            body.push_str(&format!(
                "Vera anotó el punto {i} en el mapa de la isla.\n\n"
            ));
        }
        std::fs::write(&path, body).unwrap();
        let target = format!("Vera anotó el punto {} en el mapa de la isla.", row[0]);
        let book = omnibook::formats::open_book(&path).unwrap();
        let block = book.chapters[0]
            .blocks
            .iter()
            .position(|b| b.text() == Some(&target))
            .unwrap();
        s.app.library.record_open(&path, "La isla", "txt");
        annotate(&mut s, &path);
        s.app.library.recent[0].notes[0].block_index = Some(block);
        s.rest();
        s.tap("Notas");
        s.tap(NOTE);
        s.wait_for(|s| s.app.book.is_some());
        s.rest();
        assert!(
            s.visible(&target),
            "La nota abrió el inicio en vez del párrafo {block}"
        );
    }
}

#[test]
fn importar_dos_veces_un_libro() {
    for row in examples(STORIES, "nombre,aviso") {
        let mut s = Screen::new(320., 640.);
        let path = omnibook::library::default_state_path().with_file_name(row[0]);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "El mapa de la isla.").unwrap();
        s.app.library.record_open(&path, "Río", "txt");
        s.rest();
        s.input(
            vec![],
            vec![egui::DroppedFile {
                path: Some(path),
                ..Default::default()
            }],
        );
        s.wait_for(|s| !s.visible("Importando libros…"));
        s.bounds(row[1]);
        assert_eq!(s.app.library.recent.len(), 1);
    }
}

#[test]
fn accion_inicial_en_horizontal() {
    for row in examples(STORIES, "ancho apaisado,alto apaisado") {
        let mut s = Screen::new(row[0].parse().unwrap(), row[1].parse().unwrap());
        s.rest();
        s.bounds("Importar libros");
    }
}

#[test]
fn horizontal_con_lista_vacia() {
    let cases = include_str!("../../features/experiencia_estados.feature");
    for row in examples(cases, "lista vacía,acción visible") {
        let mut s = Screen::with_bars(640., 320., 28, 48);
        s.ctx.set_os(egui::os::OperatingSystem::Android);
        match row[0] {
            "biblioteca" => s.rest(),
            "búsqueda" => {
                fill(&mut s);
                s.tap(QUERY);
                s.draw(vec![Event::Text("desierto".into())]);
                s.rest();
            }
            "notas" => {
                fill(&mut s);
                s.tap("Notas");
                s.tap("Revisar");
            }
            _ => unreachable!(),
        }
        let button = s.bounds(row[1]);
        let clip = s.labels.iter().find(|(l, _, _)| l == row[1]).unwrap().2;
        assert!(
            button.center().y + 24. <= clip.bottom(),
            "{} recortado en {clip:?}",
            row[1]
        );
    }
}

#[test]
fn guia_visible_en_ajustes() {
    use omnibook::ui::theme::{palette, ALL_THEMES};
    for row in examples(STORIES, "aspecto") {
        let mut s = Screen::new(390., 844.);
        let theme = ALL_THEMES
            .into_iter()
            .find(|&t| theme_label(t) == row[0])
            .unwrap();
        s.app.library.theme = theme;
        s.rest();
        s.tap("Ajustes");
        let p = palette(theme);
        let y = s.bounds("17 pt").center().y;
        assert!(
            s.fills.iter().any(|(r, c)| r.height() >= 3.
                && r.height() <= 8.
                && r.width() > 96.
                && (r.center().y - y).abs() < 2.
                && *c != p.surface
                && *c != p.bg
                && *c != p.panel_bg
                && c.a() > 220),
            "No se distingue la guía en {}",
            row[0]
        );
    }
}

#[test]
fn sin_referencias_a_elementos_que_no_existen() {
    for row in examples(STORIES, "sección sin datos") {
        let mut s = Screen::new(390., 844.);
        s.rest();
        s.tap(row[0]);
        assert!(!s.labels.iter().any(|(l, _, _)| l.starts_with("Tocá un")));
        s.bounds("Ir a la biblioteca");
    }
}
