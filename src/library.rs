use std::path::Path;

use serde::{Deserialize, Serialize};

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

impl LibraryState {
    pub fn load_default() -> Self {
        Self::default()
    }

    pub fn save_default(&self) -> std::io::Result<()> {
        Ok(())
    }

    pub fn record_open(&mut self, _path: &Path, _title: &str, _format_ext: &str) {}
}
