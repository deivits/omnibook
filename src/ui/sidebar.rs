use std::path::PathBuf;

use egui::{Color32, Key, RichText, ScrollArea, Ui};

use crate::library::LibraryState;
use crate::model::{Book, BookFormat, ViewMode};
use crate::ui::study_panel::{render_study_tab, NoteComposerState, StudyAction};
use crate::ui::theme::ThemePalette;
use crate::ui::virtual_book::VirtualBookState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Contents,
    Study,
    Library,
}

#[derive(Debug, Clone)]
pub enum SidebarAction {
    SelectChapter(usize),
    SelectPage(usize),
    Study(StudyAction),
    OpenRecent(PathBuf),
}

pub struct SidebarContext<'a> {
    pub pal: ThemePalette,
    pub tab: &'a mut SidebarTab,
    pub book: Option<&'a Book>,
    pub word_count: usize,
    pub view_mode: ViewMode,
    pub chapter_index: usize,
    pub page_index: usize,
    pub goto_page_input: &'a mut String,
    pub library: &'a LibraryState,
    pub note_composer: &'a mut NoteComposerState,
}

pub fn render_sidebar(ctx: &egui::Context, sc: SidebarContext<'_>) -> Option<SidebarAction> {
    let mut action = None;
    let pal = sc.pal;
    egui::SidePanel::left("omnibook_sidebar")
        .resizable(true)
        .default_width(285.0)
        .min_width(220.0)
        .max_width(440.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(pal.panel_bg)
                .inner_margin(egui::Margin::same(10)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(sc.tab, SidebarTab::Contents, "Contenido");
                ui.selectable_value(sc.tab, SidebarTab::Study, "Estudio");
                ui.selectable_value(sc.tab, SidebarTab::Library, "Biblioteca");
            });
            ui.separator();

            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match *sc.tab {
                    SidebarTab::Contents => {
                        action = render_contents_tab(
                            ui,
                            pal,
                            sc.book,
                            sc.word_count,
                            sc.view_mode,
                            sc.chapter_index,
                            sc.page_index,
                            sc.goto_page_input,
                        );
                    }
                    SidebarTab::Study => {
                        action = render_study_tab(
                            ui,
                            pal,
                            sc.book,
                            sc.chapter_index,
                            sc.page_index,
                            sc.library,
                            sc.note_composer,
                        )
                        .map(SidebarAction::Study);
                    }
                    SidebarTab::Library => {
                        action = render_library_tab(ui, pal, sc.library);
                    }
                });
        });
    action
}

#[allow(clippy::too_many_arguments)]
fn render_contents_tab(
    ui: &mut Ui,
    pal: ThemePalette,
    book: Option<&Book>,
    word_count: usize,
    view_mode: ViewMode,
    chapter_index: usize,
    page_index: usize,
    goto_page_input: &mut String,
) -> Option<SidebarAction> {
    let Some(book) = book else {
        ui.add_space(12.0);
        ui.label(
            RichText::new("Abre un libro para ver sus metadatos y tabla de contenidos.")
                .color(pal.muted),
        );
        return None;
    };

    egui::Frame::new()
        .fill(pal.surface)
        .stroke(egui::Stroke::new(1.0_f32, pal.border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(RichText::new(book.display_title()).strong().size(15.0));
            if let Some(author) = &book.metadata.author {
                ui.label(RichText::new(author).color(pal.muted).size(13.0));
            }
            ui.add_space(4.0);
            let spec = book.format.spec();
            ui.horizontal_wrapped(|ui| {
                badge(ui, pal, &format!(".{}", spec.extension.to_uppercase()));
                ui.label(RichText::new(spec.label).color(pal.muted).size(12.0));
            });
            ui.add_space(4.0);
            let stats = format!(
                "{word_count} palabras · {} cap. · {} pág.",
                book.chapters.len(),
                book.visual_pages.len()
            );
            ui.label(RichText::new(stats).color(pal.muted).size(12.0));
        });

    ui.add_space(10.0);
    let mut action = None;

    let show_visual_pages = match view_mode {
        ViewMode::VisualPages => true,
        ViewMode::VirtualBook => VirtualBookState::uses_visual_spreads(book),
        ViewMode::ReflowText => false,
    };

    if !show_visual_pages {
        ui.label(
            RichText::new("Capítulos")
                .strong()
                .color(pal.muted)
                .size(12.0),
        );
        ui.add_space(4.0);
        if book.chapters.is_empty() {
            ui.label(RichText::new("Sin capítulos de texto.").color(pal.muted));
        }
        for (idx, chapter) in book.chapters.iter().enumerate() {
            let selected = idx == chapter_index;
            let title = if chapter.title.trim().is_empty() {
                format!("Capítulo {}", idx + 1)
            } else {
                format!("{}. {}", idx + 1, chapter.title)
            };
            if ui.selectable_label(selected, title).clicked() {
                action = Some(SidebarAction::SelectChapter(idx));
            }
        }
        return action;
    }

    let total = book.visual_pages.len();
    if total > 1 {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Ir a pág.").size(12.0).color(pal.muted));
            let edit = ui.add(
                egui::TextEdit::singleline(goto_page_input)
                    .desired_width(56.0)
                    .hint_text(format!("{}", page_index + 1)),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.small_button("Ir").clicked() || enter {
                if let Ok(num) = goto_page_input.trim().parse::<usize>() {
                    if num >= 1 && num <= total {
                        action = Some(SidebarAction::SelectPage(num - 1));
                        goto_page_input.clear();
                    }
                }
            }
        });
        ui.add_space(6.0);
    }

    if !book.toc.is_empty() {
        ui.label(
            RichText::new(format!("Índice ({})", book.toc.len()))
                .strong()
                .color(pal.muted)
                .size(12.0),
        );
        ui.add_space(4.0);
        let active_toc = book
            .toc
            .iter()
            .rposition(|entry| entry.page_index <= page_index);
        for (idx, entry) in book.toc.iter().enumerate() {
            let selected = active_toc == Some(idx);
            ui.horizontal(|ui| {
                if entry.level > 0 {
                    ui.add_space((entry.level.min(4) as f32) * 12.0);
                }
                let text = format!("{}  · p.{}", entry.title, entry.page_index + 1);
                let rich = if entry.level == 0 {
                    RichText::new(text).strong().size(12.5)
                } else {
                    RichText::new(text).size(12.0)
                };
                if ui.selectable_label(selected, rich).clicked() {
                    action = Some(SidebarAction::SelectPage(entry.page_index));
                }
            });
        }
        ui.add_space(8.0);
    }

    egui::CollapsingHeader::new(format!("Todas las páginas ({total})"))
        .default_open(book.toc.is_empty())
        .show(ui, |ui| {
            if book.visual_pages.is_empty() {
                ui.label(RichText::new("Sin páginas visuales.").color(pal.muted));
            }
            for (idx, page) in book.visual_pages.iter().enumerate() {
                let selected = idx == page_index;
                let label = if page.label.trim().is_empty() {
                    format!("Página {}", idx + 1)
                } else {
                    page.label.clone()
                };
                if ui.selectable_label(selected, label).clicked() {
                    action = Some(SidebarAction::SelectPage(idx));
                }
            }
        });

    action
}

fn render_library_tab(
    ui: &mut Ui,
    pal: ThemePalette,
    library: &LibraryState,
) -> Option<SidebarAction> {
    let mut action = None;
    ui.label(RichText::new("Libros recientes").strong().size(13.0));
    ui.add_space(4.0);

    if library.recent.is_empty() {
        ui.label(RichText::new("Aún no has abierto ningún libro.").color(pal.muted));
    } else {
        for item in &library.recent {
            let label = format!(
                "[{}] {} — Cap. {}, Pág. {}",
                item.format_ext.to_uppercase(),
                item.title,
                item.chapter_index + 1,
                item.page_index + 1
            );
            if ui.button(label).on_hover_text(&item.path).clicked() {
                action = Some(SidebarAction::OpenRecent(PathBuf::from(&item.path)));
            }
        }
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(RichText::new("20 formatos soportados").strong().size(13.0));
    ui.add_space(4.0);

    egui::Grid::new("sidebar_formats_table")
        .num_columns(3)
        .striped(true)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            for spec in BookFormat::all() {
                ui.label(
                    RichText::new(format!(".{}", spec.extension))
                        .monospace()
                        .strong(),
                );
                ui.label(RichText::new(spec.label).size(12.0));
                ui.label(RichText::new(spec.category).color(pal.muted).size(11.0));
                ui.end_row();
            }
        });

    action
}

fn badge(ui: &mut Ui, pal: ThemePalette, text: &str) {
    egui::Frame::new()
        .fill(pal.accent)
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .color(Color32::WHITE)
                    .strong()
                    .size(11.0),
            );
        });
}
