use std::cmp::Ordering;

use crate::model::{Block, Chapter};

const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

pub fn decode_cp1252(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if (0x80..=0x9F).contains(&b) {
            out.push(CP1252_HIGH[(b - 0x80) as usize]);
        } else {
            out.push(b as char);
        }
    }
    out
}

pub fn decode_text_auto(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16_le(&bytes[2..]);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16_be(&bytes[2..]);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => decode_cp1252(bytes),
    }
}

pub fn decode_utf16_le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    String::from_utf16_lossy(&units)
}

pub fn decode_utf16_be(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_be_bytes)
        .collect();
    String::from_utf16_lossy(&units)
}

pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch != '&' {
            out.push(ch);
            continue;
        }
        let rest = &input[i + 1..];
        let Some(semi_offset) = rest.find(';').filter(|&n| n > 0 && n <= 12) else {
            out.push('&');
            continue;
        };
        let entity = &rest[..semi_offset];
        if let Some(decoded) = resolve_entity(entity) {
            out.push_str(&decoded);
            let target = i + 1 + semi_offset;
            while let Some(&(pos, _)) = chars.peek() {
                chars.next();
                if pos == target {
                    break;
                }
            }
        } else {
            out.push('&');
        }
    }
    out
}

fn resolve_entity(entity: &str) -> Option<String> {
    if let Some(hex) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        let code = u32::from_str_radix(hex, 16).ok()?;
        return char::from_u32(code).map(|c| c.to_string());
    }
    if let Some(dec) = entity.strip_prefix('#') {
        let code = dec.parse::<u32>().ok()?;
        return char::from_u32(code).map(|c| c.to_string());
    }
    let mapped = match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "mdash" => "—",
        "ndash" => "–",
        "hellip" => "…",
        "laquo" => "«",
        "raquo" => "»",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "aacute" => "á",
        "eacute" => "é",
        "iacute" => "í",
        "oacute" => "ó",
        "uacute" => "ú",
        "ntilde" => "ñ",
        "Aacute" => "Á",
        "Eacute" => "É",
        "Iacute" => "Í",
        "Oacute" => "Ó",
        "Uacute" => "Ú",
        "Ntilde" => "Ñ",
        "uuml" => "ü",
        "Uuml" => "Ü",
        "iquest" => "¿",
        "iexcl" => "¡",
        _ => return None,
    };
    Some(mapped.to_owned())
}

pub fn html_to_blocks(html: &str) -> (Option<String>, Vec<Block>) {
    let mut title: Option<String> = None;
    let mut blocks: Vec<Block> = Vec::new();
    let mut current = String::new();
    let mut active_kind = BlockKind::Paragraph;
    let mut skip_depth: usize = 0;
    let mut in_title = false;
    let mut title_buf = String::new();

    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if html[i..].starts_with("<!--") {
                if let Some(end) = html[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                }
                break;
            }
            let Some(close) = html[i..].find('>') else {
                break;
            };
            let raw_tag = html[i + 1..i + close].trim();
            i += close + 1;
            let is_closing = raw_tag.starts_with('/');
            let tag_name = raw_tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();

            match tag_name.as_str() {
                "script" | "style" | "head" if !is_closing && tag_name != "head" => {
                    skip_depth += 1;
                }
                "script" | "style" if is_closing => {
                    skip_depth = skip_depth.saturating_sub(1);
                }
                "title" if !is_closing => {
                    in_title = true;
                    title_buf.clear();
                }
                "title" if is_closing => {
                    in_title = false;
                    let decoded = collapse_ws(&decode_html_entities(&title_buf));
                    if !decoded.is_empty() && title.is_none() {
                        title = Some(decoded);
                    }
                }
                "br" => current.push('\n'),
                "hr" => {
                    flush_block(&mut blocks, &mut current, active_kind);
                    blocks.push(Block::Separator);
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    flush_block(&mut blocks, &mut current, active_kind);
                    if is_closing {
                        active_kind = BlockKind::Paragraph;
                    } else {
                        let lvl = tag_name.as_bytes()[1].saturating_sub(b'0').clamp(1, 6);
                        active_kind = BlockKind::Heading(lvl);
                    }
                }
                "blockquote" => {
                    flush_block(&mut blocks, &mut current, active_kind);
                    active_kind = if is_closing {
                        BlockKind::Paragraph
                    } else {
                        BlockKind::Quote
                    };
                }
                "pre" => {
                    flush_block(&mut blocks, &mut current, active_kind);
                    active_kind = if is_closing {
                        BlockKind::Paragraph
                    } else {
                        BlockKind::Code
                    };
                }
                "li" => {
                    flush_block(&mut blocks, &mut current, active_kind);
                    active_kind = if is_closing {
                        BlockKind::Paragraph
                    } else {
                        BlockKind::ListItem
                    };
                }
                "p" | "div" | "section" | "article" | "tr" | "dt" | "dd" => {
                    flush_block(&mut blocks, &mut current, active_kind);
                    if is_closing {
                        active_kind = BlockKind::Paragraph;
                    }
                }
                _ => {}
            }
        } else {
            let next_tag = html[i..].find('<').map_or(bytes.len(), |n| i + n);
            let slice = &html[i..next_tag];
            if in_title {
                title_buf.push_str(slice);
            } else if skip_depth == 0 {
                current.push_str(slice);
            }
            i = next_tag;
        }
    }

    flush_block(&mut blocks, &mut current, active_kind);
    (title, blocks)
}

#[derive(Debug, Clone, Copy)]
enum BlockKind {
    Heading(u8),
    Paragraph,
    Quote,
    Code,
    ListItem,
}

fn flush_block(blocks: &mut Vec<Block>, current: &mut String, kind: BlockKind) {
    if current.is_empty() {
        return;
    }
    let decoded = decode_html_entities(current);
    current.clear();
    let cleaned = match kind {
        BlockKind::Code => decoded.trim_matches('\n').to_owned(),
        _ => collapse_ws(&decoded),
    };
    if cleaned.is_empty() {
        return;
    }
    let block = match kind {
        BlockKind::Heading(level) => Block::Heading {
            level,
            text: cleaned,
        },
        BlockKind::Paragraph => Block::Paragraph(cleaned),
        BlockKind::Quote => Block::Quote(cleaned),
        BlockKind::Code => Block::Code(cleaned),
        BlockKind::ListItem => Block::ListItem(cleaned),
    };
    blocks.push(block);
}

pub fn collapse_ws(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.chars() {
        if ch == '\n' {
            if !out.ends_with('\n') && !out.is_empty() {
                out.push('\n');
                prev_space = true;
            }
        } else if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_owned()
}

pub fn plain_text_to_chapters(text: &str, default_title: &str) -> Vec<Chapter> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut current_title = default_title.to_owned();
    let mut current_blocks: Vec<Block> = Vec::new();

    for raw_para in normalized.split("\n\n") {
        let trimmed = raw_para.trim();
        if trimmed.is_empty() {
            continue;
        }
        let first_line = trimmed.lines().next().unwrap_or("").trim();
        if is_chapter_heading(first_line) && trimmed.lines().count() == 1 {
            if !current_blocks.is_empty() {
                chapters.push(Chapter {
                    title: current_title,
                    page_index: None,
                    blocks: std::mem::take(&mut current_blocks),
                });
            }
            current_title = first_line.to_owned();
            current_blocks.push(Block::Heading {
                level: 1,
                text: first_line.to_owned(),
            });
        } else {
            current_blocks.push(Block::Paragraph(trimmed.to_owned()));
        }
    }

    if !current_blocks.is_empty() {
        chapters.push(Chapter {
            title: current_title,
            page_index: None,
            blocks: current_blocks,
        });
    }
    chapters
}

fn is_chapter_heading(line: &str) -> bool {
    if line.len() > 90 || line.is_empty() {
        return false;
    }
    let lower = line.to_lowercase();
    lower.starts_with("chapter ")
        || lower.starts_with("capítulo ")
        || lower.starts_with("capitulo ")
        || lower.starts_with("part ")
        || lower.starts_with("parte ")
        || lower.starts_with("prologue")
        || lower.starts_with("prólogo")
        || lower.starts_with("epilogue")
        || lower.starts_with("epílogo")
}

pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&c) = ia.peek() {
                    if c.is_ascii_digit() {
                        na.push(c);
                        ia.next();
                    } else {
                        break;
                    }
                }
                let mut nb = String::new();
                while let Some(&c) = ib.peek() {
                    if c.is_ascii_digit() {
                        nb.push(c);
                        ib.next();
                    } else {
                        break;
                    }
                }
                let va = na.trim_start_matches('0');
                let vb = nb.trim_start_matches('0');
                let ord = va
                    .len()
                    .cmp(&vb.len())
                    .then_with(|| va.cmp(vb))
                    .then_with(|| na.len().cmp(&nb.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(ca), Some(cb)) => {
                ia.next();
                ib.next();
                let ord = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}
