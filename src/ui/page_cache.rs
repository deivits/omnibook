use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use crate::covers::load_cached_cover_png;
use crate::formats::render_visual_page;
use crate::model::{PageImage, VisualPageSource};
use crate::workers::{PageRenderWorker, RenderPriority};

pub const MAX_CACHED_PAGES: usize = 3;
pub const MAX_CACHED_SPREAD_PAGES: usize = 6;
pub const MAX_CACHED_INLINE_IMAGES: usize = 8;
pub const MAX_CACHED_COVERS: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageLoadStatus {
    Ready(egui::TextureId, [u32; 2]),
    Loading,
    Error(String),
}

#[derive(Debug)]
pub struct BoundedCache<K, V> {
    capacity: usize,
    entries: VecDeque<(K, V)>,
}

impl<K: Eq, V> BoundedCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: VecDeque::with_capacity(capacity.max(1)),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, key: &K) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        if let Some(entry) = self.entries.remove(pos) {
            self.entries.push_back(entry);
        }
        self.entries.back().map(|(_, v)| v)
    }

    pub fn insert(&mut self, key: K, value: V) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &key) {
            self.entries.remove(pos);
        } else if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back((key, value));
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        self.entries.remove(pos).map(|(_, v)| v)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn find_by(&self, predicate: impl Fn(&K) -> bool) -> Option<&V> {
        self.entries
            .iter()
            .rev()
            .find(|(k, _)| predicate(k))
            .map(|(_, v)| v)
    }
}

pub struct CachedTexture {
    pub texture: egui::TextureHandle,
    pub size: [u32; 2],
}

struct VisualPageBank {
    prefix: &'static str,
    textures: BoundedCache<(usize, u16), CachedTexture>,
    failed: HashMap<(usize, u16), String>,
    pending: HashSet<(usize, u16)>,
}

impl VisualPageBank {
    fn new(prefix: &'static str, capacity: usize) -> Self {
        Self {
            prefix,
            textures: BoundedCache::new(capacity),
            failed: HashMap::new(),
            pending: HashSet::new(),
        }
    }

    fn clear(&mut self) {
        self.textures.clear();
        self.failed.clear();
        self.pending.clear();
    }

    fn request(
        &mut self,
        worker: &PageRenderWorker,
        generation: u64,
        key: (usize, u16),
        source: &VisualPageSource,
    ) -> PageLoadStatus {
        if let Some(cached) = self.textures.get(&key) {
            return PageLoadStatus::Ready(cached.texture.id(), cached.size);
        }
        if let Some(err) = self.failed.get(&key) {
            return PageLoadStatus::Error(err.clone());
        }
        if worker.request(
            generation,
            key.0,
            key.1,
            source.clone(),
            RenderPriority::Visible,
        ) {
            self.pending.insert(key);
        }
        PageLoadStatus::Loading
    }

    fn prefetch(
        &mut self,
        worker: &PageRenderWorker,
        generation: u64,
        key: (usize, u16),
        source: &VisualPageSource,
    ) {
        if self.textures.contains(&key)
            || self.failed.contains_key(&key)
            || self.pending.contains(&key)
        {
            return;
        }
        if worker.request(
            generation,
            key.0,
            key.1,
            source.clone(),
            RenderPriority::Prefetch,
        ) {
            self.pending.insert(key);
        }
    }

    fn apply_rendered(
        &mut self,
        ctx: &egui::Context,
        key: (usize, u16),
        result: &Result<PageImage, String>,
    ) {
        match result {
            Ok(img) => {
                let name = format!("{}_{}_{}", self.prefix, key.0, key.1);
                match upload_page_image(ctx, &name, img) {
                    Some(tex) => self.textures.insert(key, tex),
                    None => {
                        self.failed.insert(
                            key,
                            "dimensiones de imagen inválidas al renderizar página".to_owned(),
                        );
                    }
                }
            }
            Err(msg) => {
                self.failed.insert(key, msg.clone());
            }
        }
    }

    fn get_or_load_sync(
        &mut self,
        ctx: &egui::Context,
        key: (usize, u16),
        source: &VisualPageSource,
    ) -> Result<&CachedTexture, String> {
        if let Some(err) = self.failed.get(&key) {
            return Err(err.clone());
        }
        if !self.textures.contains(&key) {
            let outcome = render_visual_page(source, key.1).map_err(|e| e.to_string());
            self.apply_rendered(ctx, key, &outcome);
            if let Some(err) = self.failed.get(&key) {
                return Err(err.clone());
            }
        }
        self.textures
            .get(&key)
            .ok_or_else(|| "error interno en caché de páginas".to_owned())
    }
}

pub struct PageTextureCache {
    pages: VisualPageBank,
    spread_pages: VisualPageBank,
    inline_images: BoundedCache<(usize, usize), CachedTexture>,
    covers: BoundedCache<String, CachedTexture>,
    missing_disk_covers: HashSet<String>,
    render_worker: PageRenderWorker,
    render_generation: u64,
}

impl Default for PageTextureCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PageTextureCache {
    pub fn new() -> Self {
        let render_worker = PageRenderWorker::new();
        let render_generation = render_worker.generation();
        Self {
            pages: VisualPageBank::new("page", MAX_CACHED_PAGES),
            spread_pages: VisualPageBank::new("spread", MAX_CACHED_SPREAD_PAGES),
            inline_images: BoundedCache::new(MAX_CACHED_INLINE_IMAGES),
            covers: BoundedCache::new(MAX_CACHED_COVERS),
            missing_disk_covers: HashSet::new(),
            render_worker,
            render_generation,
        }
    }

    pub fn attach_repaint_ctx(&self, ctx: egui::Context) {
        self.render_worker.attach_repaint_ctx(ctx);
    }

    pub fn clear(&mut self) {
        self.clear_book_textures();
        self.covers.clear();
        self.missing_disk_covers.clear();
    }

    pub fn request_page_smooth(
        &mut self,
        page_index: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> PageLoadStatus {
        match self.request_page(page_index, source, dpi) {
            PageLoadStatus::Loading => self
                .pages
                .textures
                .find_by(|(p, _)| *p == page_index)
                .map_or(PageLoadStatus::Loading, |c| {
                    PageLoadStatus::Ready(c.texture.id(), c.size)
                }),
            other => other,
        }
    }

    /// Clears all textures and cancels in-flight renders for the currently open book.
    pub fn clear_book_textures(&mut self) {
        self.clear_pages();
        self.inline_images.clear();
    }

    pub fn clear_pages(&mut self) {
        self.pages.clear();
        self.spread_pages.clear();
        self.render_generation = self.render_worker.invalidate();
    }

    /// Non-blocking request for a single visual page at `dpi` (queues background render on miss).
    pub fn request_page(
        &mut self,
        page_idx: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> PageLoadStatus {
        self.pages.request(
            &self.render_worker,
            self.render_generation,
            (page_idx, dpi),
            source,
        )
    }

    /// Schedules a low-priority prefetch for a single visual page if not already cached.
    pub fn prefetch_page(&mut self, page_idx: usize, source: &VisualPageSource, dpi: u16) {
        self.pages.prefetch(
            &self.render_worker,
            self.render_generation,
            (page_idx, dpi),
            source,
        );
    }

    /// Non-blocking request for a virtual-book spread page at `dpi`.
    pub fn request_spread_page(
        &mut self,
        page_idx: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> PageLoadStatus {
        self.spread_pages.request(
            &self.render_worker,
            self.render_generation,
            (page_idx, dpi),
            source,
        )
    }

    /// Schedules a low-priority prefetch for a virtual-book spread page if not cached.
    pub fn prefetch_spread_page(&mut self, page_idx: usize, source: &VisualPageSource, dpi: u16) {
        self.spread_pages.prefetch(
            &self.render_worker,
            self.render_generation,
            (page_idx, dpi),
            source,
        );
    }

    /// Drains finished background page renders and uploads textures to GPU.
    pub fn poll_rendered(&mut self, ctx: &egui::Context) -> bool {
        let mut updated = false;
        while let Some(rendered) = self.render_worker.try_recv() {
            if rendered.generation != self.render_generation {
                continue;
            }
            let key = (rendered.page_idx, rendered.dpi);
            let want_single = self.pages.pending.remove(&key);
            let want_spread = self.spread_pages.pending.remove(&key);
            if !want_single && !want_spread {
                continue;
            }
            if want_single {
                self.pages.apply_rendered(ctx, key, &rendered.result);
            }
            if want_spread {
                self.spread_pages.apply_rendered(ctx, key, &rendered.result);
            }
            updated = true;
        }
        updated
    }

    pub fn has_pending_renders(&self) -> bool {
        !self.pages.pending.is_empty()
            || !self.spread_pages.pending.is_empty()
            || self.render_worker.has_pending()
    }

    pub fn get_or_load_page(
        &mut self,
        ctx: &egui::Context,
        page_idx: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> Result<(&egui::TextureHandle, [u32; 2]), String> {
        let cached = self.pages.get_or_load_sync(ctx, (page_idx, dpi), source)?;
        Ok((&cached.texture, cached.size))
    }

    /// Loads or retrieves a spread page texture synchronously (used by tests and fallback paths).
    pub fn get_or_load_spread_page(
        &mut self,
        ctx: &egui::Context,
        page_idx: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> Result<(egui::TextureId, [u32; 2]), String> {
        let cached = self
            .spread_pages
            .get_or_load_sync(ctx, (page_idx, dpi), source)?;
        Ok((cached.texture.id(), cached.size))
    }

    pub fn insert_cover(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        img: &PageImage,
    ) -> Option<egui::TextureId> {
        self.missing_disk_covers.remove(key);
        let tex = upload_page_image(ctx, &format!("cover_{key}"), img)?;
        let id = tex.texture.id();
        self.covers.insert(key.to_owned(), tex);
        Some(id)
    }

    pub fn get_cover(&mut self, key: &str) -> Option<(egui::TextureId, [u32; 2])> {
        self.covers
            .get(&key.to_owned())
            .map(|cached| (cached.texture.id(), cached.size))
    }

    /// Lazily reloads a disk-cached cover thumbnail for a visible shelf card without per-frame I/O.
    pub fn get_or_reload_cover(
        &mut self,
        ctx: &egui::Context,
        cache_dir: &Path,
        key: &str,
    ) -> Option<(egui::TextureId, [u32; 2])> {
        if let Some(hit) = self.get_cover(key) {
            return Some(hit);
        }
        if self.missing_disk_covers.contains(key) {
            return None;
        }
        if let Some(img) = load_cached_cover_png(cache_dir, Path::new(key)) {
            let size = [img.width, img.height];
            let id = self.insert_cover(ctx, key, &img)?;
            Some((id, size))
        } else {
            self.missing_disk_covers.insert(key.to_owned());
            None
        }
    }

    pub fn remove_cover(&mut self, key: &str) {
        self.covers.remove(&key.to_owned());
        self.missing_disk_covers.remove(key);
    }

    pub fn get_or_load_inline(
        &mut self,
        ctx: &egui::Context,
        key: (usize, usize),
        img: &PageImage,
    ) -> Option<(&egui::TextureHandle, [u32; 2])> {
        if !self.inline_images.contains(&key) {
            let name = format!("inline_{}_{}", key.0, key.1);
            let tex = upload_page_image(ctx, &name, img)?;
            self.inline_images.insert(key, tex);
        }
        self.inline_images
            .get(&key)
            .map(|cached| (&cached.texture, cached.size))
    }
}

fn upload_page_image(ctx: &egui::Context, name: &str, img: &PageImage) -> Option<CachedTexture> {
    let (texture, size) = crate::ui::mobile_layout::upload_rgba_texture(ctx, name, img)?;
    Some(CachedTexture { texture, size })
}
