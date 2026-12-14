use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use crate::formats::{extract_pdf_chapters, open_book_fast, render_visual_page};
use crate::model::{Book, BookError, BookFormat, Chapter, PageImage, VisualPageSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPriority {
    Visible,
    Prefetch,
}

#[derive(Debug)]
pub struct RenderedPage {
    pub generation: u64,
    pub page_idx: usize,
    pub dpi: u16,
    pub result: Result<PageImage, String>,
}

struct RenderJob {
    generation: u64,
    page_idx: usize,
    dpi: u16,
    source: VisualPageSource,
}

const MAX_PREFETCH_QUEUE: usize = 4;

struct RenderQueue {
    generation: u64,
    closed: bool,
    high: VecDeque<RenderJob>,
    low: VecDeque<RenderJob>,
    in_flight: HashSet<(u64, usize, u16)>,
}

/// Dedicated single-thread background worker for rendering visual pages with priority and cancellation.
pub struct PageRenderWorker {
    shared: Arc<(Mutex<RenderQueue>, Condvar)>,
    repaint_ctx: Arc<Mutex<Option<egui::Context>>>,
    rx: Receiver<RenderedPage>,
}

impl Default for PageRenderWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl PageRenderWorker {
    pub fn new() -> Self {
        let shared = Arc::new((
            Mutex::new(RenderQueue {
                generation: 1,
                closed: false,
                high: VecDeque::new(),
                low: VecDeque::new(),
                in_flight: HashSet::new(),
            }),
            Condvar::new(),
        ));
        let (tx, rx) = mpsc::channel();
        let worker_shared = Arc::clone(&shared);
        let repaint_ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let worker_ctx = Arc::clone(&repaint_ctx);

        thread::spawn(move || loop {
            let job = {
                let (lock, cvar) = &*worker_shared;
                let Ok(mut q) = lock.lock() else { break };
                while q.high.is_empty() && q.low.is_empty() && !q.closed {
                    let Ok(guard) = cvar.wait(q) else { return };
                    q = guard;
                }
                if q.closed {
                    break;
                }
                let next = q.high.pop_front().or_else(|| q.low.pop_front());
                match next {
                    Some(j) if j.generation == q.generation => j,
                    _ => continue,
                }
            };

            let result = render_visual_page(&job.source, job.dpi).map_err(|e| e.to_string());

            let still_valid = {
                let (lock, _) = &*worker_shared;
                let Ok(mut q) = lock.lock() else { break };
                q.in_flight.remove(&(job.generation, job.page_idx, job.dpi));
                !q.closed && job.generation == q.generation
            };

            if still_valid {
                if tx
                    .send(RenderedPage {
                        generation: job.generation,
                        page_idx: job.page_idx,
                        dpi: job.dpi,
                        result,
                    })
                    .is_err()
                {
                    break;
                }
                if let Ok(guard) = worker_ctx.lock() {
                    if let Some(ctx) = guard.as_ref() {
                        ctx.request_repaint();
                    }
                }
            }
        });

        Self {
            shared,
            repaint_ctx,
            rx,
        }
    }

    pub fn attach_repaint_ctx(&self, ctx: egui::Context) {
        if let Ok(mut guard) = self.repaint_ctx.lock() {
            *guard = Some(ctx);
        }
    }

    pub fn queued_prefetch_len(&self) -> usize {
        self.shared.0.lock().map(|q| q.low.len()).unwrap_or(0)
    }

    pub fn generation(&self) -> u64 {
        self.shared
            .0
            .lock()
            .map(|q| q.generation)
            .unwrap_or_default()
    }

    /// Advances the active generation and drops all queued stale render jobs.
    pub fn invalidate(&self) -> u64 {
        let (lock, _) = &*self.shared;
        let Ok(mut q) = lock.lock() else { return 0 };
        q.generation = q.generation.wrapping_add(1).max(1);
        q.high.clear();
        q.low.clear();
        q.in_flight.clear();
        q.generation
    }

    /// Enqueues a render job for the active generation, promoting prefetched jobs when needed.
    pub fn request(
        &self,
        generation: u64,
        page_idx: usize,
        dpi: u16,
        source: VisualPageSource,
        priority: RenderPriority,
    ) -> bool {
        let (lock, cvar) = &*self.shared;
        let Ok(mut q) = lock.lock() else {
            return false;
        };
        if q.closed || generation != q.generation {
            return false;
        }
        let key = (generation, page_idx, dpi);
        if q.in_flight.contains(&key) {
            if priority == RenderPriority::Visible {
                if let Some(pos) = q
                    .low
                    .iter()
                    .position(|j| j.page_idx == page_idx && j.dpi == dpi)
                {
                    if let Some(job) = q.low.remove(pos) {
                        q.high.push_back(job);
                        cvar.notify_one();
                    }
                }
            }
            return false;
        }
        q.in_flight.insert(key);
        let job = RenderJob {
            generation,
            page_idx,
            dpi,
            source,
        };
        match priority {
            RenderPriority::Visible => q.high.push_back(job),
            RenderPriority::Prefetch => {
                while q.low.len() >= MAX_PREFETCH_QUEUE {
                    if let Some(evicted) = q.low.pop_front() {
                        q.in_flight
                            .remove(&(evicted.generation, evicted.page_idx, evicted.dpi));
                    }
                }
                q.low.push_back(job);
            }
        }
        cvar.notify_one();
        true
    }

    pub fn has_pending(&self) -> bool {
        self.shared
            .0
            .lock()
            .map(|q| !q.in_flight.is_empty())
            .unwrap_or(false)
    }

    pub fn try_recv(&self) -> Option<RenderedPage> {
        self.rx.try_recv().ok()
    }
}

impl Drop for PageRenderWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.closed = true;
            q.high.clear();
            q.low.clear();
            cvar.notify_all();
        }
    }
}

#[derive(Debug)]
pub enum BookLoadEvent {
    Opened {
        request_id: u64,
        result: Result<Box<Book>, BookError>,
    },
    ChaptersReady {
        request_id: u64,
        chapters: Vec<Chapter>,
    },
}

struct BookLoadQueue {
    closed: bool,
    pending: Option<(u64, PathBuf)>,
}

/// Dedicated background worker for non-blocking book opening and deferred PDF text extraction.
pub struct BookLoadWorker {
    shared: Arc<(Mutex<BookLoadQueue>, Condvar)>,
    latest_id: Arc<AtomicU64>,
    repaint_ctx: Arc<Mutex<Option<egui::Context>>>,
    rx: Receiver<BookLoadEvent>,
}

impl Default for BookLoadWorker {
    fn default() -> Self {
        Self::new()
    }
}

impl BookLoadWorker {
    pub fn new() -> Self {
        let shared = Arc::new((
            Mutex::new(BookLoadQueue {
                closed: false,
                pending: None,
            }),
            Condvar::new(),
        ));
        let latest_id = Arc::new(AtomicU64::new(0));
        let (tx, rx) = mpsc::channel();
        let worker_shared = Arc::clone(&shared);
        let worker_latest = Arc::clone(&latest_id);
        let repaint_ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let worker_ctx = Arc::clone(&repaint_ctx);

        thread::spawn(move || loop {
            let (request_id, path) = {
                let (lock, cvar) = &*worker_shared;
                let Ok(mut q) = lock.lock() else { break };
                while q.pending.is_none() && !q.closed {
                    let Ok(guard) = cvar.wait(q) else { return };
                    q = guard;
                }
                if q.closed {
                    break;
                }
                let Some(next) = q.pending.take() else {
                    continue;
                };
                next
            };

            if worker_latest.load(Ordering::Acquire) != request_id {
                continue;
            }

            let result = open_book_fast(&path).map(Box::new);
            if worker_latest.load(Ordering::Acquire) != request_id {
                continue;
            }

            let pdf_enrich = result.as_ref().ok().and_then(|book| {
                if book.format == BookFormat::Pdf && book.chapters.is_empty() {
                    Some((book.source_path.clone(), book.display_title().to_owned()))
                } else {
                    None
                }
            });

            if tx
                .send(BookLoadEvent::Opened { request_id, result })
                .is_err()
            {
                break;
            }
            if let Ok(guard) = worker_ctx.lock() {
                if let Some(ctx) = guard.as_ref() {
                    ctx.request_repaint();
                }
            }

            if let Some((pdf_path, title)) = pdf_enrich {
                if worker_latest.load(Ordering::Acquire) != request_id {
                    continue;
                }
                let chapters = extract_pdf_chapters(&pdf_path, &title);
                if worker_latest.load(Ordering::Acquire) == request_id && !chapters.is_empty() {
                    if tx
                        .send(BookLoadEvent::ChaptersReady {
                            request_id,
                            chapters,
                        })
                        .is_err()
                    {
                        break;
                    }
                    if let Ok(guard) = worker_ctx.lock() {
                        if let Some(ctx) = guard.as_ref() {
                            ctx.request_repaint();
                        }
                    }
                }
            }
        });

        Self {
            shared,
            latest_id,
            repaint_ctx,
            rx,
        }
    }

    pub fn attach_repaint_ctx(&self, ctx: egui::Context) {
        if let Ok(mut guard) = self.repaint_ctx.lock() {
            *guard = Some(ctx);
        }
    }

    /// Cancels any previous queued open request and schedules `path` on the background worker.
    pub fn request_open(&self, path: PathBuf) -> u64 {
        let id = self.latest_id.fetch_add(1, Ordering::AcqRel) + 1;
        let (lock, cvar) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.pending = Some((id, path));
            cvar.notify_one();
        }
        id
    }

    pub fn try_recv(&self) -> Option<BookLoadEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for BookLoadWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut q) = lock.lock() {
            q.closed = true;
            q.pending = None;
            cvar.notify_all();
        }
    }
}
