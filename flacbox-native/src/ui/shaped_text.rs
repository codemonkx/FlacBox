use std::{
    collections::{hash_map::DefaultHasher, HashMap},
    hash::{Hash, Hasher},
    sync::Arc,
};

use ab_glyph::{Font, PxScale};
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use rustybuzz::{Face as BuzzFace, UnicodeBuffer};

use super::theme;

fn is_indic_char(c: char) -> bool {
    ('\u{0900}'..='\u{0D7F}').contains(&c) || matches!(c, '\u{200C}' | '\u{200D}')
}

pub fn needs_complex_shaping(text: &str) -> bool {
    text.chars()
        .any(|c| ('\u{0900}'..='\u{0D7F}').contains(&c))
}

fn split_script_runs(text: &str) -> Vec<(bool, &str)> {
    let mut runs = Vec::new();
    let mut iter = text.char_indices();
    let Some((first_idx, first_ch)) = iter.next() else {
        return runs;
    };
    let mut run_start = first_idx;
    let mut run_indic = is_indic_char(first_ch);
    for (idx, ch) in iter {
        let indic = is_indic_char(ch);
        if indic != run_indic {
            runs.push((run_indic, &text[run_start..idx]));
            run_start = idx;
            run_indic = indic;
        }
    }
    runs.push((run_indic, &text[run_start..]));
    runs
}

#[derive(Clone)]
pub struct ShapedLineTex {
    pub crisp_tex: TextureHandle,
    pub logical_size: Vec2,
    pub blur_tex: Option<(TextureHandle, Rect)>,
}

pub struct ShapedTextCache {
    entries: HashMap<u64, ShapedLineTex>,
}

impl Default for ShapedTextCache {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl ShapedTextCache {
    pub fn release_textures(&mut self) {
        self.entries.clear();
    }

    pub fn get_or_shape_line(
        &mut self,
        ctx: &egui::Context,
        text: &str,
        font_size: f32,
        wrap_width: f32,
        ppp: f32,
        blur_radius_px: f32,
    ) -> Option<ShapedLineTex> {
        let key = {
            let mut h = DefaultHasher::new();
            text.hash(&mut h);
            font_size.to_bits().hash(&mut h);
            wrap_width.round().to_bits().hash(&mut h);
            ppp.to_bits().hash(&mut h);
            h.finish()
        };
        if let Some(cached) = self.entries.get(&key) {
            return Some(cached.clone());
        }
        let indic_bytes = theme::tamil_font_bytes()?;
        let latin_bytes = theme::primary_sans_bytes();
        let built = shape_and_rasterize(
            ctx,
            &indic_bytes,
            latin_bytes,
            text,
            font_size,
            wrap_width,
            ppp,
            blur_radius_px,
            key,
        )?;
        self.entries.insert(key, built.clone());
        Some(built)
    }
}

struct FontMetrics<'a> {
    buzz: BuzzFace<'a>,
    ab: ab_glyph::FontRef<'a>,
    du_to_px: f32,
    du_to_pt: f32,
    ab_scale: PxScale,
    ascent_px: f32,
}

impl<'a> FontMetrics<'a> {
    fn new(bytes: &'a [u8], font_size: f32, supersample: f32) -> Option<Self> {
        let buzz = BuzzFace::from_slice(bytes, 0)?;
        let ab = ab_glyph::FontRef::try_from_slice(bytes).ok()?;
        let upem = buzz.units_per_em().max(1) as f32;
        let px_size = font_size * supersample;
        let du_to_px = px_size / upem;
        let du_to_pt = font_size / upem;
        let ab_scale = PxScale::from(px_size * ab.height_unscaled() / upem);
        let ascent_px = (ab.ascent_unscaled() / upem) * px_size;
        Some(Self {
            buzz,
            ab,
            du_to_px,
            du_to_pt,
            ab_scale,
            ascent_px,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn shape_and_rasterize(
    ctx: &egui::Context,
    indic_bytes: &Arc<Vec<u8>>,
    latin_bytes: &[u8],
    text: &str,
    font_size: f32,
    wrap_width: f32,
    ppp: f32,
    blur_radius_px: f32,
    cache_key: u64,
) -> Option<ShapedLineTex> {
    let supersample = (ppp * 2.0).max(2.0);
    let indic_font = FontMetrics::new(indic_bytes, font_size, supersample)?;
    let latin_font = FontMetrics::new(latin_bytes, font_size, supersample)?;

    let line_height_pt = font_size * 1.25;
    let line_height_px = line_height_pt * supersample;
    let ascent_px = indic_font.ascent_px.max(latin_font.ascent_px);

    let wrapped_lines = wrap_text_shaped(&indic_font, &latin_font, text, wrap_width);
    if wrapped_lines.is_empty() {
        return None;
    }

    let mut shaped_rows: Vec<Vec<(bool, rustybuzz::GlyphBuffer)>> =
        Vec::with_capacity(wrapped_lines.len());
    let mut max_w_px = 1.0_f32;
    for line_str in &wrapped_lines {
        let mut row_runs = Vec::new();
        let mut row_w_px = 0.0_f32;
        for (is_indic, run_str) in split_script_runs(line_str) {
            let fm = if is_indic { &indic_font } else { &latin_font };
            let mut buf = UnicodeBuffer::new();
            buf.push_str(run_str);
            let output = rustybuzz::shape(&fm.buzz, &[], buf);
            let run_w_px: f32 = output
                .glyph_positions()
                .iter()
                .map(|p| p.x_advance as f32 * fm.du_to_px)
                .sum();
            row_w_px += run_w_px;
            row_runs.push((is_indic, output));
        }
        max_w_px = max_w_px.max(row_w_px);
        shaped_rows.push(row_runs);
    }

    let pad_px = 4usize;
    let tex_w = (max_w_px.ceil() as usize + pad_px * 2).max(4);
    let tex_h = ((wrapped_lines.len() as f32 * line_height_px).ceil() as usize + pad_px * 2).max(4);
    let mut alpha = vec![0u8; tex_w * tex_h];

    for (row_idx, row_runs) in shaped_rows.iter().enumerate() {
        let mut cursor_x = pad_px as f32;
        let mut baseline_y = pad_px as f32 + row_idx as f32 * line_height_px + ascent_px;
        for (is_indic, output) in row_runs {
            let fm = if *is_indic { &indic_font } else { &latin_font };
            for (info, pos) in output
                .glyph_infos()
                .iter()
                .zip(output.glyph_positions().iter())
            {
                let gx = cursor_x + pos.x_offset as f32 * fm.du_to_px;
                let gy = baseline_y - pos.y_offset as f32 * fm.du_to_px;
                let glyph = ab_glyph::Glyph {
                    id: ab_glyph::GlyphId(info.glyph_id as u16),
                    scale: fm.ab_scale,
                    position: ab_glyph::point(gx, gy),
                };
                if let Some(outlined) = fm.ab.outline_glyph(glyph) {
                    let bounds = outlined.px_bounds();
                    outlined.draw(|lx, ly, cov| {
                        let px = bounds.min.x.floor() as i32 + lx as i32;
                        let py = bounds.min.y.floor() as i32 + ly as i32;
                        if px >= 0 && py >= 0 && (px as usize) < tex_w && (py as usize) < tex_h {
                            let idx = py as usize * tex_w + px as usize;
                            let a = (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
                            if a > alpha[idx] {
                                alpha[idx] = a;
                            }
                        }
                    });
                }
                cursor_x += pos.x_advance as f32 * fm.du_to_px;
                baseline_y -= pos.y_advance as f32 * fm.du_to_px;
            }
        }
    }

    let crisp_pixels: Vec<Color32> = alpha
        .iter()
        .map(|&a| Color32::from_rgba_premultiplied(a, a, a, a))
        .collect();
    let crisp_img = ColorImage {
        size: [tex_w, tex_h],
        pixels: crisp_pixels,
    };
    let crisp_tex = ctx.load_texture(
        format!("shaped-crisp-{cache_key}"),
        crisp_img,
        TextureOptions::LINEAR,
    );
    let logical_size = Vec2::new(tex_w as f32 / supersample, tex_h as f32 / supersample);

    let blur_tex = rasterize_shaped_blur(
        ctx,
        &alpha,
        tex_w,
        tex_h,
        supersample,
        blur_radius_px,
        cache_key,
    );

    Some(ShapedLineTex {
        crisp_tex,
        logical_size,
        blur_tex,
    })
}

fn measure_runs_pt(indic: &FontMetrics<'_>, latin: &FontMetrics<'_>, text: &str) -> f32 {
    let mut w = 0.0_f32;
    for (is_indic, run_str) in split_script_runs(text) {
        let fm = if is_indic { indic } else { latin };
        let mut buf = UnicodeBuffer::new();
        buf.push_str(run_str);
        w += rustybuzz::shape(&fm.buzz, &[], buf)
            .glyph_positions()
            .iter()
            .map(|p| p.x_advance as f32 * fm.du_to_pt)
            .sum::<f32>();
    }
    w
}

fn wrap_text_shaped(
    indic: &FontMetrics<'_>,
    latin: &FontMetrics<'_>,
    text: &str,
    max_w: f32,
) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }

    let mut space_buf = UnicodeBuffer::new();
    space_buf.push_str(" ");
    let space_w = rustybuzz::shape(&latin.buzz, &[], space_buf)
        .glyph_positions()
        .iter()
        .map(|p| p.x_advance as f32 * latin.du_to_pt)
        .sum::<f32>()
        .max(4.0);

    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_w = 0.0_f32;

    for word in words {
        let word_w = measure_runs_pt(indic, latin, word);

        if current.is_empty() {
            current.push_str(word);
            current_w = word_w;
        } else if current_w + space_w + word_w <= max_w {
            current.push(' ');
            current.push_str(word);
            current_w += space_w + word_w;
        } else {
            lines.push(current);
            current = word.to_string();
            current_w = word_w;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn rasterize_shaped_blur(
    ctx: &egui::Context,
    src_alpha: &[u8],
    src_w: usize,
    src_h: usize,
    supersample: f32,
    blur_radius_px: f32,
    cache_key: u64,
) -> Option<(TextureHandle, Rect)> {
    let sigma = blur_radius_px * supersample;
    let pad = (sigma * 3.0).ceil() as usize;
    let dst_w = src_w + pad * 2;
    let dst_h = src_h + pad * 2;
    let mut alpha = vec![0.0_f32; dst_w * dst_h];

    for y in 0..src_h {
        for x in 0..src_w {
            alpha[(y + pad) * dst_w + (x + pad)] = src_alpha[y * src_w + x] as f32;
        }
    }

    let radius = (sigma * 2.5).ceil() as usize;
    if radius > 0 {
        let mut kernel = Vec::with_capacity(radius * 2 + 1);
        let mut sum = 0.0_f32;
        for i in -(radius as isize)..=(radius as isize) {
            let v = (-(i as f32 * i as f32) / (2.0 * sigma * sigma)).exp();
            kernel.push(v);
            sum += v;
        }
        for v in &mut kernel {
            *v /= sum;
        }

        let mut tmp = vec![0.0_f32; dst_w * dst_h];
        for y in 0..dst_h {
            let row = y * dst_w;
            for x in 0..dst_w {
                let mut acc = 0.0_f32;
                for (ki, &w) in kernel.iter().enumerate() {
                    let sx = x as isize + ki as isize - radius as isize;
                    if sx >= 0 && (sx as usize) < dst_w {
                        acc += alpha[row + sx as usize] * w;
                    }
                }
                tmp[row + x] = acc;
            }
        }
        for x in 0..dst_w {
            for y in 0..dst_h {
                let mut acc = 0.0_f32;
                for (ki, &w) in kernel.iter().enumerate() {
                    let sy = y as isize + ki as isize - radius as isize;
                    if sy >= 0 && (sy as usize) < dst_h {
                        acc += tmp[sy as usize * dst_w + x] * w;
                    }
                }
                alpha[y * dst_w + x] = acc;
            }
        }
    }

    let pixels: Vec<Color32> = alpha
        .iter()
        .map(|&v| {
            let a = v.clamp(0.0, 255.0).round() as u8;
            Color32::from_rgba_premultiplied(a, a, a, a)
        })
        .collect();
    let img = ColorImage {
        size: [dst_w, dst_h],
        pixels,
    };
    let tex = ctx.load_texture(format!("shaped-blur-{cache_key}"), img, TextureOptions::LINEAR);
    let pad_pt = pad as f32 / supersample;
    let rect = Rect::from_min_size(
        Pos2::new(-pad_pt, -pad_pt),
        Vec2::new(dst_w as f32 / supersample, dst_h as f32 / supersample),
    );
    Some((tex, rect))
}

