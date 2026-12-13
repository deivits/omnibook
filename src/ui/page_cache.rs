use std::collections::{HashMap, VecDeque};

use crate::formats::render_visual_page;
use crate::model::{PageImage, VisualPageSource};

pub const MAX_CACHED_PAGES: usize = 3;
pub const MAX_CACHED_SPREAD_PAGES: usize = 6;
pub const MAX_CACHED_INLINE_IMAGES: usize = 8;
pub const MAX_CACHED_COVERS: usize = 24;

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

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

pub struct CachedTexture {
    pub texture: egui::TextureHandle,
    pub size: [u32; 2],
}

pub struct PageTextureCache {
    pages: BoundedCache<usize, CachedTexture>,
    spread_pages: BoundedCache<usize, CachedTexture>,
    inline_images: BoundedCache<(usize, usize), CachedTexture>,
    covers: BoundedCache<String, CachedTexture>,
    failed_pages: HashMap<usize, String>,
    failed_spread_pages: HashMap<usize, String>,
}

impl Default for PageTextureCache {
    fn default() -> Self {
        Self::new()
    }
}

impl PageTextureCache {
    pub fn new() -> Self {
        Self {
            pages: BoundedCache::new(MAX_CACHED_PAGES),
            spread_pages: BoundedCache::new(MAX_CACHED_SPREAD_PAGES),
            inline_images: BoundedCache::new(MAX_CACHED_INLINE_IMAGES),
            covers: BoundedCache::new(MAX_CACHED_COVERS),
            failed_pages: HashMap::new(),
            failed_spread_pages: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.clear_book_textures();
        self.covers.clear();
    }

    /// Clears all textures for the currently open book while keeping shelf covers cached.
    pub fn clear_book_textures(&mut self) {
        self.pages.clear();
        self.spread_pages.clear();
        self.inline_images.clear();
        self.failed_pages.clear();
        self.failed_spread_pages.clear();
    }

    pub fn clear_pages(&mut self) {
        self.pages.clear();
        self.spread_pages.clear();
        self.failed_pages.clear();
        self.failed_spread_pages.clear();
    }

    pub fn get_or_load_page(
        &mut self,
        ctx: &egui::Context,
        page_idx: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> Result<(&egui::TextureHandle, [u32; 2]), String> {
        ensure_cached_visual_page(
            ctx,
            &mut self.pages,
            &mut self.failed_pages,
            page_idx,
            source,
            dpi,
            "page",
        )?;
        let cached = self
            .pages
            .get(&page_idx)
            .ok_or_else(|| "error interno en caché de páginas".to_owned())?;
        Ok((&cached.texture, cached.size))
    }

    /// Loads or retrieves a spread page texture as a `Copy` `TextureId` for multi-page rendering.
    pub fn get_or_load_spread_page(
        &mut self,
        ctx: &egui::Context,
        page_idx: usize,
        source: &VisualPageSource,
        dpi: u16,
    ) -> Result<(egui::TextureId, [u32; 2]), String> {
        ensure_cached_visual_page(
            ctx,
            &mut self.spread_pages,
            &mut self.failed_spread_pages,
            page_idx,
            source,
            dpi,
            "spread",
        )?;
        let cached = self
            .spread_pages
            .get(&page_idx)
            .ok_or_else(|| "error interno en caché de páginas".to_owned())?;
        Ok((cached.texture.id(), cached.size))
    }

    pub fn insert_cover(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        img: &PageImage,
    ) -> Option<egui::TextureId> {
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

fn ensure_cached_visual_page(
    ctx: &egui::Context,
    cache: &mut BoundedCache<usize, CachedTexture>,
    failed: &mut HashMap<usize, String>,
    page_idx: usize,
    source: &VisualPageSource,
    dpi: u16,
    prefix: &str,
) -> Result<(), String> {
    if let Some(err) = failed.get(&page_idx) {
        return Err(err.clone());
    }
    if !cache.contains(&page_idx) {
        match render_visual_page(source, dpi) {
            Ok(img) => match upload_page_image(ctx, &format!("{prefix}_{page_idx}_{dpi}"), &img) {
                Some(tex) => cache.insert(page_idx, tex),
                None => {
                    let msg = "dimensiones de imagen inválidas al renderizar página".to_owned();
                    failed.insert(page_idx, msg.clone());
                    return Err(msg);
                }
            },
            Err(err) => {
                let msg = err.to_string();
                failed.insert(page_idx, msg.clone());
                return Err(msg);
            }
        }
    }
    Ok(())
}

fn upload_page_image(ctx: &egui::Context, name: &str, img: &PageImage) -> Option<CachedTexture> {
    if img.width == 0 || img.height == 0 {
        return None;
    }
    let expected = (img.width as usize)
        .checked_mul(img.height as usize)?
        .checked_mul(4)?;
    if img.rgba.len() != expected {
        return None;
    }
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, img.height as usize],
        &img.rgba,
    );
    let texture = ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR);
    Some(CachedTexture {
        texture,
        size: [img.width, img.height],
    })
}
