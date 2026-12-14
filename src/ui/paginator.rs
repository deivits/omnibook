use crate::model::{Block, Book};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    let max_chars = chars_per_line.max(8);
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
        if !chapter.title.trim().is_empty() {
            push_wrapped_lines(
                &mut lines,
                PageLineKind::ChapterTitle,
                None,
                chapter.title.trim(),
                max_chars,
            );
        }
        for (blk_idx, block) in chapter.blocks.iter().enumerate() {
            let b = Some(blk_idx);
            match block {
                Block::Heading { level, text } => {
                    push_wrapped_lines(
                        &mut lines,
                        PageLineKind::Heading(*level),
                        b,
                        text,
                        max_chars,
                    );
                }
                Block::Paragraph(text) => {
                    push_wrapped_lines(&mut lines, PageLineKind::Body, b, text, max_chars);
                }
                Block::Quote(text) => {
                    push_wrapped_lines(&mut lines, PageLineKind::Quote, b, text, max_chars);
                }
                Block::Code(text) => {
                    push_wrapped_lines(&mut lines, PageLineKind::Code, b, text, max_chars);
                }
                Block::ListItem(text) => {
                    push_wrapped_lines(&mut lines, PageLineKind::ListItem, b, text, max_chars);
                }
                Block::Separator => {
                    lines.push(PageLine {
                        kind: PageLineKind::Separator,
                        block_index: b,
                        text: String::new(),
                    });
                }
                Block::Image(_) => {}
            }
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

fn push_wrapped_lines(
    out: &mut Vec<PageLine>,
    kind: PageLineKind,
    block_index: Option<usize>,
    text: &str,
    max_chars: usize,
) {
    let mut current = String::new();
    let mut current_len = 0usize;

    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if word_len > max_chars {
            if !current.is_empty() {
                out.push(PageLine {
                    kind,
                    block_index,
                    text: std::mem::take(&mut current),
                });
                current_len = 0;
            }
            let mut chunk = String::new();
            let mut chunk_len = 0usize;
            for ch in word.chars() {
                chunk.push(ch);
                chunk_len += 1;
                if chunk_len == max_chars {
                    out.push(PageLine {
                        kind,
                        block_index,
                        text: std::mem::take(&mut chunk),
                    });
                    chunk_len = 0;
                }
            }
            if !chunk.is_empty() {
                current = chunk;
                current_len = chunk_len;
            }
            continue;
        }

        if current.is_empty() {
            current.push_str(word);
            current_len = word_len;
        } else if current_len + 1 + word_len <= max_chars {
            current.push(' ');
            current.push_str(word);
            current_len += 1 + word_len;
        } else {
            out.push(PageLine {
                kind,
                block_index,
                text: std::mem::take(&mut current),
            });
            current.push_str(word);
            current_len = word_len;
        }
    }

    if !current.is_empty() {
        out.push(PageLine {
            kind,
            block_index,
            text: current,
        });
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
