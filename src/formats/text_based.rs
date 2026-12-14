use std::path::Path;

use crate::encoding::{decode_cp1252, decode_text_auto, html_to_blocks, plain_text_to_chapters};
use crate::formats::{chapters_from_blocks, fallback_title};
use crate::model::{Book, BookError, BookFormat, BookMetadata, ViewMode};

pub fn load_txt(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let text = decode_text_auto(data);
    let title = fallback_title(path);
    let chapters = plain_text_to_chapters(&text, &title);
    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: "TXT" });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Txt,
        metadata: BookMetadata {
            title,
            ..Default::default()
        },
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

pub fn load_html(path: &Path, data: &[u8], format: BookFormat) -> Result<Book, BookError> {
    let label = if format == BookFormat::Htm {
        "HTM"
    } else {
        "HTML"
    };
    let text = decode_text_auto(data);
    let (parsed_title, blocks) = html_to_blocks(&text);
    if blocks.is_empty() {
        return Err(BookError::EmptyDocument { format: label });
    }
    let title = parsed_title.unwrap_or_else(|| fallback_title(path));
    let chapters = chapters_from_blocks(blocks, &title);
    Ok(Book {
        source_path: path.to_path_buf(),
        format,
        metadata: BookMetadata {
            title,
            ..Default::default()
        },
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

pub fn load_rtf(path: &Path, data: &[u8]) -> Result<Book, BookError> {
    let trimmed = data
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map_or(&[][..], |idx| &data[idx..]);
    if !trimmed.starts_with(b"{\\rtf") {
        return Err(BookError::ParseFailure {
            format: "RTF",
            detail: "cabecera RTF '{\\rtf' no encontrada".to_owned(),
        });
    }

    let parsed = parse_rtf_bytes(trimmed);
    let title = parsed.title.unwrap_or_else(|| fallback_title(path));
    let chapters = plain_text_to_chapters(&parsed.body, &title);
    if chapters.is_empty() {
        return Err(BookError::EmptyDocument { format: "RTF" });
    }
    Ok(Book {
        source_path: path.to_path_buf(),
        format: BookFormat::Rtf,
        metadata: BookMetadata {
            title,
            author: parsed.author,
            ..Default::default()
        },
        chapters,
        visual_pages: Vec::new(),
        toc: Vec::new(),
        preferred_view: ViewMode::ReflowText,
        warnings: Vec::new(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InfoField {
    None,
    Title,
    Author,
}

#[derive(Debug, Clone)]
struct RtfGroupState {
    skip: bool,
    uc: usize,
    in_info: bool,
    info_field: InfoField,
}

impl Default for RtfGroupState {
    fn default() -> Self {
        Self {
            skip: false,
            uc: 1,
            in_info: false,
            info_field: InfoField::None,
        }
    }
}

struct RtfOutput {
    body: String,
    title: Option<String>,
    author: Option<String>,
}

struct RtfBuffers {
    body: String,
    title: String,
    author: String,
}

impl RtfBuffers {
    fn push(&mut self, state: Option<&RtfGroupState>, text: &str) {
        let Some(st) = state else { return };
        if st.skip {
            return;
        }
        if st.in_info {
            match st.info_field {
                InfoField::Title => self.title.push_str(text),
                InfoField::Author => self.author.push_str(text),
                InfoField::None => {}
            }
        } else {
            self.body.push_str(text);
        }
    }
}

fn parse_rtf_bytes(data: &[u8]) -> RtfOutput {
    let mut stack = vec![RtfGroupState::default()];
    let mut out = RtfBuffers {
        body: String::new(),
        title: String::new(),
        author: String::new(),
    };
    let mut skip_chars = 0usize;
    let mut i = 0usize;

    while i < data.len() {
        match data[i] {
            b'{' => {
                stack.push(stack.last().cloned().unwrap_or_default());
                skip_chars = 0;
                i += 1;
            }
            b'}' => {
                if stack.len() > 1 {
                    stack.pop();
                }
                skip_chars = 0;
                i += 1;
            }
            b'\\' => parse_rtf_escape(data, &mut i, &mut stack, &mut skip_chars, &mut out),
            b'\r' | b'\n' => i += 1,
            first => {
                let end = (i + utf8_char_width(first)).min(data.len());
                let slice = &data[i..end];
                i = end;
                if skip_chars > 0 {
                    skip_chars -= 1;
                    continue;
                }
                let text = match std::str::from_utf8(slice) {
                    Ok(s) => s.to_owned(),
                    Err(_) => decode_cp1252(slice),
                };
                out.push(stack.last(), &text);
            }
        }
    }

    RtfOutput {
        body: out.body,
        title: non_empty_trimmed(&out.title),
        author: non_empty_trimmed(&out.author),
    }
}

fn parse_rtf_escape(
    data: &[u8],
    i: &mut usize,
    stack: &mut [RtfGroupState],
    skip_chars: &mut usize,
    out: &mut RtfBuffers,
) {
    *i += 1;
    if *i >= data.len() {
        return;
    }
    let next = data[*i];
    if next == b'\'' {
        *i += 1;
        let hex = data
            .get(*i..*i + 2)
            .and_then(|s| std::str::from_utf8(s).ok())
            .and_then(|s| u8::from_str_radix(s, 16).ok());
        if let Some(byte) = hex {
            *i += 2;
            if *skip_chars > 0 {
                *skip_chars -= 1;
            } else {
                out.push(stack.last(), &decode_cp1252(&[byte]));
            }
        }
        return;
    }
    if !next.is_ascii_alphabetic() {
        *i += 1;
        match next {
            b'*' => {
                if let Some(top) = stack.last_mut() {
                    top.skip = true;
                }
            }
            b'\\' | b'{' | b'}' => {
                if *skip_chars > 0 {
                    *skip_chars -= 1;
                } else {
                    out.push(stack.last(), &String::from(next as char));
                }
            }
            b'~' => out.push(stack.last(), " "),
            b'_' => out.push(stack.last(), "-"),
            b'\r' | b'\n' => out.push(stack.last(), "\n\n"),
            _ => {}
        }
        return;
    }

    let word_start = *i;
    while *i < data.len() && data[*i].is_ascii_alphabetic() {
        *i += 1;
    }
    let word = &data[word_start..*i];
    let param = parse_rtf_param(data, i);
    if *i < data.len() && data[*i] == b' ' {
        *i += 1;
    }
    handle_rtf_word(word, param, stack, skip_chars, out);
}

fn parse_rtf_param(data: &[u8], i: &mut usize) -> Option<i32> {
    let start = *i;
    if *i < data.len() && data[*i] == b'-' {
        *i += 1;
    }
    let digits = *i;
    while *i < data.len() && data[*i].is_ascii_digit() {
        *i += 1;
    }
    if *i == digits {
        *i = start;
        return None;
    }
    std::str::from_utf8(&data[start..*i]).ok()?.parse().ok()
}

fn handle_rtf_word(
    word: &[u8],
    param: Option<i32>,
    stack: &mut [RtfGroupState],
    skip_chars: &mut usize,
    out: &mut RtfBuffers,
) {
    if is_ignorable_destination(word) {
        if let Some(top) = stack.last_mut() {
            top.skip = true;
        }
        return;
    }
    match word {
        b"info" => {
            if let Some(top) = stack.last_mut() {
                top.in_info = true;
            }
        }
        b"title" => {
            if let Some(top) = stack.last_mut().filter(|g| g.in_info) {
                top.info_field = InfoField::Title;
            }
        }
        b"author" => {
            if let Some(top) = stack.last_mut().filter(|g| g.in_info) {
                top.info_field = InfoField::Author;
            }
        }
        b"uc" => {
            if let (Some(top), Some(n)) = (stack.last_mut(), param) {
                top.uc = n.max(0) as usize;
            }
        }
        b"u" => {
            if let Some(n) = param {
                let code = if n < 0 { (n + 65536) as u32 } else { n as u32 };
                if let Some(ch) = char::from_u32(code) {
                    out.push(stack.last(), &ch.to_string());
                }
                *skip_chars = stack.last().map_or(1, |g| g.uc);
            }
        }
        b"par" | b"page" => out.push(stack.last(), "\n\n"),
        b"line" => out.push(stack.last(), "\n"),
        b"tab" => out.push(stack.last(), "\t"),
        b"emdash" => out.push(stack.last(), "—"),
        b"endash" => out.push(stack.last(), "–"),
        b"lquote" => out.push(stack.last(), "‘"),
        b"rquote" => out.push(stack.last(), "’"),
        b"ldblquote" => out.push(stack.last(), "“"),
        b"rdblquote" => out.push(stack.last(), "”"),
        b"bullet" => out.push(stack.last(), "•"),
        _ => {}
    }
}

fn is_ignorable_destination(word: &[u8]) -> bool {
    matches!(
        word,
        b"fonttbl"
            | b"colortbl"
            | b"stylesheet"
            | b"pict"
            | b"object"
            | b"header"
            | b"footer"
            | b"headerl"
            | b"headerr"
            | b"headerf"
            | b"footerl"
            | b"footerr"
            | b"footerf"
            | b"fldinst"
            | b"listtable"
            | b"listoverridetable"
            | b"revtbl"
            | b"rsidtbl"
            | b"xmlnstbl"
            | b"themedata"
            | b"colorschememapping"
            | b"latentstyles"
            | b"datastore"
            | b"generator"
    )
}

fn utf8_char_width(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if (first & 0xE0) == 0xC0 {
        2
    } else if (first & 0xF0) == 0xE0 {
        3
    } else if (first & 0xF8) == 0xF0 {
        4
    } else {
        1
    }
}

fn non_empty_trimmed(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_owned())
    }
}
