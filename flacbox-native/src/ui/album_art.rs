use std::{
    collections::{HashMap, HashSet, VecDeque},
    f32::consts::FRAC_PI_2,
    path::PathBuf,
    sync::mpsc,
    thread,
};

use egui::{
    epaint::{Mesh, Vertex},
    Color32, ColorImage, Pos2, Rect, TextureHandle, TextureId, TextureOptions,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArtVariant {
    Sunset,
    Blonde,
    Currents,
    AfterHours,
    Orange,
    Spaces,
    Violet,
    Gold,
    Mint,
    Ember,
    Ocean,
}

impl ArtVariant {
    pub const ALL: [ArtVariant; 11] = [
        ArtVariant::Sunset,
        ArtVariant::Blonde,
        ArtVariant::Currents,
        ArtVariant::AfterHours,
        ArtVariant::Orange,
        ArtVariant::Spaces,
        ArtVariant::Violet,
        ArtVariant::Gold,
        ArtVariant::Mint,
        ArtVariant::Ember,
        ArtVariant::Ocean,
    ];

    pub fn from_str(s: &str) -> Self {
        match s {
            "sunset" => Self::Sunset,
            "blonde" => Self::Blonde,
            "currents" => Self::Currents,
            "after-hours" => Self::AfterHours,
            "orange" => Self::Orange,
            "spaces" => Self::Spaces,
            "violet" => Self::Violet,
            "gold" => Self::Gold,
            "mint" => Self::Mint,
            "ember" => Self::Ember,
            "ocean" => Self::Ocean,
            _ => Self::Sunset,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverSize {
    Grid280,
    Full720,
}

impl CoverSize {
    pub fn max_dim(self) -> u32 {
        match self {
            Self::Grid280 => 280,
            Self::Full720 => 720,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CacheKey {
    path: String,
    size: CoverSize,
}

struct DecodeJob {
    key: CacheKey,
    ctx: egui::Context,
}

struct DecodedImage {
    key: CacheKey,
    image: Option<ColorImage>,
}

pub struct CoverTextureCache {
    max_entries: usize,
    textures: HashMap<CacheKey, TextureHandle>,
    lru: VecDeque<CacheKey>,
    in_flight: HashSet<CacheKey>,
    failed: HashSet<CacheKey>,
    job_tx: mpsc::Sender<DecodeJob>,
    result_rx: mpsc::Receiver<DecodedImage>,
}

impl CoverTextureCache {
    pub fn new(max_entries: usize) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<DecodeJob>();
        let (result_tx, result_rx) = mpsc::channel::<DecodedImage>();

        thread::Builder::new()
            .name("flacbox-cover-decode".to_string())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let image = decode_cover_file(&job.key.path, job.key.size);
                    let ctx = job.ctx.clone();
                    let _ = result_tx.send(DecodedImage {
                        key: job.key,
                        image,
                    });
                    ctx.request_repaint();
                }
            })
            .expect("failed to spawn cover decoder thread");

        Self {
            max_entries: max_entries.max(32),
            textures: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            job_tx,
            result_rx,
        }
    }

    /// Drain newly decoded images from the worker thread and upload them to the GPU.
    pub fn poll_uploads(&mut self, ctx: &egui::Context) {
        while let Ok(done) = self.result_rx.try_recv() {
            self.in_flight.remove(&done.key);
            if let Some(color_image) = done.image {
                let name = format!("cover:{}:{:?}", done.key.path, done.key.size);
                let handle = ctx.load_texture(name, color_image, TextureOptions::LINEAR);
                self.insert_lru(done.key, handle);
            } else {
                self.failed.insert(done.key);
            }
        }
    }

    pub fn get_or_request(
        &mut self,
        ctx: &egui::Context,
        path: &str,
        size: CoverSize,
    ) -> Option<TextureId> {
        let key = CacheKey {
            path: path.to_string(),
            size,
        };
        if let Some(handle) = self.textures.get(&key) {
            let id = handle.id();
            self.touch_lru(&key);
            return Some(id);
        }
        if !self.failed.contains(&key) && !self.in_flight.contains(&key) {
            self.in_flight.insert(key.clone());
            let _ = self.job_tx.send(DecodeJob {
                key,
                ctx: ctx.clone(),
            });
        }
        None
    }

    fn touch_lru(&mut self, key: &CacheKey) {
        if let Some(pos) = self.lru.iter().position(|k| k == key) {
            self.lru.remove(pos);
        }
        self.lru.push_back(key.clone());
    }

    fn insert_lru(&mut self, key: CacheKey, handle: TextureHandle) {
        if self.textures.contains_key(&key) {
            self.textures.insert(key.clone(), handle);
            self.touch_lru(&key);
            return;
        }
        while self.textures.len() >= self.max_entries {
            if let Some(oldest) = self.lru.pop_front() {
                self.textures.remove(&oldest);
            } else {
                break;
            }
        }
        self.lru.push_back(key.clone());
        self.textures.insert(key, handle);
    }
}

fn decode_cover_file(path: &str, size: CoverSize) -> Option<ColorImage> {
    let p = PathBuf::from(path);
    let img = image::open(&p).ok()?;
    let max_dim = size.max_dim();
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.thumbnail(max_dim, max_dim)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        rgba.as_raw(),
    ))
}

/// Paint a GPU texture clipped to crisp anti-aliased rounded corners via UV-mapped mesh vertices.
pub fn paint_rounded_image(
    painter: &egui::Painter,
    rect: Rect,
    texture_id: TextureId,
    rounding: f32,
    tint: Color32,
) {
    let r = rounding.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
    if r <= 0.5 {
        let mut mesh = Mesh::with_texture(texture_id);
        mesh.add_rect_with_uv(rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), tint);
        painter.add(mesh);
        return;
    }

    let mut mesh = Mesh::with_texture(texture_id);
    let center = rect.center();
    let w = rect.width().max(1.0);
    let h = rect.height().max(1.0);

    let uv_for = |p: Pos2| Pos2::new((p.x - rect.min.x) / w, (p.y - rect.min.y) / h);

    let center_idx = mesh.vertices.len() as u32;
    mesh.vertices.push(Vertex {
        pos: center,
        uv: uv_for(center),
        color: tint,
    });

    const SEGMENTS: usize = 8;
    let corners = [
        (Pos2::new(rect.max.x - r, rect.min.y + r), -FRAC_PI_2, 0.0), // Top-right
        (Pos2::new(rect.max.x - r, rect.max.y - r), 0.0, FRAC_PI_2),  // Bottom-right
        (Pos2::new(rect.min.x + r, rect.max.y - r), FRAC_PI_2, std::f32::consts::PI), // Bottom-left
        (Pos2::new(rect.min.x + r, rect.min.y + r), std::f32::consts::PI, 3.0 * FRAC_PI_2), // Top-left
    ];

    let first_ring_idx = mesh.vertices.len() as u32;
    for (c, start_a, end_a) in corners {
        for s in 0..=SEGMENTS {
            let t = s as f32 / SEGMENTS as f32;
            let a = start_a + (end_a - start_a) * t;
            let pos = Pos2::new(c.x + r * a.cos(), c.y + r * a.sin());
            mesh.vertices.push(Vertex {
                pos,
                uv: uv_for(pos),
                color: tint,
            });
        }
    }

    let ring_count = (mesh.vertices.len() as u32) - first_ring_idx;
    for i in 0..ring_count {
        let a = first_ring_idx + i;
        let b = first_ring_idx + ((i + 1) % ring_count);
        mesh.indices.extend_from_slice(&[center_idx, a, b]);
    }

    painter.add(mesh);
}

/// Draw vector/gradient fallback artwork for all 11 ArtVariant styles.
pub fn paint_art_variant(painter: &egui::Painter, rect: Rect, variant: ArtVariant, rounding: f32) {
    let w = rect.width();
    let h = rect.height();
    let p = |x: f32, y: f32| Pos2::new(rect.min.x + w * x, rect.min.y + h * y);

    match variant {
        ArtVariant::Sunset => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x0E, 0x13, 0x24));
            painter.circle_filled(p(0.48, 0.43), w * 0.31, Color32::from_rgb(0xFF, 0x2D, 0x55));
            painter.circle_filled(p(0.48, 0.41), w * 0.17, Color32::from_rgb(0x2A, 0x0B, 0x18));
        }
        ArtVariant::Blonde => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0xF5, 0xF5, 0xF5));
            let inner = rect.shrink(w * 0.19);
            painter.rect_filled(inner, rounding * 0.7, Color32::from_rgb(0x16, 0x3D, 0x34));
            painter.circle_filled(p(0.50, 0.50), w * 0.19, Color32::from_rgb(0x34, 0xD3, 0x99));
        }
        ArtVariant::Currents => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x25, 0x19, 0x3E));
            painter.circle_filled(p(0.58, 0.60), w * 0.30, Color32::from_rgb(0x5E, 0x5C, 0xE6));
            painter.circle_filled(p(0.60, 0.62), w * 0.20, Color32::from_rgb(0xBF, 0x5A, 0xF2));
            painter.circle_filled(p(0.27, 0.30), w * 0.12, Color32::from_rgb(0xFF, 0x37, 0x5F));
        }
        ArtVariant::AfterHours => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x0B, 0x0B, 0x0C));
            painter.circle_filled(p(0.50, 0.50), w * 0.32, Color32::from_rgb(0xFA, 0x24, 0x3C));
            painter.circle_filled(p(0.50, 0.50), w * 0.18, Color32::from_rgb(0x0B, 0x0B, 0x0C));
            painter.circle_filled(p(0.50, 0.50), w * 0.08, Color32::from_rgb(0xFB, 0xBF, 0x24));
        }
        ArtVariant::Orange => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0xF9, 0x73, 0x16));
            let pill = Rect::from_center_size(p(0.50, 0.50), egui::vec2(w * 0.44, h * 0.18));
            painter.rect_filled(pill, h * 0.09, Color32::WHITE);
        }
        ArtVariant::Spaces => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x0F, 0x17, 0x2A));
            painter.circle_filled(p(0.45, 0.48), w * 0.32, Color32::from_rgb(0x1D, 0x4E, 0xD8));
            painter.circle_filled(p(0.66, 0.66), w * 0.16, Color32::from_rgb(0x2D, 0xD4, 0xBF));
        }
        ArtVariant::Violet => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x3B, 0x07, 0x64));
            painter.circle_filled(p(0.50, 0.50), w * 0.24, Color32::from_rgb(0xA8, 0x55, 0xF7));
        }
        ArtVariant::Gold => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x45, 0x1A, 0x03));
            painter.circle_filled(p(0.50, 0.50), w * 0.26, Color32::from_rgb(0xF5, 0x9E, 0x0B));
        }
        ArtVariant::Mint => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x06, 0x4E, 0x3B));
            painter.circle_filled(p(0.50, 0.50), w * 0.24, Color32::from_rgb(0x6E, 0xE7, 0xB7));
        }
        ArtVariant::Ember => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x45, 0x0A, 0x0A));
            painter.circle_filled(p(0.50, 0.50), w * 0.26, Color32::from_rgb(0xEF, 0x44, 0x44));
        }
        ArtVariant::Ocean => {
            painter.rect_filled(rect, rounding, Color32::from_rgb(0x0C, 0x4A, 0x6E));
            painter.circle_filled(p(0.50, 0.50), w * 0.26, Color32::from_rgb(0x38, 0xBD, 0xF8));
        }
    }
}

