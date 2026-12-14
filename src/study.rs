use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::library::Bookmark;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum NoteColor {
    #[default]
    Amber,
    Sage,
    Cobalt,
    Rose,
}

impl NoteColor {
    pub const ALL: [Self; 4] = [Self::Amber, Self::Sage, Self::Cobalt, Self::Rose];

    pub fn label(self) -> &'static str {
        match self {
            Self::Amber => "Clave",
            Self::Sage => "Concepto",
            Self::Cobalt => "Cita",
            Self::Rose => "Revisar",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudyNote {
    pub id: u64,
    pub chapter_index: usize,
    pub page_index: usize,
    #[serde(default)]
    pub block_index: Option<usize>,
    #[serde(default)]
    pub quote: String,
    pub note: String,
    #[serde(default)]
    pub color: NoteColor,
    #[serde(default)]
    pub created_at: String,
}

/// Folds case and common Latin diacritics so search matches with or without accents.
pub fn fold_for_search(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        push_folded_char(&mut out, ch);
    }
    out
}

fn push_folded_char(out: &mut String, ch: char) {
    let mapped = match ch {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => {
            Some('a')
        }
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => Some('e'),
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => Some('i'),
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' => Some('o'),
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => Some('u'),
        'ñ' | 'Ñ' => Some('n'),
        'ç' | 'Ç' => Some('c'),
        'ý' | 'ÿ' | 'Ý' => Some('y'),
        _ => None,
    };
    if let Some(c) = mapped {
        out.push(c);
    } else {
        for lc in ch.to_lowercase() {
            out.push(lc);
        }
    }
}

/// Finds `folded_needle` inside `text` ignoring case and diacritics, returning a centered snippet.
pub fn find_centered_snippet(text: &str, folded_needle: &str, max_chars: usize) -> Option<String> {
    if folded_needle.is_empty() {
        return None;
    }
    let quick_folded = fold_for_search(text);
    if !quick_folded.contains(folded_needle) {
        return None;
    }
    let clean: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut folded = String::with_capacity(clean.len());
    let mut folded_byte_to_clean_char = Vec::with_capacity(clean.len());
    for (char_idx, ch) in clean.chars().enumerate() {
        let before = folded.len();
        push_folded_char(&mut folded, ch);
        let added = folded.len() - before;
        folded_byte_to_clean_char.extend(std::iter::repeat_n(char_idx, added));
    }

    let match_byte = folded.find(folded_needle)?;
    let match_char = folded_byte_to_clean_char
        .get(match_byte)
        .copied()
        .unwrap_or(0);
    let needle_chars = folded_needle.chars().count();
    let total_chars = clean.chars().count();
    if total_chars <= max_chars {
        return Some(clean);
    }

    let half = max_chars.saturating_sub(needle_chars) / 2;
    let start = match_char
        .saturating_sub(half)
        .min(total_chars.saturating_sub(max_chars));
    let end = (start + max_chars).min(total_chars);
    let slice: String = clean.chars().skip(start).take(end - start).collect();

    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(slice.trim());
    if end < total_chars {
        out.push('…');
    }
    Some(out)
}

/// Formats study notes and bookmarks into clean Obsidian-ready Markdown with YAML frontmatter.
pub fn format_study_notes_markdown(
    title: &str,
    author: Option<&str>,
    source_path: &Path,
    bookmarks: &[Bookmark],
    notes: &[StudyNote],
    date_str: &str,
) -> String {
    let mut out = String::new();
    let esc_title = escape_yaml(title);
    let esc_source = escape_yaml(&source_path.display().to_string());
    let _ = writeln!(out, "---");
    let _ = writeln!(out, "type: notas_lectura");
    let _ = writeln!(out, "book: \"{esc_title}\"");
    if let Some(a) = author.filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(out, "author: \"{}\"", escape_yaml(a.trim()));
    }
    let _ = writeln!(out, "source: \"{esc_source}\"");
    let _ = writeln!(out, "exported: {date_str}");
    let _ = writeln!(out, "tags:\n  - omnibook\n  - lectura\n  - notas");
    let _ = writeln!(out, "---\n");

    let _ = writeln!(out, "# Notas de lectura: {title}\n");
    if let Some(a) = author.filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(out, "**Autor:** {}  ", a.trim());
    }
    let _ = writeln!(out, "**Archivo:** `{}`\n", source_path.display());

    let mut ordered_notes: Vec<&StudyNote> = notes.iter().collect();
    ordered_notes.sort_by_key(|n| {
        (
            n.page_index,
            n.chapter_index,
            n.block_index.unwrap_or(0),
            n.id,
        )
    });

    let _ = writeln!(out, "## Notas y resaltados ({})\n", ordered_notes.len());
    if ordered_notes.is_empty() {
        let _ = writeln!(out, "_Sin notas registradas._\n");
    } else {
        for item in ordered_notes {
            let loc = format!(
                "Pág. {} · Cap. {}",
                item.page_index + 1,
                item.chapter_index + 1
            );
            let date_suffix = if item.created_at.trim().is_empty() {
                String::new()
            } else {
                format!(" · {}", item.created_at.trim())
            };
            let _ = writeln!(out, "### [{}] {loc}{date_suffix}\n", item.color.label());
            if !item.quote.trim().is_empty() {
                for line in item.quote.trim().lines() {
                    let _ = writeln!(out, "> {}", line.trim());
                }
                out.push('\n');
            }
            if !item.note.trim().is_empty() {
                let _ = writeln!(out, "{}\n", item.note.trim());
            }
        }
    }

    if !bookmarks.is_empty() {
        let _ = writeln!(out, "## Marcadores ({})\n", bookmarks.len());
        for bm in bookmarks {
            let _ = writeln!(
                out,
                "- **{}** (Pág. {}, Cap. {})",
                bm.label,
                bm.page_index + 1,
                bm.chapter_index + 1
            );
        }
        out.push('\n');
    }

    out
}

/// Resolves the default Obsidian-friendly export path for a book's study notes.
pub fn default_notes_export_path(title: &str) -> PathBuf {
    let slug = slugify_filename(title);
    let filename = format!("{slug}_Notas.md");
    if let Some(home) = std::env::var_os("HOME").filter(|s| !s.is_empty()) {
        let home_dir = PathBuf::from(home);
        let vault_books = home_dir.join("KnowledgeOS").join("Libros");
        if vault_books.is_dir() {
            return vault_books.join(filename);
        }
        let docs = home_dir.join("Documents");
        if docs.is_dir() {
            return docs.join(filename);
        }
        return home_dir.join(filename);
    }
    PathBuf::from(filename)
}

/// Writes exported study notes atomically to disk via a sibling `.tmp` file.
pub fn export_study_notes_to_file(path: &Path, markdown: &str) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = PathBuf::from(tmp_os);
    fs::write(&tmp_path, markdown)?;
    fs::rename(&tmp_path, path)
}

/// Returns the current UTC calendar date (`YYYY-MM-DD`) without external date crates.
pub fn today_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}")
}

fn escape_yaml(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

fn slugify_filename(title: &str) -> String {
    let folded = fold_for_search(title);
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in folded.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "omnibook".to_owned()
    } else {
        trimmed.to_owned()
    }
}
