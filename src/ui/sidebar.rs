use std::path::PathBuf;

use egui::{Color32, RichText, ScrollArea, Ui};

use crate::library::LibraryState;
use crate::model::{Book, BookFormat, ViewMode};
use crate::ui::controls::{panel, touch_spacing};
use crate::ui::study_panel::{render_study_tab, NoteComposerState, StudyAction};
use crate::ui::theme::ThemePalette;
use crate::ui::virtual_book::VirtualBookState;
use crate::ui::OmniBookApp;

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
    Close,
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
    let pal = sc.pal;
    if crate::ui::mobile_layout::ViewportClass::from_screen(ctx).is_compact() {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(14))
            .show(ctx, |ui| panel_content(ui, sc, true))
            .inner
    } else {
        egui::SidePanel::left("omnibook_sidebar")
            .resizable(true)
            .default_width(310.)
            .width_range(245.0..=440.0)
            .frame(
                egui::Frame::side_top_panel(&ctx.style())
                    .fill(pal.panel_bg)
                    .inner_margin(10),
            )
            .show(ctx, |ui| panel_content(ui, sc, false))
            .inner
    }
}

fn panel_content(ui: &mut Ui, sc: SidebarContext<'_>, compact: bool) -> Option<SidebarAction> {
    if compact {
        touch_spacing(ui);
    }
    let pal = sc.pal;
    let mut close = false;
    ui.horizontal(|ui| {
        if compact && super::controls::short_landscape(ui.ctx()) {
            close = ui.button("Volver al libro").clicked();
        }
        ui.spacing_mut().button_padding.x = 4.;
        let width = (ui.available_width() - 2. * ui.spacing().item_spacing.x) / 3.;
        for (tab, name) in [
            (SidebarTab::Contents, "Contenido"),
            (SidebarTab::Study, "Estudio"),
            (
                SidebarTab::Library,
                if compact { "Recientes" } else { "Biblioteca" },
            ),
        ] {
            let selected = *sc.tab == tab;
            let button = egui::Button::new(RichText::new(name).size(14.).color(if selected {
                pal.text
            } else {
                pal.muted
            }))
            .selected(selected)
            .fill(if selected {
                pal.accent_soft
            } else {
                Color32::TRANSPARENT
            })
            .corner_radius(12.)
            .stroke(egui::Stroke::NONE);
            if ui
                .add_sized([width, ui.spacing().interact_size.y], button)
                .clicked()
            {
                *sc.tab = tab;
            }
        }
    });
    if close {
        return Some(SidebarAction::Close);
    }
    ui.add_space(6.);
    ScrollArea::vertical()
        .id_salt(("reader_panel", *sc.tab as u8))
        .auto_shrink([false, false])
        .show(ui, |ui| match *sc.tab {
            SidebarTab::Contents => render_contents_tab(
                ui,
                pal,
                sc.book,
                sc.word_count,
                sc.view_mode,
                sc.chapter_index,
                sc.page_index,
                sc.goto_page_input,
            ),
            SidebarTab::Study => render_study_tab(
                ui,
                pal,
                sc.book,
                sc.chapter_index,
                sc.page_index,
                sc.library,
                sc.note_composer,
                compact,
            )
            .map(SidebarAction::Study),
            SidebarTab::Library => render_library_tab(ui, pal, sc.library),
        })
        .inner
}

impl OmniBookApp {
    pub(super) fn reader_panel(&mut self, ctx: &egui::Context, pal: ThemePalette) {
        let side_action = render_sidebar(
            ctx,
            SidebarContext {
                pal,
                tab: &mut self.sidebar_tab,
                book: self.book.as_ref(),
                word_count: self.book_word_count,
                view_mode: self.view_mode,
                chapter_index: self.chapter_index,
                page_index: self.page_index,
                goto_page_input: &mut self.goto_page_input,
                library: &self.library,
                note_composer: &mut self.note_composer,
            },
        );
        if self.last_viewport.is_compact()
            && matches!(
                side_action,
                Some(
                    SidebarAction::SelectChapter(_)
                        | SidebarAction::SelectPage(_)
                        | SidebarAction::OpenRecent(_)
                        | SidebarAction::Study(StudyAction::JumpLocation { .. })
                )
            )
        {
            self.sidebar_open = false;
        }
        match side_action {
            Some(SidebarAction::SelectChapter(idx)) => self.set_chapter(idx),
            Some(SidebarAction::SelectPage(idx)) => self.set_page(idx),
            Some(SidebarAction::Study(study_act)) => self.handle_study_action(ctx, study_act),
            Some(SidebarAction::OpenRecent(path)) => self.open_book_path(&path),
            Some(SidebarAction::Close) => self.sidebar_open = false,
            None => {}
        }
    }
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

    let short = ui.ctx().screen_rect().height() < 500.;
    let spec = book.format.spec();
    let extension = spec.extension.to_uppercase();
    if short {
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 20.;
            badge(ui, pal, &format!(".{extension}"));
            ui.add(
                egui::Label::new(
                    RichText::new(book.display_title())
                        .font(super::theme::serif_font(17.))
                        .color(pal.text),
                )
                .truncate(),
            );
        });
    } else {
        panel(pal).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(book.display_title())
                    .font(super::theme::serif_font(21.))
                    .color(pal.text),
            );
            if let Some(author) = &book.metadata.author {
                ui.label(RichText::new(author).color(pal.muted).size(13.0));
            }
            ui.add_space(4.0);
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.y = 20.;
                ui.horizontal_wrapped(|ui| {
                    badge(ui, pal, &format!(".{extension}"));
                    if !spec.label.eq_ignore_ascii_case(&extension) {
                        ui.label(RichText::new(spec.label).color(pal.muted).size(12.0));
                    }
                });
            });
            ui.add_space(4.0);
            let mut stats = Vec::new();
            if word_count > 0 {
                stats.push(format!("{word_count} palabras"));
            }
            if !book.chapters.is_empty() {
                stats.push(format!("{} cap.", book.chapters.len()));
            }
            if !book.visual_pages.is_empty() {
                stats.push(format!("{} pág.", book.visual_pages.len()));
            }
            if !stats.is_empty() {
                ui.label(RichText::new(stats.join(" · ")).color(pal.muted).size(13.));
            }
        });
    }
    ui.add_space(if short { 2. } else { 10. });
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
            let text = chapter.title.trim();
            let prefix = text.split_whitespace().next().unwrap_or("");
            let title = if text.is_empty() {
                format!("Capítulo {}", idx + 1)
            } else if matches!(
                prefix.to_lowercase().as_str(),
                "capítulo" | "capitulo" | "chapter" | "cap."
            ) || prefix
                .trim_end_matches(['.', ')', ':'])
                .parse::<usize>()
                .is_ok()
            {
                text.into()
            } else {
                format!("{}. {text}", idx + 1)
            };
            if ui
                .add_sized(
                    [ui.available_width(), ui.spacing().interact_size.y],
                    egui::Button::new(RichText::new(title).size(14.))
                        .wrap()
                        .selected(selected),
                )
                .clicked()
            {
                action = Some(SidebarAction::SelectChapter(idx));
            }
        }
        return action;
    }

    let total = book.visual_pages.len();
    if total > 1 {
        action = super::reader_controls::go_to_page(ui, pal, page_index, total, goto_page_input)
            .map(SidebarAction::SelectPage);
        ui.add_space(6.);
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
                if ui
                    .add(egui::Button::new(rich).wrap().selected(selected))
                    .clicked()
                {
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
                let label = if matches!(page.label.trim(), "" | "Página" | "Page") {
                    format!("Página {}", idx + 1)
                } else {
                    page.label.clone()
                };
                if ui
                    .add_sized(
                        [ui.available_width(), ui.spacing().interact_size.y],
                        egui::Button::new(label).wrap().selected(selected),
                    )
                    .clicked()
                {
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
                "{}  ·  {}  ·  Pág. {}",
                item.title,
                item.format_ext.to_uppercase(),
                item.page_index + 1
            );
            if ui
                .add_sized(
                    [ui.available_width(), ui.spacing().interact_size.y],
                    egui::Button::new(RichText::new(label).size(14.)).wrap(),
                )
                .on_hover_text(&item.path)
                .clicked()
            {
                action = Some(SidebarAction::OpenRecent(PathBuf::from(&item.path)));
            }
        }
    }

    if crate::ui::mobile_layout::ViewportClass::from_screen(ui.ctx()).is_compact() {
        return action;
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
            ui.spacing_mut().interact_size.y = 16.;
            ui.label(RichText::new(text).color(pal.bg).strong().size(12.0));
        });
}
