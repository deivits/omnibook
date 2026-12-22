use super::*;
const STORIES: &str = include_str!("../../features/experiencia_lectura.feature");

#[test]
fn volver_de_foco_sin_teclado() {
    for row in examples(STORIES, "vista,ancho,alto") {
        let mode = match row[0] {
            "Texto" => ViewMode::ReflowText,
            "Libro 3D" => ViewMode::VirtualBook,
            "Páginas" => ViewMode::VisualPages,
            _ => panic!("Vista no reconocida"),
        };
        let mut s = Screen::reader(row[1].parse().unwrap(), row[2].parse().unwrap(), mode);
        s.tap("Foco");
        assert!(!s.visible("Vista") && !s.visible("Foco"));
        s.tap_at(pos2(s.size.x / 2., s.size.y / 2.));
        assert!(
            s.visible("Vista") && s.visible("Foco"),
            "Sin controles al tocar el centro en {}",
            row[0]
        );
        assert_eq!(s.app.screen, AppScreen::Reader);
        assert_eq!(s.app.page_index, 0);
        assert_eq!(s.app.virtual_book.spread_index, 0);
        assert!(!s.app.virtual_book.flip.is_active());
    }
}

#[test]
fn texto_con_margen_estable_y_navegacion_al_alcance() {
    for row in examples(STORIES, "ancho") {
        let mut s = Screen::reader(row[0].parse().unwrap(), 700., ViewMode::ReflowText);
        assert_eq!(
            s.labels.iter().filter(|(l, _, _)| l == "La orilla").count(),
            1,
            "Se repite el título"
        );
        let margin = s.bounds("Vera abrió el mapa.").left();
        assert!((margin - s.bounds("El faro.").left()).abs() <= 1.);
        assert!((14.0..34.0).contains(&margin));
        s.tap("Siguiente");
        assert!(s.visible("El regreso"));
        assert_eq!(s.app.chapter_index, 1);
        s.tap("Anterior");
        assert_eq!(s.app.chapter_index, 0);
    }
}

#[test]
fn indice_sin_superponer_el_texto() {
    for row in examples(STORIES, "teléfono") {
        let mut s = Screen::reader(row[0].parse().unwrap(), 720., ViewMode::ReflowText);
        s.tap("Índice");
        assert!(s.visible("Contenido") && s.visible("Estudio") && s.visible("Recientes"));
        assert!(!s.visible("Vera abrió el mapa."));
        s.tap("Estudio");
        assert!(s.visible("+ Nueva nota"));
        s.tap("Recientes");
        assert!(s.visible("Libros recientes"));
        s.tap("Contenido");
        s.tap("Volver al libro");
        assert!(s.visible("Vera abrió el mapa."));
        s.tap("Índice");
        s.tap("2. El regreso");
        assert!(s.visible("El regreso") && !s.app.sidebar_open);
        s.tap("Índice");
        s.escape();
        assert!(s.visible("El regreso") && !s.app.sidebar_open);
        assert_eq!(s.app.screen, AppScreen::Reader);
    }
}

#[test]
fn busqueda_con_cierre_y_saltos_visibles() {
    for row in examples(STORIES, "consulta,resultado") {
        let mut s = Screen::reader(320., 690., ViewMode::ReflowText);
        s.tap("Vista");
        s.tap("Buscar en el libro");
        assert!(s.app.search.open);
        s.draw(vec![Event::Text(row[0].into())]);
        s.rest();
        s.bounds("Cerrar");
        s.bounds(row[1]);
        if row[0] == "mapa" {
            let (_, r, _) = s
                .labels
                .iter()
                .find(|(l, _, _)| l.starts_with("Cap. 2"))
                .expect("Falta la segunda coincidencia");
            assert!(
                r.top() > s.bounds("1 de 2").bottom(),
                "La vista previa {r:?} pisa la barra de búsqueda"
            );
            s.tap_at(r.center());
            assert_eq!(s.app.chapter_index, 1);
            assert!(s.visible("2 de 2"));
        }
        s.tap("Cerrar");
        assert!(!s.app.search.open);
        assert!(s.visible("Vera abrió el mapa."));
    }
}

#[test]
fn opciones_del_lector_al_tacto() {
    for row in examples(STORIES, "inicial,final") {
        let mut s = Screen::reader(320., 640., ViewMode::ReflowText);
        s.tap("Vista");
        s.bounds(row[0]);
        s.bounds("Nueva nota");
        s.bounds("Guardar marcador");
        s.tap("A+");
        assert!(s.visible(row[1]));
        s.tap("Libro 3D");
        assert_eq!(s.app.view_mode, ViewMode::VirtualBook);
        assert!(!s.visible("Nueva nota"));
        s.tap("Vista");
        s.tap("Texto");
        assert_eq!(s.app.view_mode, ViewMode::ReflowText);
        s.tap("Vista");
        s.escape();
        assert_eq!(s.app.screen, AppScreen::Reader);
        assert!(!s.visible("Nueva nota"));
    }
}

#[test]
fn paginas_con_zoom_y_botones_visibles() {
    for row in examples(STORIES, "avanzar,volver") {
        let mut s = Screen::reader(320., 640., ViewMode::VisualPages);
        s.tap(row[0]);
        assert_eq!(s.app.page_index, 1);
        s.bounds("2 de 3");
        s.tap(row[1]);
        assert_eq!(s.app.page_index, 0);
        s.app.library.zoom = 1.5;
        s.app.fit_width = false;
        s.rest();
        s.tap("150%");
        assert_eq!(s.app.library.zoom, 1.0);
        assert!(s.app.fit_width);
    }
}

#[test]
fn libro_vertical_muestra_una_pagina_y_conserva_el_lugar() {
    for row in examples(STORIES, "pantalla,letra") {
        let mut s = Screen::reader(row[0].parse().unwrap(), 760., ViewMode::VirtualBook);
        s.app.library.font_size = row[1].parse().unwrap();
        let b = s.app.book.as_mut().unwrap();
        b.visual_pages.clear();
        b.chapters[0]
            .blocks
            .push(Block::Paragraph("WWW WWW WWW WWW WWW WWW WWW".into()));
        s.app.virtual_book.reset_for_book(0);
        s.rest();
        s.tap("Siguiente");
        for _ in 0..12 {
            s.draw(vec![]);
        }
        assert_eq!(s.app.page_index, 1);
        assert!(s.visible("La orilla") && !s.visible("El regreso"));
        assert!(s.visible("Vera abrió el mapa.") || s.visible("Vera abrió el"));
        for (label, r, clip) in &s.labels {
            if label.contains("WWW") || label.contains("Vera") {
                assert!(
                    clip.contains_rect(*r),
                    "Texto recortado en papel {label}: {r:?}, {clip:?}"
                );
            }
        }
        s.tap("Siguiente");
        for _ in 0..12 {
            s.draw(vec![]);
        }
        assert_eq!(s.app.page_index, 2);
        assert!(s.visible("El regreso"));
        let size = s.size;
        s.size = vec2(844., 390.);
        s.rest();
        assert!(s.visible("El regreso"));
        s.size = size;
        s.rest();
        assert!(s.visible("El regreso") && !s.visible("La orilla"));
    }
}

#[test]
fn indice_y_controles_se_integran_con_el_tema() {
    use omnibook::ui::theme::{palette, theme_label, ALL_THEMES};
    fn luminance(c: egui::Color32) -> f32 {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    for row in examples(STORIES, "tema de lectura") {
        let mut s = Screen::reader(320., 710., ViewMode::ReflowText);
        let theme = ALL_THEMES
            .into_iter()
            .find(|&t| theme_label(t) == row[0])
            .unwrap();
        s.app.library.theme = theme;
        s.app.book.as_mut().unwrap().chapters[1].title = "Capítulo 2. El regreso".into();
        s.rest();
        s.tap("Índice");
        s.bounds("Capítulo 2. El regreso");
        let p = palette(theme);
        let widgets = &s.ctx.style().visuals.widgets;
        assert_eq!(widgets.inactive.weak_bg_fill, p.surface);
        assert_eq!(widgets.hovered.weak_bg_fill, p.accent_soft);
        for (fg, bg) in [
            (p.text, p.bg),
            (p.text, p.surface),
            (p.text, p.accent_soft),
            (p.muted, p.bg),
            (p.muted, p.surface),
            (p.accent, p.bg),
            (p.error_fg, p.error_bg),
        ] {
            let (a, b) = (luminance(fg), luminance(bg));
            let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(
                contrast >= 4.5,
                "{} {fg:?} sobre {bg:?} da {contrast}",
                row[0]
            );
        }
    }
}

#[test]
fn cambio_de_modo_conserva_el_capitulo() {
    for row in examples(STORIES, "capítulo leído") {
        let mut s = Screen::reader(390., 844., ViewMode::ReflowText);
        s.tap("Siguiente");
        assert!(s.visible(row[0]));
        s.tap("Vista");
        s.tap("Libro 3D");
        assert!(
            s.visible(row[0]),
            "Se volvió a la portada en vez de al capítulo"
        );
        s.tap("Vista");
        s.tap("A+");
        s.tap("Cerrar");
        assert_eq!(s.app.chapter_index, 1);
        s.bounds("Vera abrió el mapa.");
        s.size = vec2(844., 390.);
        s.rest();
        assert!(s.visible(row[0]));
        s.size = vec2(390., 844.);
        s.rest();
        s.bounds(row[0]);
        assert_eq!(s.app.chapter_index, 1);
    }
}

#[test]
fn indice_de_paginas_sin_numeros_de_origen() {
    for row in examples(STORIES, "destino") {
        let mut s = Screen::reader(320., 735., ViewMode::VisualPages);
        s.tap("Índice");
        s.bounds("Página 1");
        s.tap(row[0]);
        assert!(!s.app.sidebar_open);
        assert_eq!(
            s.app.page_index + 1,
            row[0]
                .split_whitespace()
                .last()
                .unwrap()
                .parse::<usize>()
                .unwrap()
        );
    }
}

#[test]
fn nueva_nota_con_respuesta_y_retorno() {
    for row in examples(STORIES, "borrador") {
        let mut s = Screen::reader(320., 700., ViewMode::ReflowText);
        s.tap("Vista");
        s.tap("Nueva nota");
        s.draw(vec![Event::Text(row[0].into())]);
        s.rest();
        s.bounds(row[0]);
        s.tap("Cita");
        s.tap("Guardar");
        s.bounds("Nota guardada.");
        s.tap("Cerrar");
        s.bounds(row[0]);
        s.tap("Editar");
        s.draw(vec![Event::Text(" Nuevo texto".into())]);
        s.rest();
        s.tap("Cancelar");
        s.bounds(row[0]);
        s.tap("Volver al libro");
        assert!(s.visible("La orilla"));
    }
}

#[test]
fn conservar_marcador_actual_al_cancelar() {
    for row in examples(STORIES, "botón marcado") {
        let mut s = Screen::reader(390., 844., ViewMode::ReflowText);
        let path = s.app.book.as_ref().unwrap().source_path.clone();
        s.tap("Vista");
        s.tap("Guardar marcador");
        assert_eq!(s.app.library.bookmarks_for(&path).len(), 1);
        s.tap("Vista");
        s.tap(row[0]);
        s.bounds("Cancelar");
        s.escape();
        assert_eq!(s.app.library.bookmarks_for(&path).len(), 1);
        assert!(s.visible("La orilla"));
        assert!(!s.visible("Confirmar"));
    }
}

#[test]
fn opciones_y_editor_en_horizontal() {
    for row in examples(STORIES, "ancho del menú,alto del menú") {
        let mut s = Screen::reader(
            row[0].parse().unwrap(),
            row[1].parse().unwrap(),
            ViewMode::ReflowText,
        );
        s.tap("Vista");
        s.bounds("Guardar marcador");
        s.tap("Nueva nota");
        s.bounds("Escribí una idea o pregunta…");
        s.bounds("Guardar");
    }
}

#[test]
fn retomar_borrador_sin_perder_el_capitulo_original() {
    for row in examples(STORIES, "texto pendiente") {
        let mut s = Screen::reader(320., 700., ViewMode::ReflowText);
        let path = s.app.book.as_ref().unwrap().source_path.clone();
        s.tap("Vista");
        s.tap("Nueva nota");
        s.draw(vec![Event::Text(row[0].into())]);
        s.rest();
        s.bounds(row[0]);
        s.tap("Volver al libro");
        s.tap("Siguiente");
        assert_eq!(s.app.chapter_index, 1);
        s.tap("Vista");
        s.tap("Seguir escribiendo");
        s.bounds(row[0]);
        s.tap("Guardar");
        let notes = s.app.library.notes_for(&path);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].chapter_index, 0);
        assert_eq!(notes[0].note, row[0]);
    }
}

#[test]
fn confirmar_marcador_en_lectura() {
    for row in examples(STORIES, "confirmación de marcador") {
        let mut s = Screen::reader(320., 700., ViewMode::VisualPages);
        s.tap("Siguiente");
        s.tap("Vista");
        s.tap("Guardar marcador");
        s.bounds(row[0]);
        s.tap("Cerrar");
        s.bounds("2 de 3");
        assert_eq!(s.app.page_index, 1);
        assert!(!s.visible(row[0]));
    }
}

#[test]
fn fallo_de_guardado_no_confirma_exito() {
    for row in examples(STORIES, "cambio") {
        let mut s = Screen::reader(320., 660., ViewMode::ReflowText);
        let path = s.app.book.as_ref().unwrap().source_path.clone();
        let state = omnibook::library::default_state_path();
        assert!(state.starts_with(&s._storage.0));
        std::fs::create_dir_all(state).unwrap();
        s.tap("Vista");
        if row[0] == "nota" {
            s.tap("Nueva nota");
            s.draw(vec![Event::Text("Volver a leer.".into())]);
            s.rest();
            s.tap("Guardar");
        } else {
            s.tap("Guardar marcador");
        }
        s.bounds("No se pudo guardar en el dispositivo. El cambio sigue en esta sesión.");
        s.tap("Cerrar");
        assert!(!s.visible("Nota guardada.") && !s.visible("Marcador guardado."));
        if row[0] == "nota" {
            assert_eq!(s.app.library.notes_for(&path)[0].note, "Volver a leer.");
        } else {
            assert_eq!(s.app.library.bookmarks_for(&path).len(), 1);
        }
    }
}
