use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Rect, RichText, Sense, Stroke, Ui};

use super::{
    book_cover_art::{book_binding_style, paint_geometric_cover},
    bookshelf_3d::{matching_books, HomeViewState, ShelfAction},
    controls::{panel, primary, touch_spacing, TOUCH},
    home_sidebar::{draw_emblem, paint_search_icon},
    page_cache::PageTextureCache,
    theme::{serif_font, ThemePalette},
};
use crate::library::{cover_cache_dir, LibraryState, RecentBook};

pub(super) fn library_view(
    ui: &mut Ui,
    pal: ThemePalette,
    cache: &mut PageTextureCache,
    library: &LibraryState,
    state: HomeViewState<'_>,
) -> Option<ShelfAction> {
    let mut action = None;
    let empty = library.recent.is_empty();
    let wide = ui.available_width() >= 590.;
    touch_spacing(ui);
    ui.horizontal(|ui| {
        let (logo, _) = ui.allocate_exact_size(vec2(27., TOUCH), Sense::hover());
        draw_emblem(ui.painter(), logo.left_center(), pal);
        ui.label(
            RichText::new("OmniBook")
                .font(serif_font(23.))
                .color(pal.text),
        );
        if !empty {
            if wide {
                let w = ui.available_width() - 110.;
                ui.allocate_ui(vec2(w, TOUCH), |ui| search(ui, pal, state.filter));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(primary("+ Importar", pal)).clicked() {
                    action = Some(ShelfAction::LoadBooks);
                }
            });
        }
    });
    if empty {
        return super::home_sections::empty_shelf(ui, pal);
    }
    if !wide {
        ui.add_space(5.);
        search(ui, pal, state.filter);
    }
    if let Some(collection) = state.active_collection.as_deref() {
        let clear = ui
            .horizontal(|ui| {
                let width = (ui.available_width() - 90.).max(70.);
                ui.add_sized(
                    [width, TOUCH],
                    egui::Label::new(RichText::new(collection).color(pal.accent).size(16.))
                        .truncate(),
                );
                ui.button("Ver todos").clicked()
            })
            .inner;
        if clear {
            *state.active_collection = None;
        }
    }
    let mut visible = matching_books(library, state.filter, state.active_collection.as_deref());
    let filtering = !state.filter.trim().is_empty();
    if visible.is_empty() {
        super::home_sections::no_results(ui, pal, library, state.filter, state.active_collection);
        return action;
    }

    if !filtering && state.active_collection.is_none() {
        if let Some(i) = visible.iter().position(|b| {
            b.progress_percent() != Some(100) && (b.chapter_index > 0 || b.page_index > 0)
        }) {
            let book = visible.remove(i);
            if !wide {
                heading(ui, pal, "Seguir leyendo");
            }
            action = featured(ui, pal, cache, book).or(action);
        }
    }
    if !visible.is_empty() {
        if filtering {
            ui.horizontal(|ui| {
                heading(ui, pal, "Resultados");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Borrar búsqueda").clicked() {
                        state.filter.clear();
                    }
                });
            });
        } else if state.active_collection.is_none() {
            heading(
                ui,
                pal,
                if visible.len() == library.recent.len() {
                    "Mis libros"
                } else {
                    "Otros libros"
                },
            );
        }
        let gap = 16.;
        let cols = ((ui.available_width() + gap) / 158.).floor().clamp(2., 5.) as usize;
        let width = (ui.available_width() - (cols - 1) as f32 * gap) / cols as f32;
        for row in visible.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for book in row {
                    action = tile(ui, pal, cache, book, width).or(action.take());
                }
            });
            ui.add_space(12.);
        }
    }
    action
}

fn heading(ui: &mut Ui, pal: ThemePalette, text: &str) {
    ui.add_space(12.);
    ui.label(RichText::new(text).font(serif_font(21.)).color(pal.text));
    ui.add_space(3.);
}

fn search(ui: &mut Ui, pal: ThemePalette, filter: &mut String) {
    Frame::new()
        .fill(pal.surface)
        .corner_radius(14.)
        .stroke(Stroke::new(1_f32, pal.border))
        .inner_margin(egui::Margin::symmetric(13, 0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                paint_search_icon(ui, pal.muted);
                let field = egui::TextEdit::singleline(filter)
                    .font(FontId::proportional(14.))
                    .desired_width(ui.available_width() - 8.)
                    .frame(false)
                    .margin(egui::Margin::symmetric(3, 14))
                    .hint_text(
                        RichText::new("Buscar por título, autor o formato").color(pal.muted),
                    );
                ui.add(field);
            });
        });
}

fn cover(ui: &Ui, cache: &mut PageTextureCache, book: &RecentBook, rect: Rect) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    for (offset, opacity) in [(6., 13), (3., 24), (1., 40)] {
        p.rect_filled(
            rect.translate(vec2(offset * 0.45, offset))
                .expand(offset * 0.27),
            3.,
            Color32::from_black_alpha(opacity),
        );
    }
    if let Some((id, [w, h])) = cache.get_or_reload_cover(ui.ctx(), &cover_cache_dir(), &book.path)
    {
        let fitted = super::virtual_book_leaf::fit_aspect_rect(rect, w, h);
        p.rect_filled(rect, 2., book_binding_style(&book.path).cover_bg);
        p.image(
            id,
            fitted,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
    } else {
        let front = [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
        paint_geometric_cover(
            p,
            front,
            &book.title,
            book.author.as_deref(),
            book_binding_style(&book.path),
        );
    }
    for (x, fill) in [
        (0., Color32::from_black_alpha(45)),
        (2., Color32::from_white_alpha(42)),
        (4., Color32::from_black_alpha(27)),
    ] {
        p.rect_filled(
            Rect::from_min_size(rect.left_top() + vec2(x, 0.), vec2(1.5, rect.height())),
            0.,
            fill,
        );
    }
}

fn featured(
    ui: &mut Ui,
    pal: ThemePalette,
    cache: &mut PageTextureCache,
    book: &RecentBook,
) -> Option<ShelfAction> {
    let mut action = None;
    let wide = ui.available_width() >= 590.;
    let margin = if wide { 8 } else { 14 };
    panel(pal).inner_margin(margin).show(ui, |ui| {
        let width = ui.available_width();
        let cover_w = if wide {
            72.
        } else {
            (width * 0.32).clamp(84., 113.)
        };
        let cover_size = vec2(cover_w, cover_w * 1.46);
        let layout = egui::Layout::left_to_right(if wide {
            egui::Align::Center
        } else {
            egui::Align::Min
        });
        ui.allocate_ui_with_layout(vec2(width, cover_size.y), layout, |ui| {
            let (r, tap) = ui.allocate_exact_size(cover_size, Sense::click());
            cover(ui, cache, book, r);
            tap.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &book.title)
            });
            if tap
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                action = Some(ShelfAction::OpenBook(book.path.clone().into()));
            }
            ui.add_space(if wide { 12. } else { 3. });
            let text_width = ui.available_width() - if wide { 210. } else { 0. };
            ui.vertical(|ui| {
                ui.set_width(text_width);
                if wide {
                    ui.add_space(10.);
                }
                ui.add(
                    egui::Label::new(
                        RichText::new(&book.title)
                            .font(serif_font(19.))
                            .color(pal.text),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(RichText::new(byline(book)).size(14.).color(pal.muted))
                        .truncate(),
                );
                if let Some(pct) = book.progress_percent() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().interact_size.y = 18.;
                        ui.visuals_mut().extreme_bg_color = pal.accent_soft;
                        ui.add(
                            egui::ProgressBar::new(pct as f32 / 100.)
                                .fill(pal.accent)
                                .desired_width(ui.available_width() - 46.)
                                .desired_height(5.),
                        );
                        ui.label(RichText::new(format!("{pct}%")).color(pal.accent).size(14.));
                    });
                } else {
                    ui.label(
                        RichText::new(format!("Capítulo {}", book.chapter_index + 1))
                            .color(pal.accent),
                    );
                }
                if !wide {
                    ui.horizontal(|ui| featured_actions(ui, book, pal, &mut action));
                }
            });
            if wide {
                featured_actions(ui, book, pal, &mut action);
            }
        });
    });
    action
}

fn featured_actions(
    ui: &mut Ui,
    book: &RecentBook,
    pal: ThemePalette,
    action: &mut Option<ShelfAction>,
) {
    ui.spacing_mut().button_padding.x = 5.;
    let width = ui.available_width() - TOUCH - ui.spacing().item_spacing.x;
    if ui
        .add_sized([width, TOUCH], primary("Continuar", pal))
        .clicked()
    {
        *action = Some(ShelfAction::OpenBook(book.path.clone().into()));
    }
    if ui
        .add_sized([TOUCH, TOUCH], egui::Button::new("Más").frame(false))
        .clicked()
    {
        *action = Some(ShelfAction::RemoveBook(book.path.clone().into()));
    }
}

fn byline(book: &RecentBook) -> String {
    book.author
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| book.format_ext.to_uppercase())
}

fn tile(
    ui: &mut Ui,
    pal: ThemePalette,
    cache: &mut PageTextureCache,
    book: &RecentBook,
    width: f32,
) -> Option<ShelfAction> {
    let h = width * 1.42;
    let (r, open) = ui.allocate_exact_size(vec2(width, h + 108.), Sense::click());
    if !ui.is_rect_visible(r) {
        return None;
    }
    let face = Rect::from_min_size(r.min, vec2(width, h));
    cover(ui, cache, book, face);
    open.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &book.title));
    let title = pos2(r.left(), face.bottom() + 11.);
    let p = ui.painter();
    let mut job =
        egui::text::LayoutJob::simple(book.title.clone(), serif_font(15.), pal.text, width);
    job.wrap.max_rows = 2;
    let galley = p.layout_job(job);
    let y = title.y + galley.size().y;
    p.galley(title, galley, pal.text);
    let mut author =
        egui::text::LayoutJob::simple(byline(book), FontId::proportional(13.), pal.muted, width);
    author.wrap.max_rows = 1;
    p.galley(pos2(r.left(), y + 2.), p.layout_job(author), pal.muted);
    let info = if let Some(pct) = book.progress_percent() {
        format!("{} · {pct}%", book.format_ext.to_uppercase())
    } else if book.author.is_some() {
        book.format_ext.to_uppercase()
    } else {
        String::new()
    };
    p.text(
        pos2(r.left(), r.bottom() - 24.),
        Align2::LEFT_CENTER,
        info,
        FontId::proportional(12.),
        pal.accent,
    );
    let more = Rect::from_min_size(r.right_bottom() - vec2(TOUCH, TOUCH), vec2(TOUCH, TOUCH));
    let options = ui.interact(
        more,
        ui.make_persistent_id(("book_actions", &book.path)),
        Sense::click(),
    );
    options.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!("Más opciones de {}", book.title),
        )
    });
    if options.hovered() || options.has_focus() {
        p.rect_filled(more, 10., pal.accent_soft);
    }
    p.text(
        more.center(),
        Align2::CENTER_CENTER,
        "Más",
        FontId::proportional(14.),
        pal.muted,
    );
    if options.clicked() {
        return Some(ShelfAction::RemoveBook(book.path.clone().into()));
    }
    if open
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        return Some(ShelfAction::OpenBook(book.path.clone().into()));
    }
    None
}
