use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;

use eframe::App;
use egui::{vec2, Pos2, Rect, Shape};
use image::{ImageFormat, Rgba, RgbaImage};

use omnibook::android_bridge::{AndroidBridgeClient, AndroidBridgeConfig};
use omnibook::library::default_state_path_from_env;
use omnibook::model::{
    Block, Book, BookFormat, BookMetadata, Chapter, PageImage, ViewMode, VisualPageRef,
    VisualPageSource,
};
use omnibook::ui::mobile_layout::{
    apply_pinch_zoom, default_reader_view_mode, home_content_max_width, shelf_columns,
    visual_page_display_size, visual_render_dpi, SafeInsets, ViewportClass,
};
use omnibook::ui::{AppScreen, OmniBookApp};

fn sample_text_book() -> Book {
    Book {
        source_path: PathBuf::from("novela.epub"),
        format: BookFormat::Epub,
        metadata: BookMetadata {
            title: "Novela de Prueba".to_owned(),
            ..Default::default()
        },
        chapters: vec![Chapter {
            title: "Capítulo 1".to_owned(),
            page_index: None,
            blocks: vec![Block::Paragraph("Texto legible en celular.".to_owned())],
        }],
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    }
}

fn sample_pdf_book() -> Book {
    Book {
        source_path: PathBuf::from("apunte.pdf"),
        format: BookFormat::Pdf,
        metadata: BookMetadata {
            title: "Apunte PDF".to_owned(),
            ..Default::default()
        },
        chapters: Vec::new(),
        visual_pages: vec![VisualPageRef {
            label: "Página 1".to_owned(),
            source: VisualPageSource::InMemory(PageImage {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            }),
        }],
        toc: Vec::new(),
        preferred_view: ViewMode::VisualPages,
        warnings: Vec::new(),
    }
}

#[test]
fn viewport_classification_and_mobile_defaults_match_screen_width() {
    assert_eq!(ViewportClass::from_width(360.0), ViewportClass::Compact);
    assert_eq!(ViewportClass::from_width(412.0), ViewportClass::Compact);
    assert_eq!(ViewportClass::from_width(639.0), ViewportClass::Compact);
    assert_eq!(ViewportClass::from_width(640.0), ViewportClass::Desktop);
    assert_eq!(ViewportClass::from_width(1200.0), ViewportClass::Desktop);

    let text_book = sample_text_book();
    let pdf_book = sample_pdf_book();

    assert_eq!(
        default_reader_view_mode(ViewportClass::Compact, &text_book),
        ViewMode::ReflowText
    );
    assert_eq!(
        default_reader_view_mode(ViewportClass::Compact, &pdf_book),
        ViewMode::VisualPages
    );
    assert_eq!(
        default_reader_view_mode(ViewportClass::Desktop, &text_book),
        ViewMode::VirtualBook
    );
    assert_eq!(
        default_reader_view_mode(ViewportClass::Desktop, &pdf_book),
        ViewMode::VirtualBook
    );

    assert!(home_content_max_width(360.0) <= 360.0);
    assert!(home_content_max_width(390.0) >= 340.0);
    assert_eq!(shelf_columns(390.0), 2);
    assert_eq!(shelf_columns(260.0), 1);
    assert_eq!(shelf_columns(1040.0), 5);
}

#[test]
fn compact_home_renders_bottom_nav_without_desktop_sidebar_quote() {
    let ctx = egui::Context::default();
    let mut app = OmniBookApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()), None);
    app.screen = AppScreen::Home;

    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(390.0, 844.0))),
        ..Default::default()
    };
    let rendered_text = ctx
        .run(input, |ctx| {
            app.update(ctx, &mut eframe::Frame::_new_kittest());
        })
        .shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        !rendered_text.contains("Jorge Luis Borges"),
        "el panel lateral de escritorio no debe ocupar la pantalla móvil"
    );
    assert!(
        rendered_text.contains("Biblioteca") && rendered_text.contains("Ajustes"),
        "la barra inferior móvil debe ofrecer navegación principal: {rendered_text}"
    );
}

#[test]
fn state_path_prefers_omnibook_data_dir_for_android() {
    let p = default_state_path_from_env(
        Some(Path::new("/data/user/0/com.deivit.omnibook/files")),
        Some(Path::new("/ignored/xdg")),
        Some(Path::new("/ignored/home")),
    );
    assert_eq!(
        p,
        PathBuf::from("/data/user/0/com.deivit.omnibook/files/omnibook/state.json")
    );
}

#[test]
fn android_bridge_client_handles_auth_picking_incoming_and_pdf_render() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().expect("local addr").port();
    let token = "secreto-test-123".to_owned();
    let server_token = token.clone();

    let server = thread::spawn(move || {
        for _ in 0..5 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut line = String::new();
            let mut reader = BufReader::new(stream.try_clone().expect("clone"));
            reader.read_line(&mut line).expect("read line");
            let req: serde_json::Value = serde_json::from_str(line.trim()).expect("valid json");
            let resp = if req["token"] != server_token {
                serde_json::json!({"ok": false, "error": "unauthorized"})
            } else {
                match req["op"].as_str().unwrap_or("") {
                    "pick_books" => serde_json::json!({
                        "ok": true,
                        "paths": ["/data/books/a.epub", "/data/books/b.pdf"]
                    }),
                    "poll_incoming" => serde_json::json!({
                        "ok": true,
                        "paths": ["/data/books/shared.pdf"]
                    }),
                    "pdf_page_count" => serde_json::json!({
                        "ok": true,
                        "pages": 14
                    }),
                    "render_pdf_page" => {
                        let out_png = req["out_png"].as_str().expect("out_png");
                        let mut img = RgbaImage::new(2, 2);
                        for p in img.pixels_mut() {
                            *p = Rgba([12, 34, 56, 255]);
                        }
                        img.save_with_format(out_png, ImageFormat::Png)
                            .expect("save png");
                        serde_json::json!({"ok": true, "pages": 14})
                    }
                    _ => serde_json::json!({"ok": false, "error": "unknown op"}),
                }
            };
            let mut out = serde_json::to_string(&resp).expect("serialize");
            out.push('\n');
            stream.write_all(out.as_bytes()).expect("write resp");
        }
    });

    let bad_client = AndroidBridgeClient::new(AndroidBridgeConfig {
        port,
        token: "wrong".to_owned(),
    });
    assert!(bad_client.poll_incoming_books().is_err());

    let client = AndroidBridgeClient::new(AndroidBridgeConfig { port, token });
    let picked = client.pick_books(true).expect("pick books");
    assert_eq!(
        picked,
        vec![
            PathBuf::from("/data/books/a.epub"),
            PathBuf::from("/data/books/b.pdf")
        ]
    );

    let incoming = client.poll_incoming_books().expect("poll incoming");
    assert_eq!(incoming, vec![PathBuf::from("/data/books/shared.pdf")]);

    assert_eq!(
        client.pdf_page_count(Path::new("/data/books/b.pdf")),
        Some(14)
    );

    let rendered = client
        .render_pdf_page(Path::new("/data/books/b.pdf"), 1, 150)
        .expect("render pdf");
    assert_eq!(rendered.width, 2);
    assert_eq!(rendered.height, 2);
    assert_eq!(&rendered.rgba[0..4], &[12, 34, 56, 255]);

    server.join().expect("server join");
}

#[test]
fn safe_insets_and_pinch_zoom_prevent_clipping_and_overlap() {
    let insets = SafeInsets::from_values(Some("32.5"), Some("48"));
    assert_eq!(insets.top, 32.5);
    assert_eq!(insets.bottom, 48.0);

    let clamped = SafeInsets::from_values(Some("-10"), Some("999"));
    assert_eq!(clamped.top, 0.0);
    assert_eq!(clamped.bottom, 160.0);

    // A 1200x1600 PDF page on a 390pt phone screen must fit width at 1.0x zoom.
    let fitted = visual_page_display_size(1200, 1600, 390.0, 1.0, true);
    assert!((fitted.x - 390.0).abs() < 0.5);
    assert!((fitted.y - 520.0).abs() < 0.5);

    // Pinching to 1.5x scales smoothly from the fitted width.
    let zoomed = visual_page_display_size(1200, 1600, 390.0, 1.5, true);
    assert!((zoomed.x - 585.0).abs() < 0.5);

    assert_eq!(apply_pinch_zoom(1.0, 1.25), 1.25);
    assert_eq!(apply_pinch_zoom(3.5, 2.0), 4.0);
    assert_eq!(apply_pinch_zoom(0.6, 0.5), 0.5);
}

#[test]
fn visual_render_dpi_uses_discrete_buckets_for_smooth_zoom() {
    assert_eq!(visual_render_dpi(0.8), 144);
    assert_eq!(visual_render_dpi(1.0), 144);
    assert_eq!(visual_render_dpi(1.2), 144);
    assert_eq!(visual_render_dpi(1.5), 216);
    assert_eq!(visual_render_dpi(2.0), 216);
    assert_eq!(visual_render_dpi(2.5), 288);
    assert_eq!(visual_render_dpi(4.0), 288);
}
