use egui::{Button, Context, RichText, Stroke, Ui};
use std::path::PathBuf;

use super::{
    bookshelf_3d::ShelfAction,
    controls::{primary, sheet, TOUCH},
    theme::{serif_font, ThemePalette},
    OmniBookApp,
};
use crate::{
    covers::cover_cache_path,
    library::{cover_cache_dir, Bookmark},
};

pub(super) enum Removal {
    Book(PathBuf, String),
    Note(PathBuf, u64, String),
    Bookmark(PathBuf, Bookmark),
}

impl Removal {
    fn prompt(&self) -> (&str, &str, &str, &str) {
        match self {
            Self::Book(_, name) => (
                "¿Quitar el libro?",
                name,
                "Se perderán el progreso, las notas y los marcadores de este libro. El archivo original se conservará.",
                "Quitar libro",
            ),
            Self::Note(_, _, text) => (
                "¿Eliminar la nota?",
                text,
                "La nota y su resaltado se eliminarán del cuaderno.",
                "Confirmar",
            ),
            Self::Bookmark(_, bm) => (
                "¿Quitar el marcador?",
                &bm.label,
                "El libro conservará tu posición de lectura.",
                "Confirmar",
            ),
        }
    }
}

impl OmniBookApp {
    pub(super) fn handle_home(&mut self, ctx: &Context, action: ShelfAction) {
        match action {
            ShelfAction::LoadBooks => self.spawn_file_picker(ctx, false),
            ShelfAction::LoadFolder => self.spawn_folder_picker(ctx),
            ShelfAction::OpenBook(path) => self.open_book_path(&path),
            ShelfAction::OpenBookAt {
                path,
                chapter_index,
                page_index,
                block_index,
            } => {
                self.open_book_path(&path);
                self.open_location = Some((chapter_index, page_index, block_index));
            }
            ShelfAction::RemoveBook(path) => {
                if let Some(book) = self
                    .library
                    .recent
                    .iter()
                    .find(|b| std::path::Path::new(&b.path) == path)
                {
                    self.removal = Some(Removal::Book(path, book.title.clone()));
                }
            }
            ShelfAction::ThemeChanged(theme) => {
                self.library.theme = theme;
                let _ = self.library.save_default();
            }
            ShelfAction::SettingsChanged => {
                let _ = self.library.save_default();
            }
        }
    }

    pub(super) fn confirm_removal(&mut self, ctx: &Context, pal: ThemePalette) {
        let Some(item) = self.removal.as_ref() else {
            return;
        };
        let (title, name, message, confirm) = item.prompt();
        let mut open = false;
        let details = match item {
            Removal::Book(path, _) if self.last_viewport.is_compact() => self
                .library
                .recent
                .iter()
                .find(|book| std::path::Path::new(&book.path) == path),
            _ => None,
        };
        let mut cancel = false;
        let mut remove = false;
        let wide = details.is_some() && super::controls::short_landscape(ctx);
        let width = if wide { 580. } else { 372. };
        let mut describe = |ui: &mut Ui| {
            if let Some(book) = details {
                ui.label(RichText::new(name).font(serif_font(20.)).color(pal.text));
                let mut parts = Vec::new();
                if let Some(author) = book.author.as_ref().filter(|a| !a.trim().is_empty()) {
                    parts.push(author.clone());
                }
                parts.push(book.format_ext.to_uppercase());
                if let Some(pct) = book.progress_percent() {
                    parts.push(format!("{pct}%"));
                }
                ui.label(RichText::new(parts.join(" · ")).color(pal.muted));
                open = ui
                    .add_sized([ui.available_width(), TOUCH], primary("Abrir libro", pal))
                    .clicked();
            } else {
                ui.label(RichText::new(title).font(serif_font(21.)).color(pal.text));
                if !name.is_empty() {
                    ui.label(RichText::new(name).size(16.).color(pal.accent));
                }
            }
        };
        let mut ask = |ui: &mut Ui| {
            if details.is_some() {
                ui.label(RichText::new(title).size(15.).strong().color(pal.text));
            }
            ui.label(RichText::new(message).size(14.).color(pal.muted));
            ui.add_space(10.);
            ui.horizontal(|ui| {
                let w = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
                cancel = ui.add_sized([w, TOUCH], Button::new("Cancelar")).clicked();
                let btn = Button::new(RichText::new(confirm).strong().color(pal.error_fg))
                    .fill(pal.error_bg)
                    .stroke(Stroke::new(1_f32, pal.error_fg));
                remove = ui.add_sized([w, TOUCH], btn).clicked();
            });
        };
        let dismiss = sheet(ctx, "removal", width, pal, |ui| {
            if wide {
                ui.spacing_mut().item_spacing.x = 18.;
                ui.columns(2, |cols| {
                    cols[0].vertical(describe);
                    cols[1].vertical(ask);
                });
            } else {
                describe(ui);
                if details.is_some() {
                    ui.separator();
                }
                ui.add_space(4.);
                ask(ui);
            }
        });
        if cancel || dismiss {
            self.removal = None;
        } else if open {
            if let Some(Removal::Book(path, _)) = self.removal.take() {
                self.open_book_path(&path);
            }
        } else if remove {
            if let Some(item) = self.removal.take() {
                self.remove_item(item);
            }
        }
    }

    fn remove_item(&mut self, item: Removal) {
        match item {
            Removal::Book(path, _) => {
                if !self.library.remove_book(&path) {
                    return;
                }
                self.pending_covers.remove(&path);
                self.page_cache.remove_cover(&path.to_string_lossy());
                let _ = std::fs::remove_file(cover_cache_path(&cover_cache_dir(), &path));
                if self.library.recent.is_empty() {
                    self.shelf_filter.clear();
                    self.active_collection = None;
                }
            }
            Removal::Note(path, id, _) => {
                if !self.library.remove_note(&path, id) {
                    return;
                }
                if self.note_composer.editing_id == Some(id) {
                    self.note_composer.close();
                }
            }
            Removal::Bookmark(path, bm) => {
                let Some(index) = self
                    .library
                    .bookmarks_for(&path)
                    .iter()
                    .position(|stored| stored == &bm)
                else {
                    return;
                };
                self.library.remove_bookmark(&path, index);
            }
        }
        if let Err(error) = self.library.save_default() {
            self.status_error = Some(format!(
                "No se pudo guardar el cambio en la biblioteca. {error}"
            ));
        }
    }
}
