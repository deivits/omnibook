use super::*;
const STORIES: &str = include_str!("../../features/experiencia_estados.feature");

fn landscape(row: &[&str]) -> Screen {
    let s = Screen::with_bars(row[0].parse().unwrap(), row[1].parse().unwrap(), 28, 48);
    s.ctx.set_os(egui::os::OperatingSystem::Android);
    s
}

fn reachable(s: &Screen, label: &str) {
    let y = s.bounds(label).center().y;
    assert!(
        y - 24. >= 28. && y + 24. <= s.size.y - 48.,
        "La barra del sistema tapa parte de {label}, centro a {y}"
    );
}

#[test]
fn barras_al_leer_en_foco() {
    for row in examples(STORIES, "ancho en foco,alto en foco") {
        let mut s = landscape(&row).with_book(ViewMode::VirtualBook);
        s.app.book.as_mut().unwrap().visual_pages.clear();
        s.rest();
        s.tap("Siguiente");
        s.wait_for(|s| !s.app.virtual_book.flip.is_active());
        s.tap("Foco");
        let number = s
            .labels
            .iter()
            .find(|(label, _, _)| label.starts_with("2 / "))
            .expect("Falta el pie de la segunda página");
        assert!(s.bounds(&number.0).bottom() <= s.size.y - 48., "{number:?}");
        assert!(!s.visible("Siguiente"));
        s.tap_at((s.size * 0.5).to_pos2());
        s.bounds("Vista");
        assert_eq!(s.app.page_index, 1);
    }
}

#[test]
fn barras_al_guardar_una_nota() {
    for row in examples(STORIES, "ancho de editor,alto de editor") {
        let mut s = landscape(&row).with_book(ViewMode::ReflowText);
        s.tap("Vista");
        s.tap("Nueva nota");
        s.draw(vec![Event::Text("La orilla del río".into())]);
        s.rest();
        for label in [
            "Guardar",
            "Cancelar",
            "Volver al libro",
            "Contenido",
            "Estudio",
            "Recientes",
        ] {
            reachable(&s, label);
        }
        s.tap("Guardar");
        let path = &s.app.book.as_ref().unwrap().source_path;
        let notes = s.app.library.notes_for(path);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].note, "La orilla del río");
        s.tap("Volver al libro");
        s.bounds("Vista");
    }
}

#[test]
fn barras_al_consultar_una_ficha() {
    for row in examples(STORIES, "ancho de opciones,alto de opciones") {
        let mut s = landscape(&row);
        let path = s._storage.0.join("El faro.epub");
        let title = "El faro y la isla del desembarcadero al final del mundo";
        s.app.library.record_open(&path, title, "epub");
        let book = &mut s.app.library.recent[0];
        book.author = Some("Vera de la Luna y Martín Palacios de la Torre".into());
        book.total_pages = 208;
        book.page_index = 80;
        s.rest();
        s.tap("Más");
        for label in ["Abrir libro", "Cancelar", "Quitar libro"] {
            reachable(&s, label);
        }
        s.bounds(title);
        assert!(!s.justified.iter().any(|s| s == title), "Título estirado");
        s.bounds("¿Quitar el libro?");
        let warning = s
            .labels
            .iter()
            .find(|(l, _, _)| l.contains("archivo original"))
            .unwrap();
        assert!(s.bounds(&warning.0).bottom() < s.bounds("Quitar libro").top());
        s.tap("Cancelar");
        assert_eq!(s.app.library.recent.len(), 1);
        assert!(!s.visible("Quitar libro"));
    }
}

#[test]
fn horizontal_con_botones_laterales() {
    for row in examples(STORIES, "ancho de hoja,alto de hoja") {
        let mut s = landscape(&row).with_book(ViewMode::VirtualBook);
        s.app.book.as_mut().unwrap().visual_pages.clear();
        s.rest();
        s.tap("Siguiente");
        s.wait_for(|s| !s.app.virtual_book.flip.is_active());
        let paragraph = s.bounds("Vera abrió el mapa.");
        assert!(s.bounds("La orilla").bottom() < paragraph.top());
        let prev = s.bounds("Anterior");
        let next = s.bounds("Siguiente");
        assert!(prev.right() < paragraph.left() && paragraph.right() < next.left());
        assert!(prev.center().y < paragraph.bottom() && next.center().y < paragraph.bottom());
        s.tap("Siguiente");
        s.wait_for(|s| !s.app.virtual_book.flip.is_active());
        s.bounds("El regreso");
        s.tap("Anterior");
        s.wait_for(|s| !s.app.virtual_book.flip.is_active());
        s.bounds("Vera abrió el mapa.");
    }
}

#[test]
fn tableta_android_conserva_los_controles_tactiles() {
    for row in examples(STORIES, "ancho táctil,alto táctil") {
        let mut s = Screen::reader(
            row[0].parse().unwrap(),
            row[1].parse().unwrap(),
            ViewMode::ReflowText,
        );
        s.ctx.set_os(egui::os::OperatingSystem::Android);
        s.app.screen = AppScreen::Home;
        s.rest();
        let library = s.bounds("Biblioteca");
        assert!(
            library.top() > s.size.y - 100. && library.bottom() < s.size.y - 22.,
            "Barra de navegación fuera de lugar {library:?}"
        );
        assert!(s.bounds("+ Importar").top() >= 24.);
        s.tap("Ajustes");
        s.bounds("Estadísticas");
        s.app.screen = AppScreen::Reader;
        s.rest();
        s.tap("Foco");
        assert!(!s.visible("Vista"));
        s.tap_at((s.size * 0.5).to_pos2());
        s.bounds("Vista");
        s.tap("Índice");
        s.bounds("Volver al libro");
    }
}

#[test]
fn salir_sin_indice_inactivo() {
    for row in examples(STORIES, "salida") {
        let mut s = Screen::new(320., 640.);
        s.app.screen = AppScreen::Reader;
        s.rest();
        assert!(!s.visible("Índice"));
        s.tap(row[0]);
        assert_eq!(s.app.screen, AppScreen::Home);
        s.bounds("Importar libros");
    }
}

fn missing_page(s: &mut Screen, index: usize) {
    let book = s.app.book.as_mut().unwrap();
    book.preferred_view = ViewMode::VisualPages;
    book.visual_pages[index].source = VisualPageSource::CbzEntry {
        path: s._storage.0.join("documento-privado.cbz"),
        entry_name: "hoja.png".into(),
    };
    s.app.page_cache.clear_pages();
    s.app.page_index = index;
    s.wait_for(|s| s.labels.iter().any(|(l, _, _)| l.starts_with("No se pudo")));
    s.rest();
}

#[test]
fn pagina_con_error_recuperable() {
    for row in examples(STORIES, "alternativa") {
        for (width, height) in [(320., 640.), (720., 360.)] {
            let mut s = Screen::reader(width, height, ViewMode::VisualPages);
            missing_page(&mut s, 1);
            assert!(
                !s.labels
                    .iter()
                    .any(|(l, _, _)| l.contains("documento-privado")),
                "Se mostró la ruta del archivo"
            );
            s.bounds("No se pudo mostrar la página 2.");
            s.bounds("Ver texto");
            s.bounds("Reintentar");
            let pages = &mut s.app.book.as_mut().unwrap().visual_pages;
            pages[1].source = pages[0].source.clone();
            s.tap(row[0]);
            if row[0] == "Reintentar" {
                s.wait_for(|s| !s.images.is_empty());
                s.bounds("2 de 3");
                assert_eq!(s.app.page_index, 1);
                assert!(!s.visible("Reintentar"));
            } else {
                assert_eq!(s.app.view_mode, ViewMode::ReflowText);
                s.bounds("La orilla");
            }
            assert_eq!(s.app.screen, AppScreen::Reader);
        }
    }
}

#[test]
fn error_en_libro_3d_sin_rutas_internas() {
    for row in examples(STORIES, "aviso en 3D") {
        let mut s = Screen::reader(320., 640., ViewMode::VirtualBook);
        missing_page(&mut s, 0);
        s.bounds(row[0]);
        s.bounds("Reintentá desde Vista > Páginas.");
        assert!(!s
            .labels
            .iter()
            .any(|(l, _, _)| l.contains("documento-privado")));
    }
}

#[test]
fn controles_pdf_en_una_fila() {
    for row in examples(STORIES, "ancho horizontal,alto horizontal") {
        let mut s = Screen::reader(
            row[0].parse().unwrap(),
            row[1].parse().unwrap(),
            ViewMode::VisualPages,
        );
        let zoom = s.bounds("100%");
        for name in ["Anterior", "1 de 3", "Siguiente"] {
            assert!(
                (s.bounds(name).center().y - zoom.center().y).abs() <= 1.,
                "El zoom ocupa otra fila"
            );
        }
        s.tap("Vista");
        s.tap("+");
        s.tap("Cerrar");
        s.wait_for(|s| !s.images.is_empty());
        let image = s.images[0];
        assert!(image.top() > s.bounds("115%").bottom());
        assert!(s.size.y - 22. - image.top() >= s.size.y * 0.43);
    }
}

#[test]
fn selector_de_paginas_con_zona_tactil() {
    for row in examples(STORIES, "distancia") {
        let mut s = Screen::reader(320., 710., ViewMode::VisualPages);
        let rail = s
            .fills
            .iter()
            .map(|(r, _)| *r)
            .find(|r| r.width() > 150. && (r.height() - 5.).abs() < 0.5)
            .expect("Falta la guía de páginas");
        s.tap_at(rail.center() + vec2(0., row[0].parse().unwrap()));
        assert_eq!(s.app.page_index, 1, "La línea {rail:?} no admite el toque");
        s.bounds("2 de 3");
    }
}

#[test]
fn aviso_corto_centrado() {
    for row in examples(STORIES, "mensaje breve") {
        let mut s = Screen::new(320., 640.);
        s.app.status_info = Some(row[0].into());
        s.rest();
        assert!((s.bounds(row[0]).center().y - s.bounds("Cerrar").center().y).abs() < 2.);
    }
}

#[test]
fn importar_sin_espacio_para_el_catalogo() {
    for row in examples(STORIES, "archivo local") {
        let mut s = Screen::new(320., 640.);
        s.rest();
        let state = omnibook::library::default_state_path();
        assert!(state.starts_with(&s._storage.0));
        std::fs::create_dir_all(state).unwrap();
        let path = s._storage.0.join(row[0]);
        std::fs::write(&path, "Una historia").unwrap();
        s.input(
            vec![],
            vec![egui::DroppedFile {
                path: Some(path),
                ..Default::default()
            }],
        );
        s.wait_for(|s| s.app.status_info.is_some() || s.app.status_error.is_some());
        s.rest();
        s.bounds("No se pudo guardar en el dispositivo. El cambio sigue en esta sesión.");
        s.tap("Cerrar");
        assert!(!s.visible("Se agregó un libro a la biblioteca."));
        assert_eq!(s.app.library.recent.len(), 1);
    }
}
