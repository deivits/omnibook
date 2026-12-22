use egui::Ui;

use super::{paper, VirtualBookState};
use crate::model::Book;
use crate::ui::page_flip::{BookSpreadLayout, PageFlipState};
use crate::ui::paginator::{page_to_spread, spread_pages, total_spreads, VirtualTextPage};

#[derive(Debug, Clone, Copy)]
struct Anchor {
    chapter: usize,
    block: Option<usize>,
    offset: usize,
}

impl Anchor {
    fn at(pages: &[VirtualTextPage], index: usize) -> Option<Self> {
        let page = pages.get(index)?;
        let block = page.lines.first()?.block_index;
        let offset = pages[..index]
            .iter()
            .rev()
            .take_while(|p| p.chapter_index == page.chapter_index)
            .flat_map(|p| p.lines.iter().rev())
            .take_while(|l| l.block_index == block)
            .map(|l| l.text.chars().filter(|c| !c.is_whitespace()).count())
            .sum();
        Some(Self {
            chapter: page.chapter_index,
            block,
            offset,
        })
    }

    fn locate(self, pages: &[VirtualTextPage]) -> Option<usize> {
        let mut offset = self.offset;
        let mut last = None;
        for page in pages
            .iter()
            .skip(1)
            .filter(|p| p.chapter_index == self.chapter)
        {
            for line in page.lines.iter().filter(|l| l.block_index == self.block) {
                last = Some(page.page_index);
                let len = line.text.chars().filter(|c| !c.is_whitespace()).count();
                if offset < len || offset == 0 {
                    return last;
                }
                offset -= len;
            }
        }
        last
    }
}

impl VirtualBookState {
    pub(super) fn pages_at(&self, index: usize, total: usize) -> (Option<usize>, Option<usize>) {
        if self.single {
            (None, (index < total).then_some(index))
        } else {
            spread_pages(index, total)
        }
    }

    pub(super) fn count(&self, total: usize) -> usize {
        if self.single {
            total
        } else {
            total_spreads(total)
        }
    }

    pub(super) fn index_of(&self, page: usize) -> usize {
        if self.single {
            page
        } else {
            page_to_spread(page)
        }
    }

    pub(super) fn active_page(&self, total: usize) -> usize {
        let (left, right) = self.pages_at(self.spread_index, total);
        self.selected_page
            .filter(|p| Some(*p) == left || Some(*p) == right)
            .or(left)
            .or(right)
            .unwrap_or(0)
    }

    pub(super) fn prepare(
        &mut self,
        ui: &Ui,
        book: &Book,
        layout: &BookSpreadLayout,
        size: f32,
        single: bool,
    ) -> bool {
        let visual = Self::uses_visual_spreads(book);
        let key = (
            book.source_path.clone(),
            layout.page_w as u32,
            layout.page_h as u32,
            size.to_bits(),
        );
        let reflow = !visual && self.layout_key.as_ref() != Some(&key);
        if self.single == single && !reflow {
            return false;
        }
        let current = if visual {
            self.active_page(book.visual_pages.len())
        } else if self.text_pages.is_empty() {
            self.selected_page
                .unwrap_or_else(|| self.spread_index.saturating_mul(2).saturating_sub(1))
        } else {
            self.active_page(self.text_pages.len())
        };
        self.single = single;
        let mut page = current;
        if reflow {
            let anchor = Anchor::at(&self.text_pages, current);
            self.text_pages = paper::paginate(ui, book, layout, size);
            self.layout_key = Some(key);
            if let Some((chapter, block)) = self.pending_chapter.take() {
                page = match block {
                    Some(index) => self.sync_to_block(chapter, index),
                    None => self.sync_to_chapter(chapter),
                }
                .unwrap_or(0);
            } else if let Some(found) = anchor.and_then(|a| a.locate(&self.text_pages)) {
                page = found;
            }
            page = page.min(self.text_pages.len().saturating_sub(1));
        }
        self.spread_index = self.index_of(page);
        self.selected_page = Some(page);
        self.flip = PageFlipState::Idle;
        page != current
    }
}
