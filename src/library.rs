use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MAX_RECENT_BOOKS: usize = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ReaderTheme {
    #[default]
    Paper,
    Sepia,
    Obsidian,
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

fn path_key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl LibraryState {
    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut state: Self = serde_json::from_str(&raw).unwrap_or_default();
        state.recent.truncate(MAX_RECENT_BOOKS);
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
            RecentBook {
                path: key,
                title: if title.trim().is_empty() {
                    "Sin título".to_owned()
                } else {
                    title.trim().to_owned()
                },
                format_ext: format_ext.to_owned(),
                chapter_index: 0,
                page_index: 0,
                bookmarks: Vec::new(),
            }
        };

        let pos = (entry.chapter_index, entry.page_index);
        self.recent.insert(0, entry);
        self.recent.truncate(MAX_RECENT_BOOKS);
        pos
    }

    pub fn update_position(&mut self, path: &Path, chapter_index: usize, page_index: usize) {
        let key = path_key(path);
        if let Some(book) = self.recent.iter_mut().find(|b| b.path == key) {
            book.chapter_index = chapter_index;
            book.page_index = page_index;
        }
    }

    pub fn toggle_bookmark(
        &mut self,
        path: &Path,
        label: String,
        chapter_index: usize,
        page_index: usize,
    ) -> bool {
        let key = path_key(path);
        let Some(book) = self.recent.iter_mut().find(|b| b.path == key) else {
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
            .map(|b| b.bookmarks.as_slice())
            .unwrap_or(&[])
    }

    pub fn remove_bookmark(&mut self, path: &Path, idx: usize) {
        let key = path_key(path);
        if let Some(book) = self.recent.iter_mut().find(|b| b.path == key) {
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
}
