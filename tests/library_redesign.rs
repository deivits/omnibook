use egui::{Pos2, Rect, Vec2};

use omnibook::library::{LibraryState, ReaderTheme};
use omnibook::study::{NoteColor, StudyNote};
use omnibook::ui::book_cover_art::{
    book_binding_style, compute_book_3d_geometry, hover_sheen_alpha, GeometricMotif,
};
use omnibook::ui::home_sections::{format_grid_layout, render_settings_view, render_stats_view};
use omnibook::ui::home_sidebar::{SIDEBAR_QUOTE_AUTHOR, SIDEBAR_QUOTE_TEXT};
use omnibook::ui::page_flip::{compute_book_spread_layout, FlipDirection};
use omnibook::ui::theme::{install_editorial_fonts, palette, theme_label};

#[test]
fn library_computes_progress_collections_and_reading_stats() {
    let mut lib = LibraryState::default();
    let p1 = std::path::Path::new("/home/deivit/Downloads/Arquitectura_y_Clasicos/vitruvio.pdf");
    let p2 = std::path::Path::new("/home/deivit/Downloads/Arquitectura_y_Clasicos/palladio.pdf");
    let p3 = std::path::Path::new("/home/deivit/Downloads/Filosofia/meditaciones.epub");

    lib.upsert_shelf_book(
        p1,
        "Vitruvio",
        Some("Marco Vitruvio".into()),
        "pdf",
        String::new(),
        500,
    );
    lib.update_position(p1, 0, 249);
    lib.toggle_bookmark(p1, "Libro III".into(), 0, 249);

    lib.upsert_shelf_book(p2, "Palladio", None, "pdf", String::new(), 200);
    lib.upsert_shelf_book(
        p3,
        "Meditaciones",
        Some("Marco Aurelio".into()),
        "epub",
        String::new(),
        100,
    );
    lib.update_position(p3, 1, 41);
    lib.add_note(
        p3,
        StudyNote {
            id: 0,
            chapter_index: 1,
            page_index: 41,
            block_index: Some(0),
            quote: "Cita".into(),
            note: "Nota".into(),
            color: NoteColor::Amber,
            created_at: "2026-12-13".into(),
        },
    );

    let b1 = lib.recent.iter().find(|b| b.title == "Vitruvio").unwrap();
    let b2 = lib.recent.iter().find(|b| b.title == "Palladio").unwrap();
    let b3 = lib
        .recent
        .iter()
        .find(|b| b.title == "Meditaciones")
        .unwrap();

    assert_eq!(b1.progress_percent(), Some(50));
    assert_eq!(b2.progress_percent(), None);
    assert_eq!(b3.progress_percent(), Some(42));
    assert_eq!(b1.collection_name(), "Arquitectura y Clasicos");
    assert_eq!(b3.collection_name(), "Filosofia");

    let cols = lib.collections_summary();
    assert_eq!(cols.len(), 2);
    assert_eq!(cols[0], ("Arquitectura y Clasicos".to_owned(), 2));
    assert_eq!(cols[1], ("Filosofia".to_owned(), 1));

    let stats = lib.stats();
    assert_eq!(stats.total_books, 3);
    assert_eq!(stats.in_progress, 2);
    assert_eq!(stats.total_bookmarks, 1);
    assert_eq!(stats.total_notes, 1);
    assert_eq!(stats.total_pages, 800);
}

#[test]
fn book_3d_geometry_rotates_from_angled_spine_to_elevated_front_face_on_hover() {
    let cell = Rect::from_min_size(Pos2::new(100.0, 20.0), Vec2::new(200.0, 280.0));
    let base_bottom_y = 240.0;

    let rest = compute_book_3d_geometry(cell, base_bottom_y, 0.0, 28.0);
    let hovered = compute_book_3d_geometry(cell, base_bottom_y, 1.0, 28.0);

    // At rest (27 deg yaw): spine is clearly visible and front cover is foreshortened.
    let rest_spine_w = rest.front[0].x - rest.spine[0].x;
    let rest_front_w = rest.front[1].x - rest.front[0].x;
    assert!(
        rest_spine_w > 8.0,
        "expected visible angled spine, got {rest_spine_w}"
    );

    // On hover (0 deg yaw + lift): front cover widens toward full width, spine narrows, and book lifts up.
    let hover_spine_w = hovered.front[0].x - hovered.spine[0].x;
    let hover_front_w = hovered.front[1].x - hovered.front[0].x;
    assert!(
        hover_front_w > rest_front_w + 8.0,
        "hover must rotate cover forward (rest={rest_front_w}, hover={hover_front_w})"
    );
    assert!(
        hover_spine_w < rest_spine_w,
        "hover must rotate spine away (rest={rest_spine_w}, hover={hover_spine_w})"
    );
    assert!(
        hovered.front[0].y < rest.front[0].y - 10.0,
        "hover must lift book upward (rest_y={}, hover_y={})",
        rest.front[0].y,
        hovered.front[0].y
    );
}

#[test]
fn geometric_cover_style_is_deterministic_and_botanical_theme_is_supported() {
    let s1 = book_binding_style("/books/cosmos.epub");
    let s2 = book_binding_style("/books/cosmos.epub");
    assert_eq!(s1.cover_bg, s2.cover_bg);
    assert_eq!(s1.motif, s2.motif);

    // Ensure all 5 motifs are reachable across distinct book keys.
    let mut seen = std::collections::HashSet::new();
    for i in 0..80 {
        seen.insert(book_binding_style(&format!("/books/title_{i}.epub")).motif);
    }
    assert!(seen.contains(&GeometricMotif::DotGrid));
    assert!(seen.contains(&GeometricMotif::HorizontalBars));
    assert!(seen.contains(&GeometricMotif::DoubleRings));
    assert!(seen.contains(&GeometricMotif::DiagonalHatch));
    assert!(seen.contains(&GeometricMotif::Triangle));

    let bot = palette(ReaderTheme::Botanical);
    assert!(bot.dark_mode);
    assert_eq!(theme_label(ReaderTheme::Botanical), "Bosque");
}

#[test]
fn hover_sheen_is_attenuated_quote_is_authentic_borges_and_format_grid_never_crushes() {
    // 1. Hover sheen must be subtle (<= 12 alpha at full hover, 0 at rest).
    assert_eq!(hover_sheen_alpha(0.0), 0);
    let max_alpha = hover_sheen_alpha(1.0);
    assert!(
        (4..=12).contains(&max_alpha),
        "expected subtle hover sheen alpha in 4..=12, got {max_alpha}"
    );

    // 2. Sidebar quote must be authentic Jorge Luis Borges (not unverified Verne).
    assert!(SIDEBAR_QUOTE_AUTHOR.contains("Jorge Luis Borges"));
    assert!(SIDEBAR_QUOTE_TEXT.contains("enorgullecen"));
    assert!(!SIDEBAR_QUOTE_AUTHOR.contains("Verne"));

    // 3. Settings format grid must fit cleanly without crushing cards across window widths.
    for width in [360.0_f32, 620.0, 860.0, 1040.0, 1280.0] {
        let (cols, card_w, gap) = format_grid_layout(width);
        assert!(
            (1..=4).contains(&cols),
            "cols out of range for width {width}: {cols}"
        );
        assert!(
            card_w >= 175.0,
            "card too narrow ({card_w}) at width {width}, risks vertical text crush"
        );
        let total_w = cols as f32 * card_w + (cols.saturating_sub(1)) as f32 * gap;
        assert!(
            total_w <= width + 0.5,
            "row width {total_w} overflows available {width}"
        );
    }

    // 4. Headless egui frame proof: Settings and Stats stay compact and within bounds.
    let ctx = egui::Context::default();
    install_editorial_fonts(&ctx);
    let mut theme = ReaderTheme::Sepia;
    let mut font_size = 15.0_f32;
    let mut action = None;
    let mut used_rect = Rect::NOTHING;
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1040.0, 900.0))),
        ..Default::default()
    };
    let _ = ctx.run(input.clone(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let pal = palette(theme);
            let resp = ui.vertical_centered(|ui| {
                ui.set_max_width(1000.0);
                render_settings_view(ui, pal, &mut theme, &mut font_size, &mut action);
            });
            used_rect = resp.response.rect;
        });
    });
    assert!(
        used_rect.width() <= 1020.0,
        "settings view overflowed horizontally: {}",
        used_rect.width()
    );
    assert!(
        used_rect.height() < 680.0,
        "settings view stretched vertically (broken wrapping): {}",
        used_rect.height()
    );

    let lib = LibraryState::default();
    let mut stats_rect = Rect::NOTHING;
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let pal = palette(theme);
            let resp = ui.vertical_centered(|ui| {
                ui.set_max_width(1000.0);
                render_stats_view(ui, pal, &lib);
            });
            stats_rect = resp.response.rect;
        });
    });
    assert!(stats_rect.width() <= 1020.0);
    assert!(stats_rect.height() < 400.0);
}

#[test]
fn virtual_book_spread_zero_shows_only_centered_front_cover_without_left_page() {
    let desk = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));

    // Closed cover (spread 0 idle): centered single page, no left Ex Libris face.
    let closed = compute_book_spread_layout(desk, 0, None);
    assert!(!closed.show_left_face);
    assert_eq!(closed.open_t, 0.0);
    assert!((closed.book_rect.width() - closed.page_w).abs() < 1.5);
    assert!((closed.book_rect.center().x - desk.center().x).abs() < 1.5);
    assert_eq!(closed.book_rect, closed.right_rect);

    // Mid-opening flip from spread 0 -> spread 1: smoothly opens without static left Ex Libris.
    let opening = compute_book_spread_layout(desk, 0, Some((FlipDirection::Forward, 0.5)));
    assert!(!opening.show_left_face);
    assert!(opening.spine_x > closed.spine_x);

    // Open interior spread (spread 1 idle): full centered two-page spread with left face.
    let open = compute_book_spread_layout(desk, 1, None);
    assert!(open.show_left_face);
    assert_eq!(open.open_t, 1.0);
    assert!((open.book_rect.width() - open.page_w * 2.0).abs() < 1.5);
    assert!((open.spine_x - desk.center().x).abs() < 1.5);

    // Closing back from spread 1 -> spread 0: hides left static face and returns to solo cover.
    let closing = compute_book_spread_layout(desk, 1, Some((FlipDirection::Backward, 1.0)));
    assert!(!closing.show_left_face);
    assert_eq!(closing.book_rect, closed.book_rect);
}

fn assert_strictly_convex_cw(name: &str, pts: &[Pos2; 4], hover_t: f32) {
    for i in 0..4 {
        let a = pts[i];
        let b = pts[(i + 1) % 4];
        let c = pts[(i + 2) % 4];
        let ab = b - a;
        let bc = c - b;
        assert!(
            ab.length() > 0.5,
            "{name} has degenerate edge at i={i}, hover_t={hover_t}: {pts:?}"
        );
        let cross = ab.x * bc.y - ab.y * bc.x;
        assert!(
            cross > 0.5,
            "{name} is not strictly convex clockwise at i={i} (cross={cross}), hover_t={hover_t}: {pts:?}"
        );
    }
}

#[test]
fn shelf_book_3d_polygons_are_strictly_convex_with_zero_protrusion_above_cover() {
    let cell = Rect::from_min_size(Pos2::new(100.0, 20.0), Vec2::new(200.0, 280.0));
    let base_bottom_y = 240.0;

    for step in 0..=20 {
        let hover_t = step as f32 / 20.0;
        let g = compute_book_3d_geometry(cell, base_bottom_y, hover_t, 28.0);
        assert_strictly_convex_cw("front", &g.front, hover_t);
        assert_strictly_convex_cw("right_pages", &g.right_pages, hover_t);

        let spine_w = g.front[0].x - g.spine[0].x;
        if spine_w > 1.0 {
            assert_strictly_convex_cw("spine", &g.spine, hover_t);
        }

        // Right page fore-edge must stay tucked inside cover top/bottom (no white lip above cover).
        assert!(
            g.right_pages[1].y >= g.front[1].y,
            "right_pages protrudes above top-right cover at hover_t={hover_t}: {} < {}",
            g.right_pages[1].y,
            g.front[1].y
        );
        assert!(
            g.right_pages[2].y <= g.front[2].y,
            "right_pages protrudes below bottom-right cover at hover_t={hover_t}: {} > {}",
            g.right_pages[2].y,
            g.front[2].y
        );
    }
}
