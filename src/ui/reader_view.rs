use egui::{Align, Color32, FontId, RichText, ScrollArea, Stroke, Ui};

use crate::library::ReaderTheme;
use crate::model::{Block, Book, ViewMode};
use crate::study::{NoteColor, StudyNote};
use crate::ui::page_cache::{PageLoadStatus, PageTextureCache};
use crate::ui::theme::{note_color_visuals, ThemePalette};
use crate::ui::toolbar::SearchState;
use crate::ui::virtual_book::{render_virtual_book, VirtualBookAction, VirtualBookState};

#[derive(Debug, Clone)]
pub enum ReaderAction {
    GoChapter(usize),
    GoPage(usize),
    SwitchToReflow,
    AnnotateBlock {
        chapter_index: usize,
        block_index: usize,
        quote: String,
    },
    VirtualBook(VirtualBookAction),
}

pub struct ReaderViewParams<'a> {
    pub focus_mode: bool,
    pub pal: ThemePalette,
    pub theme: ReaderTheme,
    pub book: Option<&'a Book>,
    pub loading_book_name: Option<&'a str>,
    pub view_mode: ViewMode,
    pub chapter_index: usize,
    pub page_index: usize,
    pub font_size: f32,
    pub zoom: f32,
    pub fit_width: bool,
    pub search: &'a SearchState,
    pub notes: &'a [StudyNote],
    pub scroll_to_top: &'a mut bool,
    pub scroll_to_block: &'a mut Option<usize>,
    pub virtual_book: &'a mut VirtualBookState,
}

pub fn render_reader_view(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    params: ReaderViewParams<'_>,
) -> Option<ReaderAction> {
    let Some(book) = params.book else {
        ui.centered_and_justified(|ui| match params.loading_book_name {
            Some(name) => {
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!("Abriendo {name}..."))
                            .size(15.0)
                            .color(params.pal.muted),
                    );
                });
            }
            None => {
                ui.label(RichText::new("Ningún libro abierto.").color(params.pal.muted));
            }
        });
        return None;
    };

    match params.view_mode {
        ViewMode::ReflowText => render_reflow(ui, ctx, cache, book, params),
        ViewMode::VisualPages => render_visual(ui, cache, book, params),
        ViewMode::VirtualBook => render_virtual_book(
            ui,
            ctx,
            cache,
            params.pal,
            params.theme,
            book,
            params.font_size,
            params.search,
            params.virtual_book,
            params.focus_mode,
        )
        .map(ReaderAction::VirtualBook),
    }
}

fn render_reflow(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    book: &Book,
    params: ReaderViewParams<'_>,
) -> Option<ReaderAction> {
    if book.chapters.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new(
                    "Este documento no contiene texto continuo extraíble. Cambia a vista de Páginas.",
                )
                .color(params.pal.muted),
            );
        });
        return None;
    }

    let ch_idx = params.chapter_index.min(book.chapters.len() - 1);
    let chapter = &book.chapters[ch_idx];
    let active_hit = params.search.active_hit();
    let mut action = None;

    let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
    if *params.scroll_to_top {
        scroll = scroll.vertical_scroll_offset(0.0);
        *params.scroll_to_top = false;
    }

    scroll.show(ui, |ui| {
        let col_w = 740.0_f32.min(ui.available_width() - 32.0).max(260.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(col_w);
            ui.add_space(18.0);
            if !chapter.title.trim().is_empty() {
                ui.label(
                    RichText::new(&chapter.title)
                        .size(params.font_size * 1.45)
                        .strong()
                        .color(params.pal.accent),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(10.0);
            }

            for (blk_idx, block) in chapter.blocks.iter().enumerate() {
                let is_active = active_hit
                    .is_some_and(|h| h.chapter_index == ch_idx && h.block_index == blk_idx);
                let is_match = params.search.is_match(ch_idx, blk_idx);
                let block_note = params
                    .notes
                    .iter()
                    .find(|n| n.chapter_index == ch_idx && n.block_index == Some(blk_idx));

                let resp = render_block(
                    ui,
                    ctx,
                    cache,
                    BlockRenderCtx {
                        pal: params.pal,
                        font_size: params.font_size,
                        col_w,
                        ch_idx,
                        blk_idx,
                        is_match,
                        is_active_hit: is_active,
                        note_color: block_note.map(|n| n.color),
                    },
                    block,
                );
                if let Some(note) = block_note {
                    if !note.note.trim().is_empty() {
                        resp.clone().on_hover_text(&note.note);
                    }
                }
                if let Some(quote_txt) = block.text() {
                    resp.context_menu(|ui| {
                        if ui.button("Anotar / resaltar párrafo").clicked() {
                            action = Some(ReaderAction::AnnotateBlock {
                                chapter_index: ch_idx,
                                block_index: blk_idx,
                                quote: quote_txt.to_owned(),
                            });
                            ui.close_menu();
                        }
                    });
                }

                if *params.scroll_to_block == Some(blk_idx) {
                    ui.scroll_to_rect(resp.rect, Some(Align::Center));
                    *params.scroll_to_block = None;
                }
                ui.add_space(8.0);
            }

            if params.focus_mode {
                return;
            }
            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let prev = ui.add_enabled(ch_idx > 0, egui::Button::new("« Capítulo anterior"));
                if prev.clicked() {
                    action = Some(ReaderAction::GoChapter(ch_idx - 1));
                }
                let lbl = format!("Capítulo {} / {}", ch_idx + 1, book.chapters.len());
                ui.label(RichText::new(lbl).color(params.pal.muted));
                let next = ui.add_enabled(
                    ch_idx + 1 < book.chapters.len(),
                    egui::Button::new("Siguiente capítulo »"),
                );
                if next.clicked() {
                    action = Some(ReaderAction::GoChapter(ch_idx + 1));
                }
            });
            ui.add_space(28.0);
        });
    });

    action
}

struct BlockRenderCtx {
    pal: ThemePalette,
    font_size: f32,
    col_w: f32,
    ch_idx: usize,
    blk_idx: usize,
    is_match: bool,
    is_active_hit: bool,
    note_color: Option<NoteColor>,
}

fn render_block(
    ui: &mut Ui,
    ctx: &egui::Context,
    cache: &mut PageTextureCache,
    rc: BlockRenderCtx,
    block: &Block,
) -> egui::Response {
    let note_visual = rc
        .note_color
        .map(|c| note_color_visuals(c, rc.pal.dark_mode));
    let highlight_frame =
        |ui: &mut Ui, fill: Color32, stroke: Stroke, add: &mut dyn FnMut(&mut Ui)| {
            let resp = egui::Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(5.0)
                .inner_margin(egui::Margin::same(8))
                .show(ui, add)
                .response;
            if let Some((bar_col, _)) = note_visual {
                let bar = egui::Rect::from_min_max(
                    resp.rect.left_top(),
                    egui::pos2(resp.rect.left() + 3.5, resp.rect.bottom()),
                );
                ui.painter().rect_filled(bar, 2.0, bar_col);
            }
            resp
        };

    let bg_for_match = if rc.is_active_hit {
        rc.pal.highlight_bg
    } else if rc.is_match {
        rc.pal.accent_soft
    } else if let Some((_, soft_bg)) = note_visual {
        soft_bg
    } else {
        Color32::TRANSPARENT
    };
    let stroke_for_match = if rc.is_active_hit {
        Stroke::new(1.5_f32, rc.pal.accent)
    } else {
        Stroke::NONE
    };

    let scale_for_level = |level: u8| match level {
        1 => 1.60,
        2 => 1.38,
        3 => 1.22,
        _ => 1.10,
    };

    match block {
        Block::Heading { level, text } => {
            highlight_frame(ui, bg_for_match, stroke_for_match, &mut |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(text)
                        .size(rc.font_size * scale_for_level(*level))
                        .strong(),
                );
            })
        }
        Block::Paragraph(text) => highlight_frame(ui, bg_for_match, stroke_for_match, &mut |ui| {
            ui.label(RichText::new(text).size(rc.font_size));
        }),
        Block::Quote(text) => {
            let fill = if rc.is_match || rc.is_active_hit {
                bg_for_match
            } else {
                rc.pal.quote_bg
            };
            let resp = egui::Frame::new()
                .fill(fill)
                .stroke(stroke_for_match)
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.label(RichText::new(text).size(rc.font_size).italics())
                })
                .response;
            let (bar_col, _) = note_visual.unwrap_or((rc.pal.accent, Color32::TRANSPARENT));
            let bar = egui::Rect::from_min_max(
                resp.rect.left_top(),
                egui::pos2(resp.rect.left() + 4.0, resp.rect.bottom()),
            );
            ui.painter().rect_filled(bar, 2.0, bar_col);
            resp
        }
        Block::Code(text) => {
            let fill = if rc.is_match || rc.is_active_hit {
                bg_for_match
            } else {
                rc.pal.code_bg
            };
            let font = FontId::monospace((rc.font_size * 0.88).max(11.0));
            highlight_frame(ui, fill, Stroke::new(1.0_f32, rc.pal.border), &mut |ui| {
                ui.label(RichText::new(text).font(font.clone()).color(rc.pal.text));
            })
        }
        Block::ListItem(text) => highlight_frame(ui, bg_for_match, stroke_for_match, &mut |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("  • ")
                        .size(rc.font_size)
                        .color(rc.pal.accent),
                );
                ui.label(RichText::new(text).size(rc.font_size));
            });
        }),
        Block::Separator => ui.separator(),
        Block::Image(img) => {
            if let Some((tex, [w, h])) = cache.get_or_load_inline(ctx, (rc.ch_idx, rc.blk_idx), img)
            {
                let scale = (rc.col_w / w as f32).min(1.0);
                let size = egui::vec2(w as f32 * scale, h as f32 * scale);
                ui.image((tex.id(), size))
            } else {
                ui.label(RichText::new("[Imagen no decodificable]").color(rc.pal.muted))
            }
        }
    }
}

fn render_visual(
    ui: &mut Ui,
    cache: &mut PageTextureCache,
    book: &Book,
    params: ReaderViewParams<'_>,
) -> Option<ReaderAction> {
    if book.visual_pages.is_empty() {
        ui.centered_and_justified(|ui| {
            ui.label(
                RichText::new("Este libro no tiene páginas visuales.").color(params.pal.muted),
            );
        });
        return None;
    }

    let total = book.visual_pages.len();
    let pg_idx = params.page_index.min(total - 1);
    let mut action = None;

    if !params.focus_mode {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(pg_idx > 0, egui::Button::new("« Anterior"))
                .clicked()
            {
                action = Some(ReaderAction::GoPage(pg_idx - 1));
            }
            ui.label(RichText::new(format!("Página {} / {}", pg_idx + 1, total)).strong());
            if ui
                .add_enabled(pg_idx + 1 < total, egui::Button::new("Siguiente »"))
                .clicked()
            {
                action = Some(ReaderAction::GoPage(pg_idx + 1));
            }
            if total > 1 {
                let mut page_num = pg_idx + 1;
                if ui
                    .add(egui::Slider::new(&mut page_num, 1..=total).show_value(false))
                    .changed()
                {
                    action = Some(ReaderAction::GoPage(page_num - 1));
                }
            }
        });
        ui.separator();
    }
    let dpi = (144.0 * params.zoom).clamp(72.0, 288.0) as u16;
    let source = &book.visual_pages[pg_idx].source;
    let avail_w = (ui.available_width() - 24.0).max(160.0);

    let status = cache.request_page(pg_idx, source, dpi);
    for neighbor in [
        (pg_idx + 1 < total).then_some(pg_idx + 1),
        pg_idx.checked_sub(1),
    ]
    .into_iter()
    .flatten()
    {
        cache.prefetch_page(neighbor, &book.visual_pages[neighbor].source, dpi);
    }

    ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| match status {
            PageLoadStatus::Ready(tex_id, [w, h]) => {
                let scale = if params.fit_width {
                    avail_w / (w.max(1) as f32)
                } else {
                    params.zoom
                };
                let size = egui::vec2(w as f32 * scale, h as f32 * scale);
                ui.vertical_centered(|ui| ui.image((tex_id, size)));
            }
            PageLoadStatus::Loading => {
                ui.add_space(48.0);
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.label(
                        RichText::new(format!("Renderizando página {}...", pg_idx + 1))
                            .color(params.pal.muted),
                    );
                });
            }
            PageLoadStatus::Error(err) => {
                ui.add_space(24.0);
                egui::Frame::new()
                    .fill(params.pal.error_bg)
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("No se pudo renderizar la página: {err}"))
                                .color(params.pal.error_fg)
                                .strong(),
                        );
                        if !book.chapters.is_empty() && ui.button("Ver texto extraído").clicked() {
                            action = Some(ReaderAction::SwitchToReflow);
                        }
                    });
            }
        });

    action
}
