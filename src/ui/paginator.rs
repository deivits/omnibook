use crate::model::{Block, Book};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageLineKind {
    ChapterTitle,
    Heading(u8),
    Body,
    Quote,
    Code,
    ListItem,
    Separator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLine {
    pub kind: PageLineKind,
    pub block_index: Option<usize>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualTextPage {
    pub page_index: usize,
    pub chapter_index: usize,
    pub chapter_title: String,
    pub lines: Vec<PageLine>,
}

/// Deterministically paginates a text book into fixed-budget virtual pages without dropping words.
pub fn paginate_book(
    book: &Book,
    chars_per_line: usize,
    lines_per_page: usize,
) -> Vec<VirtualTextPage> {
    paginate_with(book, lines_per_page, |lines, kind, idx, text| {
        push_wrapped_lines(lines, kind, idx, text, chars_per_line.max(8) as f32, |_| 1.);
    })
}

pub(super) fn paginate_with(
    book: &Book,
    lines_per_page: usize,
    mut append: impl FnMut(&mut Vec<PageLine>, PageLineKind, Option<usize>, &str),
) -> Vec<VirtualTextPage> {
    let max_lines = lines_per_page.max(1);
    // Reserve the solo front face. Content starts on the first open spread.
    let mut pages = vec![VirtualTextPage {
        page_index: 0,
        chapter_index: 0,
        chapter_title: book.display_title().to_owned(),
        lines: Vec::new(),
    }];

    for (chapter_index, chapter) in book.chapters.iter().enumerate() {
        let mut lines: Vec<PageLine> = Vec::new();
        let title = chapter.title.trim();
        let titled = matches!(
            chapter.blocks.first(),
            Some(Block::Heading { text, .. }) if text.trim() == title && !title.is_empty()
        );
        if !title.is_empty() {
            append(
                &mut lines,
                PageLineKind::ChapterTitle,
                titled.then_some(0),
                title,
            );
        }
        for (idx, block) in chapter.blocks.iter().enumerate().skip(usize::from(titled)) {
            let (kind, text) = match block {
                Block::Heading { level, text } => (PageLineKind::Heading(*level), text),
                Block::Paragraph(text) => (PageLineKind::Body, text),
                Block::Quote(text) => (PageLineKind::Quote, text),
                Block::Code(text) => (PageLineKind::Code, text),
                Block::ListItem(text) => (PageLineKind::ListItem, text),
                Block::Separator => {
                    lines.push(PageLine {
                        kind: PageLineKind::Separator,
                        block_index: Some(idx),
                        text: String::new(),
                    });
                    continue;
                }
                Block::Image(_) => continue,
            };
            append(&mut lines, kind, Some(idx), text);
        }
        if lines.is_empty() {
            continue;
        }
        for chunk in lines.chunks(max_lines) {
            pages.push(VirtualTextPage {
                page_index: pages.len(),
                chapter_index,
                chapter_title: chapter.title.clone(),
                lines: chunk.to_vec(),
            });
        }
    }

    pages
}

pub(super) fn push_wrapped_lines(
    out: &mut Vec<PageLine>,
    kind: PageLineKind,
    block_index: Option<usize>,
    text: &str,
    limit: f32,
    mut measure: impl FnMut(char) -> f32,
) {
    let mut line = String::new();
    let mut used = 0.;
    let space = measure(' ');
    let mut flush = |line: &mut String| {
        out.push(PageLine {
            kind,
            block_index,
            text: std::mem::take(line),
        });
    };
    for word in text.split_whitespace() {
        let width: f32 = word.chars().map(&mut measure).sum();
        if !line.is_empty() {
            if used + space + width > limit {
                flush(&mut line);
                used = 0.;
            } else {
                line.push(' ');
                used += space;
            }
        }
        if width <= limit {
            line.push_str(word);
            used += width;
        } else {
            for ch in word.chars() {
                let w = measure(ch);
                if !line.is_empty() && used + w > limit {
                    flush(&mut line);
                    used = 0.;
                }
                line.push(ch);
                used += w;
            }
        }
    }
    if !line.is_empty() {
        flush(&mut line);
    }
}

/// Number of recto/verso spreads required for `total_pages` (page 0 sits alone on the right).
pub fn total_spreads(total_pages: usize) -> usize {
    if total_pages == 0 {
        0
    } else {
        total_pages / 2 + 1
    }
}

/// Returns `(left_page, right_page)` indices for a spread, following real recto/verso pairing.
pub fn spread_pages(spread_idx: usize, total_pages: usize) -> (Option<usize>, Option<usize>) {
    if total_pages == 0 || spread_idx >= total_spreads(total_pages) {
        return (None, None);
    }
    if spread_idx == 0 {
        return (None, Some(0));
    }
    let left_idx = spread_idx * 2 - 1;
    let right_idx = left_idx + 1;
    (
        (left_idx < total_pages).then_some(left_idx),
        (right_idx < total_pages).then_some(right_idx),
    )
}

/// Maps a 0-based page index back to its spread index.
pub fn page_to_spread(page_idx: usize) -> usize {
    page_idx.div_ceil(2)
}
