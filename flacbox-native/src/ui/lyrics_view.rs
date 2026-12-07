use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use egui::{
    epaint::{Mesh, Vertex},
    Color32, CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense, Stroke,
};

use crate::audio::AudioSnapshot;
use crate::library_store::{format_codec_badge, format_duration, ScannedTrack};

use super::{
    album_art::{paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache},
    karaoke,
    karaoke_compat::lyrics::{from_raw_lrc, Lyrics, Sync as LyricSync},
    karaoke_compat::preset::LyricStyle,
    sliders::pill_slider,
    theme,
    window_controls::render_window_controls,
};

#[derive(Clone, Debug)]
pub struct LyricLine {
    pub time_ms: Option<u64>,
    pub text: String,
}

pub enum LyricsAction {
    Close,
    TogglePlay,
    Prev,
    Next,
    ToggleShuffle,
    CycleRepeat,
    SeekMs(u64),
    SetVolume(f32),
    ToggleQueue,
}

pub struct LyricsViewState {
    karaoke_view: karaoke::View,
    karaoke_style: LyricStyle,
    cached_lyrics: Option<Lyrics>,
    cached_key: u64,
    last_track_path: Option<String>,
    sync_offset_ms: i64,
    favorite: bool,
    pass: u64,
}

impl Default for LyricsViewState {
    fn default() -> Self {
        Self {
            karaoke_view: karaoke::View::default(),
            karaoke_style: LyricStyle::default(),
            cached_lyrics: None,
            cached_key: 0,
            last_track_path: None,
            sync_offset_ms: 0,
            favorite: false,
            pass: 1,
        }
    }
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[') {
            if let Some((tag, text)) = rest.split_once(']') {
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    let clean = text.trim();
                    if !clean.is_empty() {
                        lines.push(LyricLine {
                            time_ms: Some(ms),
                            text: clean.to_string(),
                        });
                    }
                    continue;
                }
            }
        }
        lines.push(LyricLine {
            time_ms: None,
            text: trimmed.to_string(),
        });
    }
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_s, sec_s) = tag.split_once(':')?;
    let mins: u64 = min_s.trim().parse().ok()?;
    let secs: f64 = sec_s.trim().parse().ok()?;
    Some(mins * 60_000 + (secs * 1000.0).round() as u64)
}

#[allow(clippy::too_many_arguments)]
pub fn render_lyrics_overlay(
    ctx: &egui::Context,
    open: bool,
    state: &mut LyricsViewState,
    current: Option<&ScannedTrack>,
    up_next: Option<&ScannedTrack>,
    snap: &AudioSnapshot,
    shuffle: bool,
    repeat: &str,
    queue_open: bool,
    covers: &mut CoverTextureCache,
) -> Option<LyricsAction> {
    state.pass = state.pass.wrapping_add(1);
    let anim = ctx.animate_bool_with_time(egui::Id::new("lyrics_view_anim"), open, 0.28);
    if !open && anim <= 0.01 {
        state.karaoke_view.release_hidden(state.pass);
        return None;
    }

    let mut action = None;
    let screen = ctx.screen_rect();
    let y_shift = if open {
        (1.0 - anim) * 28.0
    } else {
        (1.0 - anim) * 20.0
    };
    let overlay_rect = screen.translate(egui::vec2(0.0, y_shift));

    egui::Area::new(egui::Id::new("lyrics_fullscreen_overlay"))
        .order(Order::Foreground)
        .fixed_pos(overlay_rect.min)
        .interactable(open)
        .show(ctx, |ui| {
            ui.set_min_size(overlay_rect.size());
            ui.set_max_size(overlay_rect.size());

            let bg_alpha = (anim * 255.0).round() as u8;
            let bg = Color32::from_rgba_unmultiplied(0x0F, 0x09, 0x1A, bg_alpha);
            ui.painter().rect_filled(overlay_rect, 0.0, bg);

            // 3 soft vertex-alpha radial ambient glow meshes
            let (glow1, glow2) =
                ambient_palette(current.map(|t| t.art.as_str()).unwrap_or("sunset"));
            paint_radial_glow(
                ui.painter(),
                Pos2::new(overlay_rect.min.x + 120.0, overlay_rect.min.y + 80.0),
                440.0,
                glow1.gamma_multiply(anim * 0.30),
            );
            paint_radial_glow(
                ui.painter(),
                Pos2::new(overlay_rect.max.x - 220.0, overlay_rect.min.y + 340.0),
                460.0,
                glow2.gamma_multiply(anim * 0.24),
            );
            paint_radial_glow(
                ui.painter(),
                Pos2::new(overlay_rect.center().x + 80.0, overlay_rect.max.y - 100.0),
                380.0,
                glow1.gamma_multiply(anim * 0.18),
            );

            // Floating Top Bar
            let top_rect = Rect::from_min_size(
                overlay_rect.min,
                egui::vec2(overlay_rect.width(), 56.0),
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(top_rect.shrink2(egui::vec2(28.0, 10.0))),
                |ui| {
                    ui.horizontal_centered(|ui| {
                        if pill_btn(ui, "‹ Library", false) {
                            action = Some(LyricsAction::Close);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            render_window_controls(ui, ctx);
                            ui.add_space(12.0);
                            if pill_btn(ui, "Up Next", queue_open) {
                                action = Some(LyricsAction::ToggleQueue);
                            }
                            ui.add_space(8.0);
                            if pill_btn(ui, "Lyrics", true) {
                                action = Some(LyricsAction::Close);
                            }
                        });
                    });
                },
            );

            // Main 2-column body (5/12 left player, 7/12 right BitChord karaoke)
            let body_rect = Rect::from_min_max(
                Pos2::new(overlay_rect.min.x, top_rect.max.y),
                Pos2::new(overlay_rect.max.x, overlay_rect.max.y - 42.0),
            );
            let left_w = (body_rect.width() * (5.0 / 12.0)).round();
            let left_rect =
                Rect::from_min_size(body_rect.min, egui::vec2(left_w, body_rect.height()));
            let right_rect =
                Rect::from_min_max(Pos2::new(left_rect.max.x, body_rect.min.y), body_rect.max);

            // Left Column: Stationary ~360x360 Album Art + Controls
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                ui.vertical_centered(|ui| {
                    let art_size = (left_rect.width() - 96.0)
                        .min(left_rect.height() - 250.0)
                        .clamp(240.0, 360.0);
                    let top_pad = ((left_rect.height() - (art_size + 224.0)) * 0.5).max(12.0);
                    ui.add_space(top_pad);

                    let (art_rect, _) =
                        ui.allocate_exact_size(egui::vec2(art_size, art_size), Sense::hover());

                    paint_radial_glow(
                        ui.painter(),
                        art_rect.center(),
                        art_size * 0.78,
                        glow1.gamma_multiply(anim * 0.34),
                    );

                    if let Some(track) = current {
                        if let Some(cf) = track.cover_file.as_deref() {
                            if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Full720) {
                                paint_rounded_image(
                                    ui.painter(),
                                    art_rect,
                                    tex,
                                    16.0,
                                    theme::INK.gamma_multiply(anim),
                                );
                            } else {
                                paint_art_variant(
                                    ui.painter(),
                                    art_rect,
                                    ArtVariant::from_str(&track.art),
                                    16.0,
                                );
                            }
                        } else {
                            paint_art_variant(
                                ui.painter(),
                                art_rect,
                                ArtVariant::from_str(&track.art),
                                16.0,
                            );
                        }
                    }

                    ui.add_space(18.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(art_size, 220.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            if let Some(track) = current {
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        egui::vec2((art_size - 40.0).max(120.0), 42.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&track.title)
                                                        .size(20.0)
                                                        .strong()
                                                        .color(theme::INK),
                                                )
                                                .truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!(
                                                        "{} — {}",
                                                        track.artist, track.album
                                                    ))
                                                    .size(theme::TEXT_NAV)
                                                    .color(theme::INK_DIM),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let (h_rect, h_resp) = ui.allocate_exact_size(
                                                egui::vec2(32.0, 32.0),
                                                Sense::click(),
                                            );
                                            ui.painter().circle_filled(
                                                h_rect.center(),
                                                16.0,
                                                theme::GLASS,
                                            );
                                            ui.painter().circle_stroke(
                                                h_rect.center(),
                                                16.0,
                                                Stroke::new(1.0_f32, theme::LINE),
                                            );
                                            ui.painter().text(
                                                h_rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                if state.favorite { "♥" } else { "♡" },
                                                egui::FontId::proportional(14.0),
                                                if state.favorite {
                                                    theme::ACCENT_BRIGHT
                                                } else {
                                                    theme::INK_SOFT
                                                },
                                            );
                                            if h_resp.clicked() {
                                                state.favorite = !state.favorite;
                                            }
                                        },
                                    );
                                });

                                ui.add_space(12.0);
                                let dur_ms = snap.duration_ms.unwrap_or(track.duration_ms);
                                let pos_ms = snap.position_ms.min(dur_ms.max(snap.position_ms));
                                let progress = if dur_ms > 0 {
                                    pos_ms as f32 / dur_ms as f32
                                } else {
                                    0.0
                                };
                                if let Some(frac) =
                                    pill_slider(ui, "lyrics_seek", art_size, progress, dur_ms > 0)
                                {
                                    action = Some(LyricsAction::SeekMs(
                                        (frac * dur_ms as f32).round() as u64,
                                    ));
                                }

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format_duration(pos_ms))
                                            .size(11.0)
                                            .color(theme::INK_FAINT),
                                    );
                                    let badge_label = if snap.bit_perfect {
                                        format!(
                                            "Bit-Perfect · {}-bit",
                                            snap.bit_depth.unwrap_or(24)
                                        )
                                    } else {
                                        format!(
                                            "Lossless · {}-bit",
                                            snap.bit_depth.unwrap_or(16)
                                        )
                                    };
                                    let avail_mid = (art_size - 74.0).max(80.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(avail_mid, 20.0),
                                        egui::Layout::centered_and_justified(
                                            egui::Direction::LeftToRight,
                                        ),
                                        |ui| {
                                            Frame::new()
                                                .fill(theme::GLASS_SOFT)
                                                .stroke(Stroke::new(1.0_f32, theme::LINE))
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::symmetric(8, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(badge_label)
                                                            .size(10.0)
                                                            .strong()
                                                            .color(if snap.bit_perfect {
                                                                theme::ACCENT_BRIGHT
                                                            } else {
                                                                theme::INK_SOFT
                                                            }),
                                                    );
                                                });
                                        },
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let rem = dur_ms.saturating_sub(pos_ms);
                                            ui.label(
                                                RichText::new(format!("-{}", format_duration(rem)))
                                                    .size(11.0)
                                                    .color(theme::INK_FAINT),
                                            );
                                        },
                                    );
                                });

                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    let pad = ((art_size - 210.0) * 0.5).max(0.0);
                                    ui.add_space(pad);
                                    ui.spacing_mut().item_spacing.x = 14.0;
                                    if small_ctrl(ui, "⇄", shuffle) {
                                        action = Some(LyricsAction::ToggleShuffle);
                                    }
                                    if small_ctrl(ui, "⏮", false) {
                                        action = Some(LyricsAction::Prev);
                                    }
                                    let (p_rect, p_resp) = ui.allocate_exact_size(
                                        egui::vec2(44.0, 44.0),
                                        Sense::click(),
                                    );
                                    ui.painter().circle_filled(p_rect.center(), 21.0, theme::INK);
                                    ui.painter().text(
                                        p_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        if snap.playing { "⏸" } else { "▶" },
                                        egui::FontId::proportional(16.0),
                                        theme::CANVAS,
                                    );
                                    if p_resp.clicked() {
                                        action = Some(LyricsAction::TogglePlay);
                                    }
                                    if small_ctrl(ui, "⏭", false) {
                                        action = Some(LyricsAction::Next);
                                    }
                                    let rep = if repeat == "one" { "↻1" } else { "↻" };
                                    if small_ctrl(ui, rep, repeat != "off") {
                                        action = Some(LyricsAction::CycleRepeat);
                                    }
                                });

                                ui.add_space(12.0);
                                if snap.bit_perfect {
                                    ui.label(
                                        RichText::new("Bit-Perfect Output • Volume Locked (100%)")
                                            .size(11.0)
                                            .strong()
                                            .color(theme::ACCENT_BRIGHT),
                                    );
                                } else if let Some(v) =
                                    pill_slider(ui, "lyrics_vol", art_size, snap.volume, true)
                                {
                                    action = Some(LyricsAction::SetVolume(v));
                                }
                            }
                        },
                    );
                });
            });

            // Right Column: BitChord-PC Full Karaoke Renderer
            let stage_rect = right_rect.shrink2(egui::vec2(24.0, 12.0));
            let cur_path = current.map(|t| t.path.clone());
            if cur_path != state.last_track_path {
                state.last_track_path = cur_path.clone();
                state.karaoke_view.reset();
                let dur_ms = snap
                    .duration_ms
                    .or_else(|| current.map(|t| t.duration_ms))
                    .unwrap_or(180_000);
                state.cached_lyrics = current
                    .and_then(|t| t.lrc.as_deref())
                    .and_then(|raw| from_raw_lrc(raw, dur_ms));
                let mut h = DefaultHasher::new();
                cur_path.hash(&mut h);
                state.cached_key = h.finish();
            }

            let has_synced = state
                .cached_lyrics
                .as_ref()
                .is_some_and(|l| l.sync != LyricSync::None);

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(stage_rect), |ui| {
                ui.set_clip_rect(stage_rect);

                if let Some(lyrics) = state.cached_lyrics.as_ref() {
                    let effective_pos_ms =
                        (snap.position_ms as i64 + state.sync_offset_ms).max(0) as u64;
                    let n = lyrics.lines.len();
                    let frame = karaoke::Frame {
                        lyrics,
                        key: state.cached_key,
                        roman: std::iter::repeat_with(|| None).take(n).collect(),
                        trans: vec![None; n],
                        t: effective_pos_ms as f64 / 1000.0,
                        playing: snap.playing,
                        now: ctx.input(|i| i.time),
                        rect: stage_rect,
                        style: &state.karaoke_style,
                        accent: glow1,
                        centered: false,
                        scale: 1.0,
                        glow_boost: 0.45,
                        light: false,
                    };
                    let out = state.karaoke_view.show(ui, frame);
                    if let Some(seek_s) = out.seek {
                        action = Some(LyricsAction::SeekMs(
                            (seek_s * 1000.0).round().max(0.0) as u64,
                        ));
                    }
                    if out.animating || snap.playing {
                        ctx.request_repaint();
                    }
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(stage_rect.height() * 0.36);
                            ui.label(
                                RichText::new("No lyrics available")
                                    .size(22.0)
                                    .strong()
                                    .color(theme::INK_DIM),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(
                                    "No embedded USLT/LYRICS tags or sidecar .lrc file found for this track.",
                                )
                                .size(theme::TEXT_BODY)
                                .color(theme::INK_FAINT),
                            );
                        });
                    });
                }
            });

            // Footer Strip
            let footer_rect = Rect::from_min_size(
                Pos2::new(overlay_rect.min.x, overlay_rect.max.y - 42.0),
                egui::vec2(overlay_rect.width(), 42.0),
            );
            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(footer_rect.shrink2(egui::vec2(28.0, 4.0))),
                |ui| {
                    ui.horizontal_centered(|ui| {
                        if let Some(track) = current {
                            let lyrics_kind = if state.cached_lyrics.is_none() {
                                "No Lyrics"
                            } else if has_synced {
                                "Synced Lyrics"
                            } else {
                                "Plain Lyrics"
                            };
                            let spec_str = if snap.bit_perfect {
                                format!(
                                    "BIT-PERFECT · {}-bit / {:.1} kHz · {}",
                                    snap.bit_depth.unwrap_or(24),
                                    snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0,
                                    lyrics_kind
                                )
                            } else {
                                format!("{} · {}", format_codec_badge(&track.codec), lyrics_kind)
                            };
                            ui.label(
                                RichText::new(spec_str)
                                    .size(theme::TEXT_META)
                                    .color(if snap.bit_perfect {
                                        theme::ACCENT_BRIGHT
                                    } else {
                                        theme::INK_FAINT
                                    }),
                            );
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(next_t) = up_next {
                                let up_resp = Frame::new()
                                    .fill(theme::GLASS_SOFT)
                                    .stroke(Stroke::new(1.0_f32, theme::LINE))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(12, 4))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!(
                                                "Up Next: {} — {}",
                                                next_t.title, next_t.artist
                                            ))
                                            .size(11.0)
                                            .color(theme::INK_DIM),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if up_resp.clicked() {
                                    action = Some(LyricsAction::ToggleQueue);
                                }
                                ui.add_space(10.0);
                            }

                            if has_synced {
                                Frame::new()
                                    .fill(theme::GLASS_SOFT)
                                    .stroke(Stroke::new(1.0_f32, theme::LINE))
                                    .corner_radius(CornerRadius::same(12))
                                    .inner_margin(Margin::symmetric(10, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            ui.label(
                                                RichText::new("Sync:")
                                                    .size(11.0)
                                                    .color(theme::INK_FAINT),
                                            );
                                            if ui.small_button("-0.5s").clicked() {
                                                state.sync_offset_ms -= 500;
                                            }
                                            let offset_label =
                                                format!("{:+.1}s", state.sync_offset_ms as f32 / 1000.0);
                                            if ui
                                                .small_button(
                                                    RichText::new(offset_label)
                                                        .size(11.0)
                                                        .color(theme::INK_SOFT),
                                                )
                                                .clicked()
                                            {
                                                state.sync_offset_ms = 0;
                                            }
                                            if ui.small_button("+0.5s").clicked() {
                                                state.sync_offset_ms += 500;
                                            }
                                        });
                                    });
                            }
                        });
                    });
                },
            );
        });

    action
}

fn ambient_palette(art: &str) -> (Color32, Color32) {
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

fn paint_radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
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

fn pill_btn(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let w = (label.len() as f32 * 7.5 + 24.0).max(76.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
    let fill = if active {
        theme::ACCENT_BRIGHT.gamma_multiply(0.22)
    } else if resp.hovered() {
        theme::GLASS_STRONG
    } else {
        theme::GLASS_SOFT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(16), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(16),
        Stroke::new(
            1.0_f32,
            if active {
                theme::ACCENT_BRIGHT.gamma_multiply(0.5)
            } else {
                theme::LINE
            },
        ),
        egui::StrokeKind::Middle,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(theme::TEXT_BODY),
        if active {
            theme::ACCENT_BRIGHT
        } else {
            theme::INK_SOFT
        },
    );
    resp.clicked()
}

fn small_ctrl(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(15), theme::GLASS);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(14.0),
        if active {
            theme::ACCENT_BRIGHT
        } else {
            theme::INK_SOFT
        },
    );
    resp.clicked()
}
