mod empty;
pub(super) use empty::empty_shelf;

use std::path::PathBuf;

use egui::{Align2, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

use super::{
    controls::{panel, primary},
    mobile_layout::ViewportClass,
};
use crate::library::LibraryState;
use crate::study::NoteColor;
use crate::ui::book_cover_art::{book_binding_style, shade_color, truncate_chars};
use crate::ui::bookshelf_3d::ShelfAction;
pub use crate::ui::home_settings::{format_grid_layout, render_settings_view, render_stats_view};
use crate::ui::home_sidebar::HomeSection;
use crate::ui::theme::{note_color_visuals, serif_font, ThemePalette};

pub(super) fn no_results(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    filter: &mut String,
    collection: &mut Option<String>,
) {
    let short = super::controls::short_landscape(ui.ctx());
    ui.add_space(if short { 6. } else { 26. });
    let hint = |ui: &mut Ui| {
        ui.label(RichText::new("Sin resultados").font(serif_font(23.)));
        ui.label(RichText::new("Probá con otro título, autor o formato.").color(pal.muted));
    };
    let clear = |ui: &mut Ui| ui.add(primary("Borrar búsqueda", pal)).clicked();
    let clicked = if short {
        ui.columns(2, |cols| {
            cols[0].vertical_centered(hint);
            cols[1].vertical_centered(clear).inner
        })
    } else {
        ui.vertical_centered(|ui| {
            hint(ui);
            ui.add_space(6.);
            clear(ui)
        })
        .inner
    };
    if clicked {
        filter.clear();
        if super::bookshelf_3d::matching_books(library, "", collection.as_deref()).is_empty() {
            *collection = None;
        }
    }
}

pub fn render_collections_strip(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    let cols = library.collections_summary();
    if cols.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new("★").size(14.0).color(pal.accent));
        ui.label(
            RichText::new("Colecciones")
                .font(serif_font(19.0))
                .color(pal.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let link = egui::Button::new(RichText::new("Ver todas").size(12.5).color(pal.muted))
                .frame(false);
            if ui.add(link).clicked() {
                *section = HomeSection::Collections;
            }
        });
    });
    ui.add_space(10.0);
    let top_cols: Vec<(String, usize)> = cols.into_iter().take(4).collect();
    render_collection_grid(ui, pal, &top_cols, active_collection, section);
}

pub fn render_collections_view(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    render_heading(ui, pal, "Colecciones", "Tus libros agrupados por carpeta.");
    let cols = library.collections_summary();
    if cols.is_empty() {
        ui.label(
            RichText::new("Cuando importes libros, verás sus colecciones acá.").color(pal.muted),
        );
        return;
    }
    render_collection_grid(ui, pal, &cols, active_collection, section);
}

fn render_collection_grid(
    ui: &mut Ui,
    pal: ThemePalette,
    cols: &[(String, usize)],
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    let gap = 14.0_f32;
    let avail = ui.available_width().max(225.0);
    let per_row = ((avail + gap) / (225.0 + gap)).floor().clamp(1.0, 4.0) as usize;
    let width = (avail - gap * (per_row - 1) as f32) / per_row as f32;
    for row in cols.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (name, count) in row {
                render_collection_card(ui, pal, name, *count, width, active_collection, section);
            }
        });
        ui.add_space(gap);
    }
}

pub fn render_bookmarks_view(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    action: &mut Option<ShelfAction>,
) {
    render_heading(
        ui,
        pal,
        "Marcadores",
        if library.recent.iter().any(|b| !b.bookmarks.is_empty()) {
            "Tocá un marcador para retomar la lectura."
        } else {
            "Todavía no tenés marcadores."
        },
    );
    let mut any = false;
    for book in &library.recent {
        if book.bookmarks.is_empty() {
            continue;
        }
        any = true;
        ui.label(
            RichText::new(&book.title)
                .font(serif_font(18.))
                .color(pal.text),
        );
        for bm in &book.bookmarks {
            let card = panel(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.style_mut().interaction.selectable_labels = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 20.;
                    let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
                    super::home_sidebar::draw_nav_icon(
                        ui.painter(),
                        icon,
                        HomeSection::Bookmarks,
                        pal.accent,
                    );
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&bm.label).size(16.).color(pal.text));
                        ui.label(
                            RichText::new(format!(
                                "Capítulo {} · Página {}",
                                bm.chapter_index + 1,
                                bm.page_index + 1
                            ))
                            .size(13.)
                            .color(pal.muted),
                        );
                    });
                });
            });
            if card_clicked(card.response, &bm.label) {
                *action = Some(ShelfAction::OpenBookAt {
                    path: book.path.clone().into(),
                    chapter_index: bm.chapter_index,
                    page_index: bm.page_index,
                    block_index: None,
                });
            }
        }
        ui.add_space(10.);
    }
    if !any {
        let msg = if ViewportClass::from_screen(ui.ctx()).is_compact() {
            "Para guardar tu lugar, abrí un libro y elegí «Guardar marcador» en Vista."
        } else {
            "Usá la estrella o Ctrl+B mientras leés para guardar tu lugar."
        };
        ui.label(RichText::new(msg).size(15.).color(pal.muted));
        ui.add_space(12.);
    }
}

fn card_clicked(response: egui::Response, label: &str) -> bool {
    let r = response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    r.clicked()
}

pub(super) fn note_filters(ui: &mut Ui, pal: ThemePalette, filter: &mut Option<NoteColor>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding.x = 5.;
        ui.spacing_mut().item_spacing.x = 3.;
        ui.selectable_value(filter, None, RichText::new("Todas").size(13.));
        for color in NoteColor::ALL {
            let (bar, _) = note_color_visuals(color, pal.dark_mode);
            let response = ui.selectable_value(
                filter,
                Some(color),
                RichText::new(color.label()).size(13.).color(pal.text),
            );
            let r = response.rect.shrink2(egui::vec2(7., 3.));
            ui.painter()
                .line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(2_f32, bar));
        }
    });
}

pub fn render_notes_view(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
    filter: &mut Option<NoteColor>,
    action: &mut Option<ShelfAction>,
) {
    render_heading(
        ui,
        pal,
        "Cuaderno de notas",
        if library
            .recent
            .iter()
            .any(|b| b.notes.iter().any(|n| filter.is_none_or(|f| f == n.color)))
        {
            "Tocá una nota para abrir el libro en ese lugar."
        } else {
            ""
        },
    );
    if library.recent.iter().all(|b| b.notes.is_empty()) {
        let msg = if ViewportClass::from_screen(ui.ctx()).is_compact() {
            "Para escribir tu primera nota, abrí un libro y elegí «Nueva nota» en Vista."
        } else {
            "Usá Ctrl+N mientras leés para escribir tu primera nota."
        };
        ui.label(RichText::new(msg).size(15.).color(pal.muted));
        ui.add_space(12.);
        return;
    }
    note_filters(ui, pal, filter);
    ui.add_space(6.);
    let mut any = false;
    for book in &library.recent {
        let mut items = book
            .notes
            .iter()
            .rev()
            .filter(|n| filter.is_none_or(|f| f == n.color))
            .peekable();
        if items.peek().is_none() {
            continue;
        }
        any = true;
        ui.label(
            RichText::new(&book.title)
                .font(serif_font(18.))
                .color(pal.text),
        );
        for item in items {
            let (bar, _) = note_color_visuals(item.color, pal.dark_mode);
            let card = panel(pal).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.style_mut().interaction.selectable_labels = false;
                ui.label(
                    RichText::new(format!(
                        "{}  ·  Cap. {}  ·  Pág. {}",
                        item.color.label(),
                        item.chapter_index + 1,
                        item.page_index + 1
                    ))
                    .size(13.)
                    .color(pal.accent),
                );
                if !item.note.trim().is_empty() {
                    ui.label(RichText::new(&item.note).size(15.).color(pal.text));
                }
                if !item.quote.trim().is_empty() {
                    ui.label(
                        RichText::new(format!("“{}”", truncate_chars(&item.quote, 150)))
                            .font(serif_font(14.))
                            .color(pal.muted),
                    );
                }
            });
            let r = card.response.rect.shrink2(egui::vec2(1., 12.));
            let stripe = Rect::from_min_max(r.min, Pos2::new(r.left() + 4., r.bottom()));
            ui.painter().rect_filled(stripe, 2., bar);
            if card_clicked(card.response, &format!("Ir a la nota de {}", book.title)) {
                *action = Some(ShelfAction::OpenBookAt {
                    path: PathBuf::from(&book.path),
                    chapter_index: item.chapter_index,
                    page_index: item.page_index,
                    block_index: item.block_index,
                });
            }
            ui.add_space(4.);
        }
        ui.add_space(6.);
    }
    if !any {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("No hay notas con esta etiqueta.")
                    .size(15.)
                    .color(pal.muted),
            );
            if ui.add(primary("Ver todas", pal)).clicked() {
                *filter = None;
            }
        });
    }
}

fn render_collection_card(
    ui: &mut Ui,
    pal: ThemePalette,
    name: &str,
    count: usize,
    width: f32,
    active_collection: &mut Option<String>,
    section: &mut HomeSection,
) {
    let style = book_binding_style(name);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 84.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let fill = if resp.hovered() {
        pal.accent_soft
    } else {
        pal.surface
    };
    let stroke = if resp.hovered() {
        pal.accent
    } else {
        pal.border
    };
    p.rect_filled(rect, 9.0, fill);
    p.rect_stroke(
        rect,
        9.0,
        Stroke::new(1.0_f32, stroke),
        egui::StrokeKind::Inside,
    );

    let swatch = Rect::from_min_max(
        rect.left_top() + Vec2::new(4.0, 4.0),
        Pos2::new(rect.left() + 64.0, rect.bottom() - 4.0),
    );
    p.rect_filled(swatch, 6.0, shade_color(style.cover_bg, 0.9));
    let motif = style.motif_color;
    for (x, height) in [(-12., 31.), (-3., 40.), (7., 28.)] {
        let book = Rect::from_min_size(
            swatch.center() + Vec2::new(x, 19. - height),
            Vec2::new(6., height),
        );
        p.rect_filled(book, 1., motif);
        p.hline(
            book.x_range(),
            book.bottom() - 5.,
            Stroke::new(1_f32, style.cover_bg),
        );
    }
    let tx = swatch.right() + 14.;
    let mut job = egui::text::LayoutJob::simple(
        name.into(),
        serif_font(16.),
        pal.text,
        rect.right() - tx - 12.,
    );
    job.wrap.max_rows = 2;
    let title = p.layout_job(job);
    p.galley(
        Pos2::new(tx, rect.center().y - title.size().y * 0.5 - 11.),
        title,
        pal.text,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let sub = if count == 1 {
        "1 libro".to_owned()
    } else {
        format!("{count} libros")
    };
    p.text(
        Pos2::new(tx, rect.center().y + 21.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(13.),
        pal.muted,
    );

    if resp.clicked() {
        *active_collection = Some(name.to_owned());
        *section = HomeSection::Library;
    }
}

pub(crate) fn render_heading(ui: &mut Ui, pal: ThemePalette, title: &str, subtitle: &str) {
    let short = ui.ctx().screen_rect().height() < 500.;
    ui.label(
        RichText::new(title)
            .font(serif_font(if short { 22. } else { 26. }))
            .color(pal.text),
    );
    if !short && !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).size(14.).color(pal.muted));
    }
    ui.add_space(if short { 3. } else { 10. });
}
