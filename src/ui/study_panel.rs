use egui::{Color32, RichText, Stroke, Ui};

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
    CopyMarkdown,
    ExportMarkdown,
}

pub fn render_study_tab(
    ui: &mut Ui,
    pal: ThemePalette,
    book: Option<&Book>,
    chapter_index: usize,
    page_index: usize,
    library: &LibraryState,
    composer: &mut NoteComposerState,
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

    ui.horizontal_wrapped(|ui| {
        if ui
            .button(if composer.open {
                "Cerrar editor"
            } else {
                "+ Nueva nota"
            })
            .on_hover_text("Atajo: Ctrl+N")
            .clicked()
        {
            if composer.open {
                composer.close();
            } else {
                composer.open_new(chapter_index, page_index, None, String::new());
            }
        }
        if !notes.is_empty() || !bookmarks.is_empty() {
            if ui
                .button("Copiar .md")
                .on_hover_text("Copiar cuaderno en Markdown al portapapeles")
                .clicked()
            {
                action = Some(StudyAction::CopyMarkdown);
            }
            if ui
                .button("Exportar .md")
                .on_hover_text("Guardar archivo Markdown listo para Obsidian")
                .clicked()
            {
                action = Some(StudyAction::ExportMarkdown);
            }
        }
    });

    if composer.open {
        ui.add_space(6.0);
        if let Some(save) = render_composer(ui, pal, composer) {
            action = Some(save);
        }
    }

    ui.add_space(8.0);
    ui.label(
        RichText::new(format!("Notas ({})", notes.len()))
            .strong()
            .color(pal.muted)
            .size(12.0),
    );

    if !notes.is_empty() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut composer.filter_color, None, "Todas");
            for color in NoteColor::ALL {
                let (bar, _) = note_color_visuals(color, pal.dark_mode);
                let txt = RichText::new(color.label()).color(bar).size(11.5);
                ui.selectable_value(&mut composer.filter_color, Some(color), txt);
            }
        });
    }

    ui.add_space(4.0);
    if notes.is_empty() {
        ui.label(
            RichText::new(
                "Sin notas aún. Pulsa Ctrl+N o clic derecho en un párrafo en vista Texto.",
            )
            .color(pal.muted)
            .size(12.0),
        );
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
    ui.label(
        RichText::new(format!("Marcadores ({})", bookmarks.len()))
            .strong()
            .color(pal.muted)
            .size(12.0),
    );
    ui.add_space(4.0);
    if bookmarks.is_empty() {
        ui.label(
            RichText::new("Pulsa ★ o Ctrl+B para marcar tu posición actual.")
                .color(pal.muted)
                .size(12.0),
        );
    } else {
        for (idx, bm) in bookmarks.iter().enumerate() {
            ui.horizontal(|ui| {
                let text = format!(
                    "{} (Cap. {}, Pág. {})",
                    bm.label,
                    bm.chapter_index + 1,
                    bm.page_index + 1
                );
                if ui.button(text).clicked() {
                    action = Some(StudyAction::JumpLocation {
                        chapter_index: bm.chapter_index,
                        page_index: bm.page_index,
                        block_index: None,
                    });
                }
                if ui
                    .small_button(RichText::new("×").color(pal.error_fg))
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
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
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
                .size(12.0)
                .color(pal.muted),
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
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for color in NoteColor::ALL {
                    let (bar, _) = note_color_visuals(color, pal.dark_mode);
                    let lbl = RichText::new(color.label()).color(bar).size(11.5);
                    ui.selectable_value(&mut composer.color, color, lbl);
                }
            });
            ui.add_space(4.0);
            let resp = ui.add(
                egui::TextEdit::multiline(&mut composer.draft)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Escribe tu idea, síntesis o pregunta..."),
            );
            if composer.focus_requested {
                resp.request_focus();
                composer.focus_requested = false;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let can_save =
                    !composer.draft.trim().is_empty() || !composer.quote.trim().is_empty();
                if ui
                    .add_enabled(can_save, egui::Button::new("Guardar"))
                    .clicked()
                {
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
        });
    action
}

fn render_note_card(
    ui: &mut Ui,
    pal: ThemePalette,
    item: &StudyNote,
    composer: &mut NoteComposerState,
) -> Option<StudyAction> {
    let (bar_col, fill_col) = note_color_visuals(item.color, pal.dark_mode);
    let mut action = None;
    let resp = egui::Frame::new()
        .fill(fill_col)
        .stroke(Stroke::new(0.8_f32, pal.border))
        .corner_radius(5.0)
        .inner_margin(egui::Margin {
            left: 11,
            right: 8,
            top: 7,
            bottom: 7,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let loc = format!("Pág. {} · {}", item.page_index + 1, item.color.label());
                if ui
                    .add(
                        egui::Button::new(RichText::new(loc).size(11.0).strong().color(bar_col))
                            .frame(false),
                    )
                    .on_hover_text("Ir a esta ubicación")
                    .clicked()
                {
                    action = Some(StudyAction::JumpLocation {
                        chapter_index: item.chapter_index,
                        page_index: item.page_index,
                        block_index: item.block_index,
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(RichText::new("×").color(pal.error_fg))
                        .on_hover_text("Eliminar nota")
                        .clicked()
                    {
                        action = Some(StudyAction::DeleteNote(item.id));
                    }
                    if ui
                        .small_button(RichText::new("Editar").size(10.5).color(pal.muted))
                        .on_hover_text("Editar nota")
                        .clicked()
                    {
                        composer.open_edit(item);
                    }
                });
            });
            if !item.quote.trim().is_empty() {
                ui.label(
                    RichText::new(format!("“{}”", truncate_chars(&item.quote, 110)))
                        .italics()
                        .size(11.5)
                        .color(pal.muted),
                );
            }
            if !item.note.trim().is_empty() {
                ui.label(RichText::new(&item.note).size(12.5).color(pal.text));
            }
        })
        .response;

    let stripe = egui::Rect::from_min_max(
        resp.rect.left_top(),
        egui::pos2(resp.rect.left() + 3.5, resp.rect.bottom()),
    );
    ui.painter().rect_filled(stripe, 2.0, bar_col);
    let _ = Color32::TRANSPARENT;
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
