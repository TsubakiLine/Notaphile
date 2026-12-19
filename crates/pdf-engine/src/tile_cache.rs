use std::collections::{HashMap, VecDeque};

/// Quantized zoom buckets (in percent) to prevent redundant PDF re-renders during smooth pinching.
pub const ZOOM_BUCKETS_PERCENT: [u16; 5] = [100, 150, 200, 300, 400];

/// Longest pixel edge allowed for a rendered PDF tile so tablet RAM stays bounded.
pub const MAX_TILE_EDGE_PX: u32 = 2400;

/// Cache key identifying a rendered PDF page at a specific zoom bucket.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PdfTileKey {
    pub pdf_id: String,
    pub page_index: u32,
    pub scale_bucket: u16,
}

impl PdfTileKey {
    pub fn new(pdf_id: impl Into<String>, page_index: u32, zoom: f32) -> Self {
        Self {
            pdf_id: pdf_id.into(),
            page_index,
            scale_bucket: quantize_zoom_bucket(zoom),
        }
    }
}

/// CPU RGBA8 bitmap returned by native `PdfRenderer` or host test fixtures.
#[derive(Clone, Debug)]
pub struct PdfRenderedTile {
    pub width_px: u32,
    pub height_px: u32,
    pub rgba: Vec<u8>,
}

impl PdfRenderedTile {
    pub fn byte_len(&self) -> usize {
        self.rgba.len()
    }
}

/// Maps continuous canvas zoom (`0.25..=5.0`) into discrete scale buckets (`100..=400`).
pub fn quantize_zoom_bucket(zoom: f32) -> u16 {
    let pct = (zoom.clamp(0.25, 5.0) * 100.0).round() as u16;
    for &b in &ZOOM_BUCKETS_PERCENT {
        if pct <= b {
            return b;
        }
    }
    *ZOOM_BUCKETS_PERCENT.last().unwrap_or(&400)
}

/// Computes crisp target pixel dimensions for rendering `(width_pt, height_pt)` at `scale_bucket`.
pub fn target_tile_pixels(width_pt: f32, height_pt: f32, scale_bucket: u16) -> (u32, u32) {
    let base_scale = (scale_bucket as f32 / 100.0) * 1.5;
    let raw_w = (width_pt.max(1.0) * base_scale).round();
    let raw_h = (height_pt.max(1.0) * base_scale).round();
    let max_edge = raw_w.max(raw_h);
    let clamp_ratio = if max_edge > MAX_TILE_EDGE_PX as f32 {
        MAX_TILE_EDGE_PX as f32 / max_edge
    } else {
        1.0
    };
    let w = (raw_w * clamp_ratio).round().max(1.0) as u32;
    let h = (raw_h * clamp_ratio).round().max(1.0) as u32;
    (w, h)
}

/// Bounded-memory LRU cache of rasterized PDF page tiles.
pub struct PdfTileCache {
    max_bytes: usize,
    total_bytes: usize,
    entries: HashMap<PdfTileKey, PdfRenderedTile>,
    lru: VecDeque<PdfTileKey>,
}

impl Default for PdfTileCache {
    fn default() -> Self {
        Self::new(64 * 1024 * 1024)
    }
}

impl PdfTileCache {
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: max_bytes.max(1),
            total_bytes: 0,
            entries: HashMap::new(),
            lru: VecDeque::new(),
        }
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, key: &PdfTileKey) -> bool {
        self.entries.contains_key(key)
    }

    pub fn get(&mut self, key: &PdfTileKey) -> Option<&PdfRenderedTile> {
        if self.entries.contains_key(key) {
            self.touch_lru(key);
            return self.entries.get(key);
        }
        None
    }

    /// Returns an exact bucket match if present, or the closest already-cached bucket for that page.
    pub fn get_best_match(
        &mut self,
        pdf_id: &str,
        page_index: u32,
        desired_bucket: u16,
    ) -> Option<(PdfTileKey, &PdfRenderedTile)> {
        let exact = PdfTileKey {
            pdf_id: pdf_id.to_string(),
            page_index,
            scale_bucket: desired_bucket,
        };
        if self.entries.contains_key(&exact) {
            self.touch_lru(&exact);
            return self.entries.get(&exact).map(|tile| (exact, tile));
        }

        let mut best_key: Option<PdfTileKey> = None;
        let mut best_diff = u16::MAX;
        for k in self.entries.keys() {
            if k.pdf_id == pdf_id && k.page_index == page_index {
                let diff = k.scale_bucket.abs_diff(desired_bucket);
                if diff < best_diff {
                    best_diff = diff;
                    best_key = Some(k.clone());
                }
            }
        }
        if let Some(k) = best_key {
            self.touch_lru(&k);
            return self.entries.get(&k).map(|tile| (k, tile));
        }
        None
    }

    /// Inserts a rendered tile and returns any LRU-evicted keys (useful for pruning GPU textures).
    pub fn insert(&mut self, key: PdfTileKey, tile: PdfRenderedTile) -> Vec<PdfTileKey> {
        let mut evicted = Vec::new();
        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.byte_len());
            self.lru.retain(|k| k != &key);
        }

        let new_bytes = tile.byte_len();
        self.total_bytes += new_bytes;
        self.entries.insert(key.clone(), tile);
        self.lru.push_back(key.clone());

        while self.total_bytes > self.max_bytes && self.entries.len() > 1 {
            if let Some(oldest) = self.lru.pop_front() {
                if oldest == key {
                    self.lru.push_back(oldest);
                    continue;
                }
                if let Some(removed) = self.entries.remove(&oldest) {
                    self.total_bytes = self.total_bytes.saturating_sub(removed.byte_len());
                    evicted.push(oldest);
                }
            } else {
                break;
            }
        }

        evicted
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.lru.clear();
        self.total_bytes = 0;
    }

    fn touch_lru(&mut self, key: &PdfTileKey) {
        self.lru.retain(|k| k != key);
        self.lru.push_back(key.clone());
    }
}
