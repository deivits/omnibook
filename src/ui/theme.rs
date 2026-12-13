use egui::{Color32, CornerRadius, Stroke, Visuals};

use crate::library::ReaderTheme;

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
            bg: Color32::from_rgb(0xF7, 0xF5, 0xF0),
            panel_bg: Color32::from_rgb(0xEF, 0xEC, 0xE4),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            text: Color32::from_rgb(0x18, 0x18, 0x1B),
            muted: Color32::from_rgb(0x52, 0x52, 0x5B),
            accent: Color32::from_rgb(0x1D, 0x4E, 0xD8),
            accent_soft: Color32::from_rgb(0xDB, 0xEA, 0xFE),
            border: Color32::from_rgb(0xD6, 0xD3, 0xCB),
            quote_bg: Color32::from_rgb(0xEF, 0xEC, 0xE4),
            code_bg: Color32::from_rgb(0xE9, 0xE6, 0xDE),
            highlight_bg: Color32::from_rgb(0xFE, 0xF0, 0x8A),
            error_bg: Color32::from_rgb(0xFE, 0xE2, 0xE2),
            error_fg: Color32::from_rgb(0x99, 0x1B, 0x1B),
            dark_mode: false,
        },
        ReaderTheme::Sepia => ThemePalette {
            bg: Color32::from_rgb(0xF4, 0xEC, 0xD8),
            panel_bg: Color32::from_rgb(0xEA, 0xE0, 0xC8),
            surface: Color32::from_rgb(0xFA, 0xF4, 0xE6),
            text: Color32::from_rgb(0x3B, 0x2F, 0x2F),
            muted: Color32::from_rgb(0x6E, 0x5A, 0x4F),
            accent: Color32::from_rgb(0x8B, 0x45, 0x13),
            accent_soft: Color32::from_rgb(0xE6, 0xD2, 0xB5),
            border: Color32::from_rgb(0xD3, 0xC5, 0xAA),
            quote_bg: Color32::from_rgb(0xEB, 0xE1, 0xCA),
            code_bg: Color32::from_rgb(0xE5, 0xDA, 0xC0),
            highlight_bg: Color32::from_rgb(0xFD, 0xE0, 0x47),
            error_bg: Color32::from_rgb(0xF8, 0xD7, 0xDA),
            error_fg: Color32::from_rgb(0x7F, 0x1D, 0x1D),
            dark_mode: false,
        },
        ReaderTheme::Obsidian => ThemePalette {
            bg: Color32::from_rgb(0x11, 0x12, 0x16),
            panel_bg: Color32::from_rgb(0x18, 0x1A, 0x20),
            surface: Color32::from_rgb(0x1F, 0x22, 0x2A),
            text: Color32::from_rgb(0xE5, 0xE5, 0xE7),
            muted: Color32::from_rgb(0x9C, 0xA3, 0xAF),
            accent: Color32::from_rgb(0x60, 0xA5, 0xFA),
            accent_soft: Color32::from_rgb(0x1E, 0x3A, 0x5F),
            border: Color32::from_rgb(0x2C, 0x30, 0x3A),
            quote_bg: Color32::from_rgb(0x19, 0x1C, 0x24),
            code_bg: Color32::from_rgb(0x1C, 0x1F, 0x28),
            highlight_bg: Color32::from_rgb(0x71, 0x3F, 0x12),
            error_bg: Color32::from_rgb(0x45, 0x1A, 0x1A),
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

    let r = CornerRadius::same(6);
    visuals.widgets.noninteractive.bg_fill = pal.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.noninteractive.corner_radius = r;

    visuals.widgets.inactive.bg_fill = pal.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.inactive.corner_radius = r;

    visuals.widgets.hovered.bg_fill = pal.accent_soft;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text);
    visuals.widgets.hovered.corner_radius = r;

    visuals.widgets.active.bg_fill = pal.accent;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = r;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style(style);
}
