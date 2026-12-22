use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};

use crate::library::ReaderTheme;
use crate::study::NoteColor;

pub const SERIF_FAMILY: &str = "serif";

/// Loads a system editorial serif font (`Noto Serif` / `Liberation Serif`) into `egui`.
pub fn install_editorial_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        "/usr/share/fonts/noto/NotoSerif-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationSerif-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSerif.ttf",
        "/system/fonts/NotoSerif-Regular.ttf",
        "/system/fonts/DroidSerif-Regular.ttf",
    ];
    let mut serif_order = Vec::new();
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "omnibook_serif".to_owned(),
                Arc::new(FontData::from_owned(bytes)),
            );
            serif_order.push("omnibook_serif".to_owned());
            break;
        }
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        serif_order.extend(prop.iter().cloned());
    }
    fonts
        .families
        .insert(FontFamily::Name(SERIF_FAMILY.into()), serif_order);
    ctx.set_fonts(fonts);
}

pub fn serif_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SERIF_FAMILY.into()))
}

/// Returns `(accent_bar, subtle_fill)` for an editorial highlight color tuned to the active theme.
pub fn note_color_visuals(color: NoteColor, dark_mode: bool) -> (Color32, Color32) {
    if dark_mode {
        match color {
            NoteColor::Amber => (
                Color32::from_rgb(0xE0, 0xB3, 0x54),
                Color32::from_rgba_unmultiplied(0xE0, 0xB3, 0x54, 34),
            ),
            NoteColor::Sage => (
                Color32::from_rgb(0x5E, 0xA8, 0x82),
                Color32::from_rgba_unmultiplied(0x5E, 0xA8, 0x82, 34),
            ),
            NoteColor::Cobalt => (
                Color32::from_rgb(0x68, 0xA2, 0xEA),
                Color32::from_rgba_unmultiplied(0x68, 0xA2, 0xEA, 36),
            ),
            NoteColor::Rose => (
                Color32::from_rgb(0xD6, 0x72, 0x83),
                Color32::from_rgba_unmultiplied(0xD6, 0x72, 0x83, 36),
            ),
        }
    } else {
        match color {
            NoteColor::Amber => (
                Color32::from_rgb(0xB8, 0x7A, 0x1E),
                Color32::from_rgba_unmultiplied(0xE8, 0xB8, 0x4B, 46),
            ),
            NoteColor::Sage => (
                Color32::from_rgb(0x2F, 0x7A, 0x56),
                Color32::from_rgba_unmultiplied(0x5A, 0xA8, 0x7D, 42),
            ),
            NoteColor::Cobalt => (
                Color32::from_rgb(0x2B, 0x5C, 0xA8),
                Color32::from_rgba_unmultiplied(0x52, 0x87, 0xD6, 40),
            ),
            NoteColor::Rose => (
                Color32::from_rgb(0xA6, 0x42, 0x53),
                Color32::from_rgba_unmultiplied(0xD6, 0x6B, 0x7B, 40),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg: Color32,
    pub panel_bg: Color32,
    pub surface: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub border: Color32,
    pub quote_bg: Color32,
    pub code_bg: Color32,
    pub highlight_bg: Color32,
    pub error_bg: Color32,
    pub error_fg: Color32,
    pub dark_mode: bool,
}

pub fn palette(theme: ReaderTheme) -> ThemePalette {
    match theme {
        ReaderTheme::Paper => ThemePalette {
            bg: Color32::from_rgb(0xF8, 0xF5, 0xEE),
            panel_bg: Color32::from_rgb(0xEF, 0xEA, 0xDF),
            surface: Color32::from_rgb(0xFF, 0xFD, 0xF9),
            text: Color32::from_rgb(0x1E, 0x1A, 0x16),
            muted: Color32::from_rgb(0x63, 0x59, 0x4E),
            accent: Color32::from_rgb(0x8C, 0x5A, 0x2B),
            accent_soft: Color32::from_rgb(0xEC, 0xDF, 0xC9),
            border: Color32::from_rgb(0xD8, 0xCE, 0xBF),
            quote_bg: Color32::from_rgb(0xF0, 0xEA, 0xDE),
            code_bg: Color32::from_rgb(0xEA, 0xE4, 0xD8),
            highlight_bg: Color32::from_rgb(0xFE, 0xF0, 0x8A),
            error_bg: Color32::from_rgb(0xFE, 0xE2, 0xE2),
            error_fg: Color32::from_rgb(0x99, 0x1B, 0x1B),
            dark_mode: false,
        },
        ReaderTheme::Sepia => ThemePalette {
            bg: Color32::from_rgb(0xF3, 0xEB, 0xD7),
            panel_bg: Color32::from_rgb(0xE8, 0xDC, 0xC2),
            surface: Color32::from_rgb(0xFA, 0xF4, 0xE6),
            text: Color32::from_rgb(0x36, 0x29, 0x1E),
            muted: Color32::from_rgb(0x6E, 0x5A, 0x47),
            accent: Color32::from_rgb(0x8B, 0x4A, 0x1B),
            accent_soft: Color32::from_rgb(0xE4, 0xCE, 0xAC),
            border: Color32::from_rgb(0xD1, 0xC1, 0xA3),
            quote_bg: Color32::from_rgb(0xEB, 0xE0, 0xC8),
            code_bg: Color32::from_rgb(0xE5, 0xD9, 0xBE),
            highlight_bg: Color32::from_rgb(0xFD, 0xE0, 0x47),
            error_bg: Color32::from_rgb(0xF8, 0xD7, 0xDA),
            error_fg: Color32::from_rgb(0x7F, 0x1D, 0x1D),
            dark_mode: false,
        },
        ReaderTheme::Obsidian => ThemePalette {
            bg: Color32::from_rgb(0x16, 0x12, 0x0F),
            panel_bg: Color32::from_rgb(0x1F, 0x19, 0x14),
            surface: Color32::from_rgb(0x28, 0x21, 0x1B),
            text: Color32::from_rgb(0xF2, 0xEC, 0xE1),
            muted: Color32::from_rgb(0xAD, 0x9F, 0x8D),
            accent: Color32::from_rgb(0xD9, 0xAE, 0x5F),
            accent_soft: Color32::from_rgb(0x3B, 0x2F, 0x22),
            border: Color32::from_rgb(0x38, 0x2E, 0x25),
            quote_bg: Color32::from_rgb(0x21, 0x1B, 0x16),
            code_bg: Color32::from_rgb(0x24, 0x1E, 0x18),
            highlight_bg: Color32::from_rgb(0x78, 0x54, 0x1B),
            error_bg: Color32::from_rgb(0x45, 0x1A, 0x1A),
            error_fg: Color32::from_rgb(0xFC, 0xA5, 0xA5),
            dark_mode: true,
        },
        ReaderTheme::Botanical => ThemePalette {
            bg: Color32::from_rgb(0x14, 0x30, 0x2B),
            panel_bg: Color32::from_rgb(0x0E, 0x23, 0x1F),
            surface: Color32::from_rgb(0x1A, 0x3B, 0x35),
            text: Color32::from_rgb(0xF3, 0xF4, 0xEF),
            muted: Color32::from_rgb(0x9E, 0xBA, 0xB2),
            accent: Color32::from_rgb(0xFF, 0xD8, 0x4D),
            accent_soft: Color32::from_rgb(0x22, 0x4B, 0x43),
            border: Color32::from_rgb(0x2F, 0x57, 0x4F),
            quote_bg: Color32::from_rgb(0x11, 0x29, 0x24),
            code_bg: Color32::from_rgb(0x12, 0x2B, 0x26),
            highlight_bg: Color32::from_rgb(0x6E, 0x5B, 0x1A),
            error_bg: Color32::from_rgb(0x4A, 0x1D, 0x20),
            error_fg: Color32::from_rgb(0xFC, 0xA5, 0xA5),
            dark_mode: true,
        },
    }
}

pub fn theme_label(theme: ReaderTheme) -> &'static str {
    match theme {
        ReaderTheme::Paper => "Papel",
        ReaderTheme::Sepia => "Sepia",
        ReaderTheme::Obsidian => "Obsidiana",
        ReaderTheme::Botanical => "Bosque",
    }
}

pub const ALL_THEMES: [ReaderTheme; 4] = [
    ReaderTheme::Obsidian,
    ReaderTheme::Botanical,
    ReaderTheme::Sepia,
    ReaderTheme::Paper,
];

pub struct BookColors {
    pub board: Color32,
    pub board_edge: Color32,
    pub paper: Color32,
    pub paper_edge: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub quote_bar: Color32,
    pub code_bg: Color32,
    pub highlight_bg: Color32,
}

pub fn book_colors(theme: ReaderTheme, pal: ThemePalette) -> BookColors {
    let rgb = Color32::from_rgb;
    let (board, board_edge, paper, paper_edge, ink, muted, code_bg) = match theme {
        ReaderTheme::Paper => (
            rgb(0x4E, 0x38, 0x29),
            rgb(0x36, 0x25, 0x1A),
            rgb(0xFC, 0xF9, 0xF1),
            rgb(0xDE, 0xD5, 0xC3),
            rgb(0x1E, 0x1D, 0x1B),
            rgb(0x6B, 0x64, 0x5A),
            rgb(0xEE, 0xE9, 0xDD),
        ),
        ReaderTheme::Sepia => (
            rgb(0x4A, 0x2E, 0x1D),
            rgb(0x30, 0x1D, 0x11),
            rgb(0xF8, 0xF0, 0xDC),
            rgb(0xD3, 0xC3, 0xA4),
            rgb(0x38, 0x2B, 0x22),
            rgb(0x73, 0x5E, 0x4E),
            rgb(0xEC, 0xE0, 0xC6),
        ),
        ReaderTheme::Obsidian => (
            rgb(0x38, 0x2B, 0x21),
            rgb(0x22, 0x1A, 0x14),
            rgb(0x1E, 0x19, 0x15),
            rgb(0x3A, 0x30, 0x27),
            rgb(0xEC, 0xE5, 0xD8),
            rgb(0xA6, 0x99, 0x89),
            rgb(0x28, 0x21, 0x1B),
        ),
        ReaderTheme::Botanical => (
            rgb(0x20, 0x45, 0x3E),
            rgb(0x0E, 0x23, 0x1F),
            rgb(0x13, 0x2B, 0x26),
            rgb(0x2E, 0x54, 0x4C),
            rgb(0xF1, 0xF3, 0xEC),
            rgb(0x9D, 0xB8, 0xB0),
            rgb(0x19, 0x38, 0x32),
        ),
    };
    BookColors {
        board,
        board_edge,
        paper,
        paper_edge,
        ink,
        muted,
        accent: pal.accent,
        quote_bar: pal.accent,
        code_bg,
        highlight_bg: pal.highlight_bg,
    }
}

pub fn apply_theme(ctx: &egui::Context, theme: ReaderTheme) {
    let pal = palette(theme);
    let mut visuals = if pal.dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = pal.bg;
    visuals.window_fill = pal.panel_bg;
    visuals.extreme_bg_color = pal.surface;
    visuals.faint_bg_color = pal.panel_bg;
    visuals.override_text_color = Some(pal.text);
    visuals.selection.bg_fill = pal.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0_f32, pal.accent);

    let r = CornerRadius::same(10);
    visuals.widgets.noninteractive.bg_fill = pal.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.noninteractive.corner_radius = r;

    visuals.widgets.inactive.bg_fill = pal.surface;
    visuals.widgets.inactive.weak_bg_fill = pal.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.inactive.corner_radius = r;

    visuals.widgets.hovered.bg_fill = pal.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = pal.accent_soft;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.hovered.corner_radius = r;

    visuals.widgets.active.bg_fill = pal.accent_soft;
    visuals.widgets.active.weak_bg_fill = pal.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.active.corner_radius = r;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style(style);
}
