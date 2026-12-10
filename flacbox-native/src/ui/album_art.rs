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

use crate::library_store::{ensure_cover_cached_for_track, extract_original_cover_bytes};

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
            Self::Grid280 => 320,
            Self::Full720 => 720,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct CacheKey {
    epoch: u64,
    path: String,
    size: CoverSize,
}

struct DecodeJob {
    key: CacheKey,
    fallback: Option<(String, String, String)>,
    ctx: egui::Context,
}

struct DecodedImage {
    key: CacheKey,
    image: Option<ColorImage>,
}

pub struct CoverTextureCache {
    epoch: u64,
    max_entries: usize,
    textures: HashMap<CacheKey, TextureHandle>,
    palettes: HashMap<String, (Color32, Color32)>,
    lru: VecDeque<CacheKey>,
    full_lru: VecDeque<CacheKey>,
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
                    let mut image = if !job.key.path.starts_with("track:")
                        && PathBuf::from(&job.key.path).is_file()
                    {
                        decode_cover_file(&job.key.path, job.key.size)
                    } else {
                        None
                    };
                    if image.is_none() {
                        if let Some((track_path, album, artist)) = job.fallback.as_ref() {
                            if let Some(cached) =
                                ensure_cover_cached_for_track(track_path, album, artist)
                            {
                                image = decode_cover_file(&cached, job.key.size);
                            }
                            if image.is_none() {
                                image = decode_original_cover_resized(track_path, job.key.size);
                            }
                        }
                    }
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
            epoch: 0,
            max_entries: max_entries.clamp(32, 120),
            textures: HashMap::new(),
            palettes: HashMap::new(),
            lru: VecDeque::new(),
            full_lru: VecDeque::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            job_tx,
            result_rx,
        }
    }

    pub fn invalidate(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.textures.clear();
        self.palettes.clear();
        self.lru.clear();
        self.full_lru.clear();
        self.in_flight.clear();
        self.failed.clear();
    }

    /// Drain newly decoded images from the worker thread and upload them to the GPU.
    pub fn poll_uploads(&mut self, ctx: &egui::Context, allow_negative_cache: bool) {
        for i in 0..8 {
            let Ok(done) = self.result_rx.try_recv() else {
                break;
            };
            if done.key.epoch != self.epoch {
                continue;
            }
            self.in_flight.remove(&done.key);
            if let Some(color_image) = done.image {
                self.palettes
                    .entry(done.key.path.clone())
                    .or_insert_with(|| extract_dominant_palette(&color_image));
                let name = format!("cover:{}:{}:{:?}", self.epoch, done.key.path, done.key.size);
                let handle = ctx.load_texture(name, color_image, TextureOptions::LINEAR);
                self.insert_lru(done.key, handle);
            } else if allow_negative_cache {
                self.failed.insert(done.key);
            }
            if i == 7 {
                ctx.request_repaint();
            }
        }
    }

    pub fn palette_for(&self, path: &str) -> Option<(Color32, Color32)> {
        self.palettes.get(path).copied()
    }

    pub fn album_palette(
        &self,
        cover_file: Option<&str>,
        first_track_path: &str,
    ) -> Option<(Color32, Color32)> {
        if let Some(cf) = cover_file.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(p) = self.palettes.get(cf) {
                return Some(*p);
            }
        }
        let track_key = format!("track:{first_track_path}");
        self.palettes.get(&track_key).copied()
    }

    pub fn get_or_request(
        &mut self,
        ctx: &egui::Context,
        path: &str,
        size: CoverSize,
    ) -> Option<TextureId> {
        self.get_or_request_with_fallback(ctx, Some(path), None, "", "", size)
    }

    pub fn get_or_request_album(
        &mut self,
        ctx: &egui::Context,
        cover_file: Option<&str>,
        first_track_path: &str,
        album_title: &str,
        album_artist: &str,
        size: CoverSize,
    ) -> Option<TextureId> {
        self.get_or_request_with_fallback(
            ctx,
            cover_file,
            Some(first_track_path),
            album_title,
            album_artist,
            size,
        )
    }

    fn get_or_request_with_fallback(
        &mut self,
        ctx: &egui::Context,
        cover_file: Option<&str>,
        fallback_track: Option<&str>,
        album_title: &str,
        album_artist: &str,
        size: CoverSize,
    ) -> Option<TextureId> {
        let key_path = match cover_file.map(str::trim).filter(|s| !s.is_empty()) {
            Some(cf) => cf.to_string(),
            None => match fallback_track {
                Some(tp) => format!("track:{tp}"),
                None => return None,
            },
        };
        let key = CacheKey {
            epoch: self.epoch,
            path: key_path,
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
                fallback: fallback_track.map(|tp| {
                    (
                        tp.to_string(),
                        album_title.to_string(),
                        album_artist.to_string(),
                    )
                }),
                ctx: ctx.clone(),
            });
        }
        None
    }

    fn touch_lru(&mut self, key: &CacheKey) {
        let queue = if key.size == CoverSize::Full720 {
            &mut self.full_lru
        } else {
            &mut self.lru
        };
        if let Some(pos) = queue.iter().position(|k| k == key) {
            queue.remove(pos);
        }
        queue.push_back(key.clone());
    }

    fn insert_lru(&mut self, key: CacheKey, handle: TextureHandle) {
        if self.textures.contains_key(&key) {
            self.textures.insert(key.clone(), handle);
            self.touch_lru(&key);
            return;
        }
        if key.size == CoverSize::Full720 {
            while self.full_lru.len() >= 2 {
                if let Some(oldest) = self.full_lru.pop_front() {
                    self.textures.remove(&oldest);
                } else {
                    break;
                }
            }
            self.full_lru.push_back(key.clone());
            self.textures.insert(key, handle);
            return;
        }
        while self.lru.len() >= self.max_entries {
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

fn decode_original_cover_resized(track_path: &str, size: CoverSize) -> Option<ColorImage> {
    let bytes = extract_original_cover_bytes(track_path)?;
    let img = image::load_from_memory(&bytes).ok()?;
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

/// Decode embedded or folder cover artwork, capped at 1024px to keep RAM lean while staying sharp.
pub fn decode_original_cover_image(track_path: &str) -> Option<ColorImage> {
    let bytes = crate::library_store::extract_original_cover_bytes(track_path)?;
    let img = image::load_from_memory(&bytes).ok()?;
    let resized = if img.width() > 1024 || img.height() > 1024 {
        img.resize(1024, 1024, image::imageops::FilterType::Triangle)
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
    paint_art_variant_alpha(painter, rect, variant, rounding, 1.0);
}

pub fn paint_art_variant_alpha(
    painter: &egui::Painter,
    rect: Rect,
    variant: ArtVariant,
    rounding: f32,
    alpha: f32,
) {
    let w = rect.width();
    let h = rect.height();
    let p = |x: f32, y: f32| Pos2::new(rect.min.x + w * x, rect.min.y + h * y);
    let a = alpha.clamp(0.0, 1.0);
    let c = |color: Color32| color.gamma_multiply(a);

    match variant {
        ArtVariant::Sunset => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x0E, 0x13, 0x24)));
            painter.circle_filled(p(0.48, 0.43), w * 0.31, c(Color32::from_rgb(0xFF, 0x2D, 0x55)));
            painter.circle_filled(p(0.48, 0.41), w * 0.17, c(Color32::from_rgb(0x2A, 0x0B, 0x18)));
        }
        ArtVariant::Blonde => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0xF5, 0xF5, 0xF5)));
            let inner = rect.shrink(w * 0.19);
            painter.rect_filled(inner, rounding * 0.7, c(Color32::from_rgb(0x16, 0x3D, 0x34)));
            painter.circle_filled(p(0.50, 0.50), w * 0.19, c(Color32::from_rgb(0x34, 0xD3, 0x99)));
        }
        ArtVariant::Currents => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x25, 0x19, 0x3E)));
            painter.circle_filled(p(0.58, 0.60), w * 0.30, c(Color32::from_rgb(0x5E, 0x5C, 0xE6)));
            painter.circle_filled(p(0.60, 0.62), w * 0.20, c(Color32::from_rgb(0xBF, 0x5A, 0xF2)));
            painter.circle_filled(p(0.27, 0.30), w * 0.12, c(Color32::from_rgb(0xFF, 0x37, 0x5F)));
        }
        ArtVariant::AfterHours => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x0B, 0x0B, 0x0C)));
            painter.circle_filled(p(0.50, 0.50), w * 0.32, c(Color32::from_rgb(0xFA, 0x24, 0x3C)));
            painter.circle_filled(p(0.50, 0.50), w * 0.18, c(Color32::from_rgb(0x0B, 0x0B, 0x0C)));
            painter.circle_filled(p(0.50, 0.50), w * 0.08, c(Color32::from_rgb(0xFB, 0xBF, 0x24)));
        }
        ArtVariant::Orange => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0xF9, 0x73, 0x16)));
            let pill = Rect::from_center_size(p(0.50, 0.50), egui::vec2(w * 0.44, h * 0.18));
            painter.rect_filled(pill, h * 0.09, c(Color32::WHITE));
        }
        ArtVariant::Spaces => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x0F, 0x17, 0x2A)));
            painter.circle_filled(p(0.45, 0.48), w * 0.32, c(Color32::from_rgb(0x1D, 0x4E, 0xD8)));
            painter.circle_filled(p(0.66, 0.66), w * 0.16, c(Color32::from_rgb(0x2D, 0xD4, 0xBF)));
        }
        ArtVariant::Violet => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x3B, 0x07, 0x64)));
            painter.circle_filled(p(0.50, 0.50), w * 0.24, c(Color32::from_rgb(0xA8, 0x55, 0xF7)));
        }
        ArtVariant::Gold => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x45, 0x1A, 0x03)));
            painter.circle_filled(p(0.50, 0.50), w * 0.26, c(Color32::from_rgb(0xF5, 0x9E, 0x0B)));
        }
        ArtVariant::Mint => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x06, 0x4E, 0x3B)));
            painter.circle_filled(p(0.50, 0.50), w * 0.24, c(Color32::from_rgb(0x6E, 0xE7, 0xB7)));
        }
        ArtVariant::Ember => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x45, 0x0A, 0x0A)));
            painter.circle_filled(p(0.50, 0.50), w * 0.26, c(Color32::from_rgb(0xEF, 0x44, 0x44)));
        }
        ArtVariant::Ocean => {
            painter.rect_filled(rect, rounding, c(Color32::from_rgb(0x0C, 0x4A, 0x6E)));
            painter.circle_filled(p(0.50, 0.50), w * 0.26, c(Color32::from_rgb(0x38, 0xBD, 0xF8)));
        }
    }
}

pub fn paint_radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let mut mesh = Mesh::default();
    let center_idx = 0u32;
    mesh.vertices.push(Vertex {
        pos: center,
        uv: Pos2::ZERO,
        color,
    });
    const SEGMENTS: usize = 32;
    for i in 0..SEGMENTS {
        let a = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
        mesh.vertices.push(Vertex {
            pos: Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin()),
            uv: Pos2::ZERO,
            color: Color32::TRANSPARENT,
        });
    }
    for i in 0..SEGMENTS as u32 {
        let a = 1 + i;
        let b = 1 + ((i + 1) % SEGMENTS as u32);
        mesh.indices.extend_from_slice(&[center_idx, a, b]);
    }
    painter.add(mesh);
}

pub fn ambient_fallback_palette(art: &str) -> (Color32, Color32) {
    match art {
        "sunset" => (Color32::from_rgb(0xFF, 0x2D, 0x55), Color32::from_rgb(0x5E, 0x5C, 0xE6)),
        "blonde" => (Color32::from_rgb(0x34, 0xD3, 0x99), Color32::from_rgb(0x16, 0x3D, 0x34)),
        "currents" => (Color32::from_rgb(0xBF, 0x5A, 0xF2), Color32::from_rgb(0x5E, 0x5C, 0xE6)),
        "after-hours" => (Color32::from_rgb(0xFA, 0x24, 0x3C), Color32::from_rgb(0xFB, 0xBF, 0x24)),
        "orange" => (Color32::from_rgb(0xF9, 0x73, 0x16), Color32::from_rgb(0xEA, 0x58, 0x0C)),
        "spaces" => (Color32::from_rgb(0x1D, 0x4E, 0xD8), Color32::from_rgb(0x2D, 0xD4, 0xBF)),
        "violet" => (Color32::from_rgb(0xA8, 0x55, 0xF7), Color32::from_rgb(0x6B, 0x21, 0xA8)),
        "gold" => (Color32::from_rgb(0xF5, 0x9E, 0x0B), Color32::from_rgb(0xB4, 0x53, 0x09)),
        "mint" => (Color32::from_rgb(0x6E, 0xE7, 0xB7), Color32::from_rgb(0x05, 0x96, 0x69)),
        "ember" => (Color32::from_rgb(0xEF, 0x44, 0x44), Color32::from_rgb(0x99, 0x1B, 0x1B)),
        _ => (Color32::from_rgb(0x38, 0xBD, 0xF8), Color32::from_rgb(0x02, 0x84, 0xC7)),
    }
}

/// Extract vibrant primary and secondary colors from decoded cover artwork pixels.
pub fn extract_dominant_palette(img: &ColorImage) -> (Color32, Color32) {
    #[derive(Clone, Copy, Default)]
    struct Bucket {
        weight: f32,
        r: f32,
        g: f32,
        b: f32,
    }

    let mut hue_buckets = [Bucket::default(); 12];
    let mut neutral = Bucket::default();

    let step = (img.pixels.len() / 512).max(1);
    for px in img.pixels.iter().step_by(step) {
        if px.a() < 128 {
            continue;
        }
        let r = px.r() as f32 / 255.0;
        let g = px.g() as f32 / 255.0;
        let b = px.b() as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let sat = if max > 1e-4 { delta / max } else { 0.0 };
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;

        // Skip near-black and near-white highlights so rich mid-tones dominate.
        if !(0.05..=0.92).contains(&lum) {
            continue;
        }

        let mid_lum_w = 1.0 - (lum - 0.48).abs() * 1.1;
        let w = (sat * sat * 2.5 + 0.12) * mid_lum_w.max(0.15);

        if sat < 0.14 || delta < 1e-4 {
            neutral.weight += w * 0.45;
            neutral.r += r * w * 0.45;
            neutral.g += g * w * 0.45;
            neutral.b += b * w * 0.45;
        } else {
            let mut hue = if (max - r).abs() < 1e-5 {
                ((g - b) / delta).rem_euclid(6.0)
            } else if (max - g).abs() < 1e-5 {
                (b - r) / delta + 2.0
            } else {
                (r - g) / delta + 4.0
            };
            hue /= 6.0;
            let idx = ((hue * 12.0).floor() as usize).min(11);
            hue_buckets[idx].weight += w;
            hue_buckets[idx].r += r * w;
            hue_buckets[idx].g += g * w;
            hue_buckets[idx].b += b * w;
        }
    }

    let to_color = |b: Bucket, fallback: Color32| -> Color32 {
        if b.weight <= 1e-4 {
            return fallback;
        }
        let r = (b.r / b.weight).clamp(0.0, 1.0);
        let g = (b.g / b.weight).clamp(0.0, 1.0);
        let b_ch = (b.b / b.weight).clamp(0.0, 1.0);
        Color32::from_rgb(
            (r * 255.0).round() as u8,
            (g * 255.0).round() as u8,
            (b_ch * 255.0).round() as u8,
        )
    };

    let (best_idx, best_bucket) = hue_buckets
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.weight.total_cmp(&b.weight))
        .unwrap();

    let primary = if best_bucket.weight > 1e-4 {
        to_color(*best_bucket, Color32::from_rgb(0x8E, 0x3B, 0x46))
    } else {
        to_color(neutral, Color32::from_rgb(0x52, 0x38, 0x46))
    };

    let secondary_bucket = hue_buckets
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            let d = (*i as isize - best_idx as isize).abs();
            d.min(12 - d) >= 2
        })
        .max_by(|(_, a), (_, b)| a.weight.total_cmp(&b.weight))
        .map(|(_, b)| *b)
        .unwrap_or_default();

    let secondary = if secondary_bucket.weight > best_bucket.weight * 0.15 {
        to_color(secondary_bucket, primary)
    } else {
        // Warm/deep complementary shift when artwork is monochromatic.
        Color32::from_rgb(
            (primary.r() as f32 * 0.62).round() as u8,
            (primary.g() as f32 * 0.56).round() as u8,
            (primary.b() as f32 * 0.72 + 18.0).min(255.0).round() as u8,
        )
    };

    (primary, secondary)
}

