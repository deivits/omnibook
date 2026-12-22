use super::controls::{panel, primary};
use egui::{RichText, Stroke, Ui};

use crate::library::LibraryState;
use crate::model::Book;
use crate::study::{NoteColor, StudyNote};
use crate::ui::theme::{note_color_visuals, ThemePalette};

#[derive(Debug, Default)]
pub struct NoteComposerState {
    pub open: bool,
    pub focus_requested: bool,
    pub editing_id: Option<u64>,
    pub target_chapter: usize,
    pub target_page: usize,
    pub target_block: Option<usize>,
    pub quote: String,
    pub draft: String,
    pub color: NoteColor,
    pub filter_color: Option<NoteColor>,
}

impl NoteComposerState {
    pub fn open_new(
        &mut self,
        chapter_index: usize,
        page_index: usize,
        block_index: Option<usize>,
        quote: String,
    ) {
        self.open = true;
        self.focus_requested = true;
        self.editing_id = None;
        self.target_chapter = chapter_index;
        self.target_page = page_index;
        self.target_block = block_index;
        self.quote = quote;
        self.draft.clear();
    }

    pub fn open_edit(&mut self, note: &StudyNote) {
        self.open = true;
        self.focus_requested = true;
        self.editing_id = Some(note.id);
        self.target_chapter = note.chapter_index;
        self.target_page = note.page_index;
        self.target_block = note.block_index;
        self.quote = note.quote.clone();
        self.draft = note.note.clone();
        self.color = note.color;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.editing_id = None;
        self.quote.clear();
        self.draft.clear();
    }
}

#[derive(Debug, Clone)]
pub enum StudyAction {
    SaveNote {
        editing_id: Option<u64>,
        chapter_index: usize,
        page_index: usize,
        block_index: Option<usize>,
        quote: String,
        note: String,
        color: NoteColor,
    },
    DeleteNote(u64),
    JumpLocation {
        chapter_index: usize,
        page_index: usize,
        block_index: Option<usize>,
    },
    RemoveBookmark(usize),
    ToggleBookmark,
    CopyMarkdown,
    ExportMarkdown,
}

#[allow(clippy::too_many_arguments)]
pub fn render_study_tab(
    ui: &mut Ui,
    pal: ThemePalette,
    book: Option<&Book>,
    chapter_index: usize,
    page_index: usize,
    library: &LibraryState,
    composer: &mut NoteComposerState,
    compact: bool,
) -> Option<StudyAction> {
    let Some(book) = book else {
        ui.add_space(12.0);
        ui.label(
            RichText::new(
                "Abre un libro para tomar notas, resaltar párrafos y exportar a Markdown.",
            )
            .color(pal.muted),
        );
        return None;
    };

    let notes = library.notes_for(&book.source_path);
    let bookmarks = library.bookmarks_for(&book.source_path);
    let mut action = None;

    if composer.open {
        return render_composer(ui, pal, composer);
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(primary("+ Nueva nota", pal))
            .on_hover_text("Ctrl+N")
            .clicked()
        {
            composer.open_new(chapter_index, page_index, None, String::new());
        }
        if !notes.is_empty() || !bookmarks.is_empty() {
            if ui
                .button("Copiar .md")
                .on_hover_text("Copiar cuaderno en Markdown")
                .clicked()
            {
                action = Some(StudyAction::CopyMarkdown);
            }
            if ui
                .button("Exportar .md")
                .on_hover_text("Guardar el cuaderno en Markdown")
                .clicked()
            {
                action = Some(StudyAction::ExportMarkdown);
            }
        }
    });
    ui.add_space(8.0);
    ui.label(
        RichText::new(format!("Notas ({})", notes.len()))
            .strong()
            .color(pal.muted)
            .size(12.0),
    );

    if !notes.is_empty() {
        ui.add_space(4.0);
        super::home_sections::note_filters(ui, pal, &mut composer.filter_color);
        if composer
            .filter_color
            .is_some_and(|c| !notes.iter().any(|n| n.color == c))
        {
            ui.label(RichText::new("No hay notas con esta etiqueta.").color(pal.muted));
            if ui.button("Ver todas").clicked() {
                composer.filter_color = None;
            }
        }
    }

    ui.add_space(4.0);
    if notes.is_empty() {
        let hint = if compact {
            "Sin notas aún. Toca «+ Nueva nota» para crear una."
        } else {
            "Sin notas aún. Pulsa Ctrl+N o clic derecho en un párrafo en vista Texto."
        };
        ui.label(RichText::new(hint).color(pal.muted).size(12.0));
    } else {
        for item in notes.iter().rev() {
            if composer
                .filter_color
                .is_some_and(|wanted| wanted != item.color)
            {
                continue;
            }
            if let Some(act) = render_note_card(ui, pal, item, composer) {
                action = Some(act);
            }
            ui.add_space(5.0);
        }
    }

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!("Marcadores ({})", bookmarks.len()))
                .strong()
                .color(pal.muted)
                .size(12.0),
        );
        let marked = library.has_bookmark(&book.source_path, chapter_index, page_index);
        if !marked && ui.button("+ Marcar página").clicked() {
            action = Some(StudyAction::ToggleBookmark);
        }
    });
    ui.add_space(4.0);
    if bookmarks.is_empty() {
        let bm_hint = if compact {
            "Toca «+ Marcar página» para guardar tu posición actual."
        } else {
            "Pulsa ★ o Ctrl+B para marcar tu posición actual."
        };
        ui.label(RichText::new(bm_hint).color(pal.muted).size(12.0));
    } else {
        for (idx, bm) in bookmarks.iter().enumerate() {
            ui.horizontal(|ui| {
                let text = format!(
                    "{} (Cap. {}, Pág. {})",
                    bm.label,
                    bm.chapter_index + 1,
                    bm.page_index + 1
                );
                if ui
                    .add_sized(
                        [ui.available_width() - 78., ui.spacing().interact_size.y],
                        egui::Button::new(text).wrap(),
                    )
                    .clicked()
                {
                    action = Some(StudyAction::JumpLocation {
                        chapter_index: bm.chapter_index,
                        page_index: bm.page_index,
                        block_index: None,
                    });
                }
                if ui
                    .button(RichText::new("Quitar").color(pal.error_fg))
                    .on_hover_text("Eliminar marcador")
                    .clicked()
                {
                    action = Some(StudyAction::RemoveBookmark(idx));
                }
            });
        }
    }

    action
}

fn render_composer(
    ui: &mut Ui,
    pal: ThemePalette,
    composer: &mut NoteComposerState,
) -> Option<StudyAction> {
    let mut action = None;
    egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(13.)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = if composer.editing_id.is_some() {
                "Editar nota"
            } else {
                "Nueva nota"
            };
            ui.label(
                RichText::new(format!(
                    "{title} · Pág. {}, Cap. {}",
                    composer.target_page + 1,
                    composer.target_chapter + 1
                ))
                .strong()
                .size(15.)
                .color(pal.text),
            );
            if !composer.quote.trim().is_empty() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!("“{}”", truncate_chars(&composer.quote, 120)))
                        .italics()
                        .size(11.5)
                        .color(pal.muted),
                );
            }
            if ui.available_width() >= 560. && ui.ctx().screen_rect().height() < 500. {
                ui.columns(2, |cols| {
                    note_field(&mut cols[0], composer, 4);
                    color_choices(&mut cols[1], pal, composer);
                    action = save_actions(&mut cols[1], pal, composer);
                });
            } else {
                color_choices(ui, pal, composer);
                note_field(ui, composer, 4);
                action = save_actions(ui, pal, composer);
            }
        });
    action
}

fn color_choices(ui: &mut Ui, pal: ThemePalette, composer: &mut NoteComposerState) {
    ui.horizontal_wrapped(|ui| {
        for color in NoteColor::ALL {
            ui.spacing_mut().button_padding.x = 5.;
            let (bar, _) = note_color_visuals(color, pal.dark_mode);
            let lbl = RichText::new(color.label()).size(13.).color(pal.text);
            let resp = ui.selectable_value(&mut composer.color, color, lbl);
            let r = resp.rect.shrink2(egui::vec2(6., 3.));
            ui.painter()
                .line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(2_f32, bar));
        }
    });
}

fn note_field(ui: &mut Ui, composer: &mut NoteComposerState, rows: usize) {
    let resp = ui.add(
        egui::TextEdit::multiline(&mut composer.draft)
            .desired_rows(rows)
            .font(egui::FontId::proportional(16.))
            .desired_width(ui.available_width())
            .margin(egui::Margin::same(8))
            .hint_text("Escribí una idea o pregunta…"),
    );
    if composer.focus_requested && ui.memory(|m| m.top_modal_layer().is_none()) {
        resp.request_focus();
        composer.focus_requested = false;
    }
}

fn save_actions(
    ui: &mut Ui,
    pal: ThemePalette,
    composer: &mut NoteComposerState,
) -> Option<StudyAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        let can_save = !composer.draft.trim().is_empty() || !composer.quote.trim().is_empty();
        if ui.add_enabled(can_save, primary("Guardar", pal)).clicked() {
            action = Some(StudyAction::SaveNote {
                editing_id: composer.editing_id,
                chapter_index: composer.target_chapter,
                page_index: composer.target_page,
                block_index: composer.target_block,
                quote: composer.quote.trim().to_owned(),
                note: composer.draft.trim().to_owned(),
                color: composer.color,
            });
            composer.close();
        }
        if ui.button("Cancelar").clicked() {
            composer.close();
        }
    });
    action
}

fn render_note_card(
    ui: &mut Ui,
    pal: ThemePalette,
    item: &StudyNote,
    composer: &mut NoteComposerState,
) -> Option<StudyAction> {
    let (bar, _) = note_color_visuals(item.color, pal.dark_mode);
    let mut action = None;
    let card = panel(pal).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(format!(
                "{}  ·  Cap. {}  ·  Pág. {}",
                item.color.label(),
                item.chapter_index + 1,
                item.page_index + 1
            ))
            .color(pal.accent)
            .size(13.),
        );
        if !item.note.trim().is_empty() {
            ui.label(RichText::new(&item.note).size(15.).color(pal.text));
        }
        if !item.quote.trim().is_empty() {
            ui.label(
                RichText::new(format!("“{}”", truncate_chars(&item.quote, 150)))
                    .font(super::theme::serif_font(14.))
                    .color(pal.muted),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding.x = 6.;
            if ui.button("Ir al texto").clicked() {
                action = Some(StudyAction::JumpLocation {
                    chapter_index: item.chapter_index,
                    page_index: item.page_index,
                    block_index: item.block_index,
                });
            }
            if ui.button("Editar").clicked() {
                composer.open_edit(item);
            }
            if ui
                .button(RichText::new("Eliminar").color(pal.error_fg))
                .clicked()
            {
                action = Some(StudyAction::DeleteNote(item.id));
            }
        });
    });
    let rect = card.response.rect.shrink2(egui::vec2(1., 10.));
    ui.painter().rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(4., rect.height())),
        2.,
        bar,
    );
    action
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let clean: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = clean.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}
