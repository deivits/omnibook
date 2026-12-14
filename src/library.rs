use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::BookFormat;
use crate::study::{NoteColor, StudyNote};

pub const MAX_LIBRARY_BOOKS: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReaderTheme {
    #[default]
    Paper,
    Sepia,
    Obsidian,
    Botanical,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryStats {
    pub total_books: usize,
    pub in_progress: usize,
    pub total_bookmarks: usize,
    pub total_notes: usize,
    pub total_pages: usize,
    pub formats: Vec<(String, usize)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bookmark {
    pub label: String,
    pub chapter_index: usize,
    pub page_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentBook {
    pub path: String,
    pub title: String,
    pub format_ext: String,
    pub chapter_index: usize,
    pub page_index: usize,
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub notes: Vec<StudyNote>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub first_page_excerpt: String,
    #[serde(default)]
    pub total_pages: usize,
}

impl RecentBook {
    fn new_entry(
        path: String,
        title: &str,
        format_ext: &str,
        author: Option<String>,
        first_page_excerpt: String,
        total_pages: usize,
    ) -> Self {
        let clean = title.trim();
        Self {
            path,
            title: if clean.is_empty() {
                "Sin título".to_owned()
            } else {
                clean.to_owned()
            },
            format_ext: format_ext.to_owned(),
            chapter_index: 0,
            page_index: 0,
            bookmarks: Vec::new(),
            notes: Vec::new(),
            author,
            first_page_excerpt,
            total_pages,
        }
    }

    /// Returns reading progress `1..=100` when the reader has advanced past the start of the book.
    pub fn progress_percent(&self) -> Option<u8> {
        if self.total_pages <= 1 || (self.page_index == 0 && self.chapter_index == 0) {
            return None;
        }
        let pct = ((self.page_index + 1) * 100) / self.total_pages;
        Some(pct.clamp(1, 100) as u8)
    }

    /// Derives a clean, human-readable collection name from the book's parent directory.
    pub fn collection_name(&self) -> String {
        let parent = Path::new(&self.path)
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::trim)
            .unwrap_or("");
        let lower = parent.to_ascii_lowercase();
        if parent.is_empty()
            || matches!(
                lower.as_str(),
                "downloads" | "descargas" | "documents" | "documentos" | "home" | "tmp"
            )
        {
            return "General".to_owned();
        }
        let clean = parent.replace(['_', '-'], " ");
        let joined = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        if joined.is_empty() {
            "General".to_owned()
        } else {
            joined
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryState {
    pub theme: ReaderTheme,
    pub font_size: f32,
    pub zoom: f32,
    pub recent: Vec<RecentBook>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            theme: ReaderTheme::Paper,
            font_size: 17.0,
            zoom: 1.0,
            recent: Vec::new(),
        }
    }
}

pub fn default_state_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|s| !s.is_empty()) {
        return PathBuf::from(xdg).join("omnibook").join("state.json");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("omnibook")
            .join("state.json");
    }
    PathBuf::from("omnibook").join("state.json")
}

/// Directory where extracted book cover PNG thumbnails are persisted.
pub fn cover_cache_dir() -> PathBuf {
    default_state_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("covers")
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl LibraryState {
    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut state: Self = serde_json::from_str(&raw).unwrap_or_default();
        state.recent.truncate(MAX_LIBRARY_BOOKS);
        state
    }

    pub fn load_default() -> Self {
        Self::load_from(&default_state_path())
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec_pretty(self)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;

        let mut tmp_os = path.as_os_str().to_os_string();
        tmp_os.push(".tmp");
        let tmp_path = PathBuf::from(tmp_os);
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, path)
    }

    pub fn save_default(&self) -> io::Result<()> {
        self.save_to(&default_state_path())
    }

    pub fn record_open(&mut self, path: &Path, title: &str, format_ext: &str) -> (usize, usize) {
        let key = path_key(path);
        let entry = if let Some(idx) = self.recent.iter().position(|b| b.path == key) {
            let mut existing = self.recent.remove(idx);
            if !title.trim().is_empty() {
                existing.title = title.trim().to_owned();
            }
            existing.format_ext = format_ext.to_owned();
            existing
        } else {
            RecentBook::new_entry(key, title, format_ext, None, String::new(), 0)
        };

        let pos = (entry.chapter_index, entry.page_index);
        self.recent.insert(0, entry);
        self.recent.truncate(MAX_LIBRARY_BOOKS);
        pos
    }

    /// Inserts or updates a book on the shelf while preserving reading progress and bookmarks.
    pub fn upsert_shelf_book(
        &mut self,
        path: &Path,
        title: &str,
        author: Option<String>,
        format_ext: &str,
        first_page_excerpt: String,
        total_pages: usize,
    ) {
        let key = path_key(path);
        if let Some(existing) = self.recent.iter_mut().find(|b| b.path == key) {
            if !title.trim().is_empty() {
                existing.title = title.trim().to_owned();
            }
            if author.is_some() {
                existing.author = author;
            }
            existing.format_ext = format_ext.to_owned();
            if !first_page_excerpt.trim().is_empty() {
                existing.first_page_excerpt = first_page_excerpt;
            }
            if total_pages > 0 {
                existing.total_pages = total_pages;
            }
            return;
        }
        self.recent.insert(
            0,
            RecentBook::new_entry(
                key,
                title,
                format_ext,
                author,
                first_page_excerpt,
                total_pages,
            ),
        );
        self.recent.truncate(MAX_LIBRARY_BOOKS);
    }

    /// Bulk-imports discovered book paths without overwriting existing books or progress.
    pub fn import_shelf_paths(&mut self, paths: &[PathBuf]) -> usize {
        let mut added = 0usize;
        for path in paths {
            let Some(fmt) = BookFormat::from_path(path) else {
                continue;
            };
            let key = path_key(path);
            if self.recent.iter().any(|b| b.path == key) {
                continue;
            }
            if self.recent.len() >= MAX_LIBRARY_BOOKS {
                break;
            }
            let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            self.recent.push(RecentBook::new_entry(
                key,
                title,
                fmt.extension(),
                None,
                String::new(),
                0,
            ));
            added += 1;
        }
        added
    }

    /// Removes a book from the shelf by path, returning true when an entry was removed.
    pub fn remove_book(&mut self, path: &Path) -> bool {
        let key = path_key(path);
        let prev = self.recent.len();
        self.recent.retain(|b| b.path != key);
        self.recent.len() != prev
    }

    pub fn update_position(&mut self, path: &Path, chapter_index: usize, page_index: usize) {
        if let Some(book) = self.find_mut(path) {
            book.chapter_index = chapter_index;
            book.page_index = page_index;
        }
    }

    fn find_mut(&mut self, path: &Path) -> Option<&mut RecentBook> {
        let key = path_key(path);
        self.recent.iter_mut().find(|b| b.path == key)
    }

    pub fn toggle_bookmark(
        &mut self,
        path: &Path,
        label: String,
        chapter_index: usize,
        page_index: usize,
    ) -> bool {
        let Some(book) = self.find_mut(path) else {
            return false;
        };
        if let Some(pos) = book
            .bookmarks
            .iter()
            .position(|b| b.chapter_index == chapter_index && b.page_index == page_index)
        {
            book.bookmarks.remove(pos);
            false
        } else {
            book.bookmarks.push(Bookmark {
                label,
                chapter_index,
                page_index,
            });
            true
        }
    }

    pub fn bookmarks_for(&self, path: &Path) -> &[Bookmark] {
        let key = path_key(path);
        self.recent
            .iter()
            .find(|b| b.path == key)
            .map_or(&[], |b| b.bookmarks.as_slice())
    }

    pub fn remove_bookmark(&mut self, path: &Path, idx: usize) {
        if let Some(book) = self.find_mut(path) {
            if idx < book.bookmarks.len() {
                book.bookmarks.remove(idx);
            }
        }
    }

    pub fn has_bookmark(&self, path: &Path, chapter_index: usize, page_index: usize) -> bool {
        self.bookmarks_for(path)
            .iter()
            .any(|b| b.chapter_index == chapter_index && b.page_index == page_index)
    }

    pub fn notes_for(&self, path: &Path) -> &[StudyNote] {
        let key = path_key(path);
        self.recent
            .iter()
            .find(|b| b.path == key)
            .map_or(&[], |b| b.notes.as_slice())
    }

    pub fn note_for_block(
        &self,
        path: &Path,
        chapter_index: usize,
        block_index: usize,
    ) -> Option<&StudyNote> {
        self.notes_for(path)
            .iter()
            .find(|n| n.chapter_index == chapter_index && n.block_index == Some(block_index))
    }

    /// Adds a study note to `path`, assigning a unique monotonic id, or returns 0 if book is unknown.
    pub fn add_note(&mut self, path: &Path, mut note: StudyNote) -> u64 {
        let Some(book) = self.find_mut(path) else {
            return 0;
        };
        note.id = book.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
        let id = note.id;
        book.notes.push(note);
        id
    }

    pub fn update_note(
        &mut self,
        path: &Path,
        note_id: u64,
        text: String,
        color: NoteColor,
    ) -> bool {
        let Some(book) = self.find_mut(path) else {
            return false;
        };
        if let Some(existing) = book.notes.iter_mut().find(|n| n.id == note_id) {
            existing.note = text;
            existing.color = color;
            true
        } else {
            false
        }
    }

    pub fn remove_note(&mut self, path: &Path, note_id: u64) -> bool {
        let Some(book) = self.find_mut(path) else {
            return false;
        };
        let prev = book.notes.len();
        book.notes.retain(|n| n.id != note_id);
        book.notes.len() != prev
    }

    pub fn collections_summary(&self) -> Vec<(String, usize)> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for book in &self.recent {
            *counts.entry(book.collection_name()).or_insert(0) += 1;
        }
        let mut out: Vec<(String, usize)> = counts.into_iter().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    pub fn stats(&self) -> LibraryStats {
        let mut fmt_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut stats = LibraryStats {
            total_books: self.recent.len(),
            ..Default::default()
        };
        for book in &self.recent {
            if book.progress_percent().is_some() || book.page_index > 0 || book.chapter_index > 0 {
                stats.in_progress += 1;
            }
            stats.total_bookmarks += book.bookmarks.len();
            stats.total_notes += book.notes.len();
            stats.total_pages += book.total_pages;
            *fmt_counts
                .entry(book.format_ext.to_uppercase())
                .or_insert(0) += 1;
        }
        let mut formats: Vec<(String, usize)> = fmt_counts.into_iter().collect();
        formats.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        stats.formats = formats;
        stats
    }
}
