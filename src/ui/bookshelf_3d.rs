use std::collections::HashSet;
use std::path::{Path, PathBuf};

use egui::{Align2, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, Ui, Vec2};

use crate::library::{LibraryState, ReaderTheme, RecentBook};
use crate::study::NoteColor;
use crate::ui::bookshelf_card::{paint_3d_book_card, paint_shelf_plank, shelf_colors, ShelfColors};
use crate::ui::home_sections::{
    render_bookmarks_view, render_collections_strip, render_collections_view, render_notes_view,
    render_settings_view, render_stats_view,
};
use crate::ui::home_sidebar::{paint_diamond_rule, paint_search_icon, HomeSection};
use crate::ui::page_cache::PageTextureCache;
use crate::ui::theme::{serif_font, theme_label, ThemePalette, ALL_THEMES};

#[derive(Debug, Clone)]
pub enum ShelfAction {
    LoadBooks,
    LoadFolder,
    OpenBook(PathBuf),
    OpenBookAt {
        path: PathBuf,
        chapter_index: usize,
        page_index: usize,
    },
    RemoveBook(PathBuf),
    ThemeChanged(ReaderTheme),
    SettingsChanged,
}

pub struct HomeViewState<'a> {
    pub section: &'a mut HomeSection,
    pub filter: &'a mut String,
    pub active_collection: &'a mut Option<String>,
    pub notes_filter: &'a mut Option<NoteColor>,
    pub pending_covers: &'a HashSet<PathBuf>,
}

pub fn render_bookshelf_home(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    library: &mut LibraryState,
    state: HomeViewState<'_>,
) -> Option<ShelfAction> {
    let mut action = None;
    let sc = shelf_colors(library.theme);

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let max_w = 1040.0_f32.min(ui.available_width() - 36.0).max(360.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(max_w);
                ui.add_space(14.0);
                render_top_search_bar(ui, pal, library.theme, state.filter, &mut action);
                ui.add_space(18.0);

                match *state.section {
                    HomeSection::Library => {
                        render_library_canvas(
                            ui,
                            ctx,
                            cache,
                            pal,
                            &sc,
                            library,
                            state.filter,
                            state.active_collection,
                            state.section,
                            state.pending_covers,
                            &mut action,
                        );
                    }
                    HomeSection::Collections => {
                        render_collections_view(
                            ui,
                            pal,
                            library,
                            state.active_collection,
                            state.section,
                        );
                    }
                    HomeSection::Bookmarks => {
                        render_bookmarks_view(ui, pal, library, &mut action);
                    }
                    HomeSection::Notes => {
                        render_notes_view(ui, pal, library, state.notes_filter, &mut action);
                    }
                    HomeSection::Stats => {
                        render_stats_view(ui, pal, library);
                    }
                    HomeSection::Settings => {
                        if render_settings_view(
                            ui,
                            pal,
                            &mut library.theme,
                            &mut library.font_size,
                            &mut action,
                        ) {
                            action = Some(ShelfAction::SettingsChanged);
                        }
                    }
                }
                ui.add_space(28.0);
            });
        });

    action
}

fn render_top_search_bar(
    ui: &mut Ui,
    pal: ThemePalette,
    current_theme: ReaderTheme,
    filter: &mut String,
    action: &mut Option<ShelfAction>,
) {
    ui.horizontal(|ui| {
        let search_w = (ui.available_width() - 180.0).clamp(180.0, 460.0);
        ui.add_space(((ui.available_width() - search_w - 140.0) * 0.5).max(0.0));
        egui::Frame::new()
            .fill(pal.surface)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(18.0)
            .inner_margin(egui::Margin::symmetric(14, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    paint_search_icon(ui, pal.muted);
                    ui.add(
                        egui::TextEdit::singleline(filter)
                            .frame(false)
                            .desired_width((search_w - 42.0).max(120.0))
                            .hint_text("Buscar en tu biblioteca..."),
                    );
                    if !filter.is_empty()
                        && ui
                            .add(
                                egui::Button::new(RichText::new("×").color(pal.muted)).frame(false),
                            )
                            .clicked()
                    {
                        filter.clear();
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut next_theme = current_theme;
            egui::ComboBox::from_id_salt("home_theme_pill")
                .width(102.0)
                .selected_text(theme_label(current_theme))
                .show_ui(ui, |ui| {
                    for t in ALL_THEMES {
                        ui.selectable_value(&mut next_theme, t, theme_label(t));
                    }
                });
            if next_theme != current_theme {
                *action = Some(ShelfAction::ThemeChanged(next_theme));
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_library_canvas(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    sc: &ShelfColors,
    library: &LibraryState,
    filter: &str,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
    pending_covers: &HashSet<PathBuf>,
    action: &mut Option<ShelfAction>,
) {
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("OmniBook")
                .font(serif_font(34.0))
                .color(pal.text),
        );
        ui.label(
            RichText::new("Tu biblioteca digital, sin límites.")
                .font(serif_font(14.5))
                .italics()
                .color(pal.muted),
        );
        ui.add_space(6.0);
        paint_diamond_rule(ui, 180.0, pal.border, pal.accent);
    });
    ui.add_space(16.0);

    if let Some(col_name) = active_collection.clone() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Colección: {col_name}"))
                    .font(serif_font(15.0))
                    .color(pal.accent),
            );
            if ui.small_button("× Ver toda la biblioteca").clicked() {
                *active_collection = None;
            }
        });
        ui.add_space(8.0);
    }

    if library.recent.is_empty() {
        render_empty_shelf(ui, pal, sc, action);
        return;
    }

    let needle = filter.trim().to_lowercase();
    let visible: Vec<&RecentBook> = library
        .recent
        .iter()
        .filter(|b| {
            let col_ok = active_collection
                .as_deref()
                .is_none_or(|c| b.collection_name() == c);
            let txt_ok = needle.is_empty()
                || b.title.to_lowercase().contains(&needle)
                || b.format_ext.to_lowercase().contains(&needle)
                || b.collection_name().to_lowercase().contains(&needle)
                || b.author
                    .as_deref()
                    .is_some_and(|a| a.to_lowercase().contains(&needle));
            col_ok && txt_ok
        })
        .collect();

    if visible.is_empty() {
        ui.add_space(28.0);
        ui.label(
            RichText::new("Ningún libro coincide con el filtro actual.")
                .size(15.0)
                .color(pal.muted),
        );
        ui.add_space(28.0);
        return;
    }

    let cols = ((ui.available_width() - 24.0) / 196.0)
        .floor()
        .clamp(2.0, 5.0) as usize;

    let (reading, unread): (Vec<&RecentBook>, Vec<&RecentBook>) = visible
        .into_iter()
        .partition(|b| b.progress_percent().is_some() || b.page_index > 0 || b.chapter_index > 0);

    if !reading.is_empty() {
        render_shelf_group(
            ui,
            ctx,
            cache,
            pal,
            sc,
            "Leyendo y recientes",
            &reading,
            cols,
            pending_covers,
            action,
        );
    }
    if !unread.is_empty() {
        let heading = if reading.is_empty() {
            "Tu Biblioteca"
        } else {
            "Por leer"
        };
        render_shelf_group(
            ui,
            ctx,
            cache,
            pal,
            sc,
            heading,
            &unread,
            cols,
            pending_covers,
            action,
        );
    }

    if active_collection.is_none() && needle.is_empty() {
        ui.add_space(10.0);
        render_collections_strip(ui, pal, library, active_collection, section);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_shelf_group(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    sc: &ShelfColors,
    heading: &str,
    books: &[&RecentBook],
    cols: usize,
    pending_covers: &HashSet<PathBuf>,
    action: &mut Option<ShelfAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(heading)
                .font(serif_font(19.0))
                .color(pal.text),
        );
        ui.label(
            RichText::new(format!("({})", books.len()))
                .size(12.5)
                .color(pal.muted),
        );
    });
    ui.add_space(4.0);
    for row in books.chunks(cols) {
        render_shelf_row(ui, ctx, cache, pal, sc, row, cols, pending_covers, action);
        ui.add_space(16.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_shelf_row(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    pal: ThemePalette,
    sc: &ShelfColors,
    row: &[&RecentBook],
    cols: usize,
    pending_covers: &HashSet<PathBuf>,
    action: &mut Option<ShelfAction>,
) {
    let avail_w = ui.available_width().max(320.0);
    let slot_w = (avail_w / cols as f32).min(214.0);
    let row_h = 314.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::hover());
    let shelf_top_y = row_rect.top() + 226.0;
    paint_shelf_plank(
        ui.painter(),
        row_rect.left(),
        row_rect.right(),
        shelf_top_y,
        sc,
    );

    let total_slots_w = slot_w * row.len() as f32;
    let start_x = row_rect.center().x - total_slots_w * 0.5;
    for (idx, book) in row.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(start_x + idx as f32 * slot_w, row_rect.top()),
            Vec2::new(slot_w, row_h),
        );
        paint_3d_book_card(
            ui,
            ctx,
            cache,
            pal,
            sc,
            book,
            cell,
            shelf_top_y + 10.0,
            pending_covers.contains(Path::new(&book.path)),
            action,
        );
    }
}

fn render_empty_shelf(
    ui: &mut Ui,
    pal: ThemePalette,
    sc: &ShelfColors,
    action: &mut Option<ShelfAction>,
) {
    let shelf_w = ui.available_width().min(680.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(shelf_w, 260.0), Sense::hover());
    paint_shelf_plank(
        ui.painter(),
        rect.left(),
        rect.right(),
        rect.top() + 206.0,
        sc,
    );

    let card_rect = Rect::from_min_size(
        Pos2::new(rect.center().x - 68.0, rect.top() + 14.0),
        Vec2::new(136.0, 198.0),
    );
    let resp = ui.allocate_rect(card_rect, Sense::click());
    let fill = if resp.hovered() {
        pal.accent_soft
    } else {
        pal.surface
    };
    let p = ui.painter();
    let tl = card_rect.left_top();
    let tr = Pos2::new(card_rect.right(), card_rect.top() + 6.0);
    let br = Pos2::new(card_rect.right(), card_rect.bottom() - 6.0);
    let bl = card_rect.left_bottom();
    let spine_tl = tl + Vec2::new(-16.0, 4.0);
    let spine_bl = bl + Vec2::new(-16.0, -3.0);
    p.add(Shape::convex_polygon(
        vec![spine_tl, tl, bl, spine_bl],
        pal.panel_bg,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![tl, tr, br, bl],
        fill,
        Stroke::NONE,
    ));
    for edge in [
        [tl, tr],
        [tr, br],
        [br, bl],
        [bl, tl],
        [spine_tl, tl],
        [spine_bl, bl],
        [spine_tl, spine_bl],
    ] {
        p.add(Shape::dashed_line(
            &edge,
            Stroke::new(1.4_f32, pal.accent),
            6.0,
            4.0,
        ));
    }
    p.text(
        card_rect.center(),
        Align2::CENTER_CENTER,
        "+ Cargar tu\nprimer libro",
        FontId::proportional(14.0),
        pal.accent,
    );
    if resp.clicked() {
        *action = Some(ShelfAction::LoadBooks);
    }
    ui.add_space(10.0);
    if ui.button("+ Importar una carpeta completa").clicked() {
        *action = Some(ShelfAction::LoadFolder);
    }
}
