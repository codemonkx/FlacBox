use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use egui::{
    epaint::{Mesh, Vertex},
    layers::ShapeIdx,
    Color32, ColorImage, CornerRadius, Frame, Galley, Margin, Order, Pos2, Rect, RichText, Sense,
    Stroke, TextureHandle, TextureOptions, Vec2,
};

use crate::audio::AudioSnapshot;
use crate::library_store::{format_codec_badge, format_duration, ScannedTrack};

use super::{
    album_art::{paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache},
    karaoke_compat::lyrics::{from_raw_lrc, Lyrics, Sync as LyricSync},
    karaoke_compat::preset::Weight,
    karaoke_compat::theme as lyric_theme,
    shaped_text::{needs_complex_shaping, ShapedLineTex, ShapedTextCache},
    theme,
};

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

#[derive(Clone)]
struct TrackTransitionSnapshot {
    title: String,
    artist: String,
    album: String,
    art: String,
    cover_file: Option<String>,
    glow1: Color32,
    glow2: Color32,
}

pub struct LyricsViewState {
    teleprompter: TeleprompterState,
    cached_lyrics: Option<Lyrics>,
    cached_key: u64,
    last_track_path: Option<String>,
    sync_offset_ms: i64,
    favorite: bool,
    pending_skip_dir: i8,
    slide_dir: f32,
    carousel_t: f32,
    outgoing_cover: Option<TextureHandle>,
    last_active_cover: Option<TextureHandle>,
    current_snapshot: Option<TrackTransitionSnapshot>,
    prev_snapshot: Option<TrackTransitionSnapshot>,
    track_transition_start: Option<std::time::Instant>,
    bg_prev_glow: Option<(Color32, Color32)>,
    bg_curr_glow: Option<(Color32, Color32)>,
    bg_transition_start: Option<std::time::Instant>,
}

impl Default for LyricsViewState {
    fn default() -> Self {
        Self {
            teleprompter: TeleprompterState::default(),
            cached_lyrics: None,
            cached_key: 0,
            last_track_path: None,
            sync_offset_ms: 0,
            favorite: false,
            pending_skip_dir: 1,
            slide_dir: 1.0,
            carousel_t: 1.0,
            outgoing_cover: None,
            last_active_cover: None,
            current_snapshot: None,
            prev_snapshot: None,
            track_transition_start: None,
            bg_prev_glow: None,
            bg_curr_glow: None,
            bg_transition_start: None,
        }
    }
}

impl LyricsViewState {
    pub fn set_skip_direction(&mut self, dir: i8) {
        self.pending_skip_dir = if dir < 0 { -1 } else { 1 };
    }

    pub fn on_track_changed(&mut self) {
        self.teleprompter.release_textures();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_lyrics_overlay(
    ctx: &egui::Context,
    open: bool,
    lyrics_transition: f32,
    pill_artwork_rect: Option<Rect>,
    state: &mut LyricsViewState,
    current: Option<&ScannedTrack>,
    up_next: Option<&ScannedTrack>,
    snap: &AudioSnapshot,
    shuffle: bool,
    repeat: &str,
    _queue_open: bool,
    active_cover: Option<&egui::TextureHandle>,
    covers: &mut CoverTextureCache,
) -> Option<LyricsAction> {
    let frame_start = std::time::Instant::now();
    let t = lyrics_transition;
    let anim = t.clamp(0.0, 1.0);
    if !open && anim <= 0.005 {
        state.teleprompter.release_textures();
        return None;
    }

    let now = std::time::Instant::now();
    let target_glow = current
        .and_then(|t| t.cover_file.as_deref())
        .and_then(|cf| covers.palette_for(cf))
        .unwrap_or_else(|| {
            ambient_palette(current.map(|t| t.art.as_str()).unwrap_or("sunset"))
        });

    let cur_path = current.map(|t| t.path.clone());
    if cur_path != state.last_track_path {
        let had_prev = state.last_track_path.is_some();
        state.last_track_path = cur_path.clone();
        state.teleprompter.reset();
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

        if had_prev {
            if let Some(old_snap) = state.current_snapshot.take() {
                state.prev_snapshot = Some(old_snap);
                state.outgoing_cover = state.last_active_cover.take();
                state.slide_dir = if state.pending_skip_dir < 0 { -1.0 } else { 1.0 };
                state.carousel_t = 0.0;
                state.track_transition_start = Some(now);
            }
            let current_bg = state.bg_curr_glow.unwrap_or(target_glow);
            state.bg_prev_glow = Some(current_bg);
            state.bg_transition_start = Some(now);
        }
        state.pending_skip_dir = 1;
        state.bg_curr_glow = Some(target_glow);
        state.current_snapshot = current.map(|t| TrackTransitionSnapshot {
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            art: t.art.clone(),
            cover_file: t.cover_file.clone(),
            glow1: target_glow.0,
            glow2: target_glow.1,
        });
    } else {
        state.bg_curr_glow = Some(target_glow);
        if let Some(s) = state.current_snapshot.as_mut() {
            s.glow1 = target_glow.0;
            s.glow2 = target_glow.1;
        }
    }
    if let Some(tex) = active_cover {
        state.last_active_cover = Some(tex.clone());
    }

    // Smooth 400ms ambient gradient crossfade
    let (glow1, glow2) = if let (Some(prev), Some(bg_start)) =
        (state.bg_prev_glow, state.bg_transition_start)
    {
        let raw = (now.duration_since(bg_start).as_secs_f32() / 0.40).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - raw).powi(3);
        if raw < 1.0 {
            ctx.request_repaint();
        } else {
            state.bg_prev_glow = None;
            state.bg_transition_start = None;
        }
        (
            lerp_color32(prev.0, target_glow.0, ease),
            lerp_color32(prev.1, target_glow.1, ease),
        )
    } else {
        target_glow
    };

    // Carousel Basic 300ms cubic-out horizontal slide & scale
    let carousel_t = if let Some(t_start) = state.track_transition_start {
        let raw = (now.duration_since(t_start).as_secs_f32() / 0.30).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - raw).powi(3);
        state.carousel_t = ease;
        if raw < 1.0 {
            ctx.request_repaint();
        } else {
            state.carousel_t = 1.0;
            state.outgoing_cover = None;
            state.prev_snapshot = None;
            state.track_transition_start = None;
        }
        ease
    } else {
        state.carousel_t = 1.0;
        1.0
    };
    let meta_in_alpha = anim * ((carousel_t - 0.25) / 0.75).clamp(0.0, 1.0);
    let meta_out_alpha = anim * (1.0 - (carousel_t / 0.35).clamp(0.0, 1.0));

    let mut action = None;
    let overlay_rect = ctx.screen_rect();
    let bg_alpha = (t / 0.85).clamp(0.0, 1.0);
    let controls_t = ((t - 0.25) / 0.75).clamp(0.0, 1.0);
    let controls_dy = 16.0 * (1.0 - controls_t);
    let lyrics_t = ((t - 0.35) / 0.65).clamp(0.0, 1.0);
    let lyrics_dx = 24.0 * (1.0 - lyrics_t);
    let lyrics_dy = 8.0 * (1.0 - lyrics_t);

    egui::Area::new(egui::Id::new("lyrics_fullscreen_overlay"))
        .order(Order::Foreground)
        .constrain(false)
        .fixed_pos(overlay_rect.min)
        .interactable(open)
        .show(ctx, |ui| {
            ui.set_min_size(overlay_rect.size());
            ui.set_max_size(overlay_rect.size());
            ui.set_clip_rect(overlay_rect);

            // Full-bleed dominant album-art color wash backdrop (fades in across t: 0.0 -> 0.85)
            paint_color_wash_backdrop(
                &ui.painter().with_clip_rect(overlay_rect),
                overlay_rect,
                glow1,
                glow2,
                bg_alpha,
            );

            // Floating Top Bar (< Library on top-left; global traffic lights on top-right)
            let top_rect = Rect::from_min_size(
                overlay_rect.min,
                egui::vec2(overlay_rect.width(), 52.0),
            );
            let bar_inner = Rect::from_min_max(
                Pos2::new(top_rect.min.x + 28.0, top_rect.min.y + 10.0),
                Pos2::new(top_rect.max.x - 96.0, top_rect.min.y + 42.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_inner), |ui| {
                ui.set_opacity(controls_t);
                ui.horizontal_centered(|ui| {
                    if pill_btn(ui, "‹ Library", false) {
                        action = Some(LyricsAction::Close);
                    }
                });
            });

            // Main 2-column body (5/12 left player, 7/12 right BitChord karaoke)
            let body_rect = Rect::from_min_max(
                Pos2::new(overlay_rect.min.x, top_rect.max.y),
                Pos2::new(overlay_rect.max.x, overlay_rect.max.y - 42.0),
            );
            let shift_x = 48.0_f32;
            let left_w = (body_rect.width() * (5.0 / 12.0)).round();
            let left_rect = Rect::from_min_size(
                Pos2::new(body_rect.min.x + shift_x, body_rect.min.y),
                egui::vec2(left_w, body_rect.height()),
            );
            let right_rect =
                Rect::from_min_max(Pos2::new(left_rect.max.x, body_rect.min.y), body_rect.max);

            // Left Column: Shared-Element Hero Cover Morph + Staggered Controls
            let art_size = (left_rect.width() - 68.0)
                .min(left_rect.height() - 236.0)
                .clamp(280.0, 444.0);
            let top_pad = ((left_rect.height() - (art_size + 216.0)) * 0.5).max(8.0);
            let target_art_rect = Rect::from_min_size(
                Pos2::new(
                    left_rect.center().x - art_size * 0.5,
                    left_rect.min.y + top_pad,
                ),
                egui::vec2(art_size, art_size),
            );
            let hero_rect = if let Some(src) = pill_artwork_rect {
                lerp_rect(src, target_art_rect, t)
            } else {
                target_art_rect
            };
            let hero_radius = 7.0 + (14.0 - 7.0) * anim;
            let hero_painter = ui.painter().with_clip_rect(overlay_rect);

            // Soft, wide radial ambient glow behind the morphing artwork
            paint_radial_glow(
                &hero_painter,
                hero_rect.center(),
                hero_rect.width() * 0.78,
                glow1.gamma_multiply(bg_alpha * 0.25),
            );

            // Clipped Horizontal Carousel Stage (24px horizontal pad, 20px inter-card gap)
            let stride = hero_rect.width() + 20.0;
            let carousel_clip = if carousel_t < 1.0 {
                hero_rect.expand2(egui::vec2(24.0, 24.0))
            } else {
                overlay_rect
            };
            let carousel_painter = ui.painter().with_clip_rect(carousel_clip);

            let out_x = -state.slide_dir * stride * carousel_t;
            let out_scale = 1.0 - 0.06 * carousel_t;
            let out_cover_alpha = 1.0 - 0.55 * carousel_t;

            let in_x = state.slide_dir * stride * (1.0 - carousel_t);
            let in_scale = 0.94 + 0.06 * carousel_t;
            let in_cover_alpha = 0.45 + 0.55 * carousel_t;

            // Outgoing cover sliding out across carousel track
            if carousel_t < 1.0 {
                let prev_rect = Rect::from_center_size(
                    hero_rect.center() + egui::vec2(out_x, 0.0),
                    hero_rect.size() * out_scale,
                );
                if let Some(tex) = state.outgoing_cover.as_ref() {
                    let a = (out_cover_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
                    if a > 0 {
                        paint_rounded_image(
                            &carousel_painter,
                            prev_rect,
                            tex.id(),
                            hero_radius,
                            Color32::from_white_alpha(a),
                        );
                    }
                } else if let Some(prev) = state.prev_snapshot.as_ref() {
                    paint_track_cover_art(
                        &carousel_painter,
                        ctx,
                        prev_rect,
                        prev.cover_file.as_deref(),
                        &prev.art,
                        out_cover_alpha,
                        hero_radius,
                        covers,
                    );
                }
            }

            // Incoming / current track cover gliding in from +/-stride -> 0.0
            if let Some(track) = current {
                let cur_rect = Rect::from_center_size(
                    hero_rect.center() + egui::vec2(in_x, 0.0),
                    hero_rect.size() * in_scale,
                );
                if let Some(tex) = active_cover {
                    let a = (in_cover_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
                    if a > 0 {
                        paint_rounded_image(
                            &carousel_painter,
                            cur_rect,
                            tex.id(),
                            hero_radius,
                            Color32::from_white_alpha(a),
                        );
                    }
                } else {
                    paint_track_cover_art(
                        &carousel_painter,
                        ctx,
                        cur_rect,
                        track.cover_file.as_deref(),
                        &track.art,
                        in_cover_alpha,
                        hero_radius,
                        covers,
                    );
                }
            }

            let controls_rect = Rect::from_min_size(
                Pos2::new(target_art_rect.min.x, target_art_rect.max.y + 18.0 + controls_dy),
                egui::vec2(art_size, 210.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(controls_rect), |ui| {
                ui.set_opacity(controls_t);
                ui.allocate_ui_with_layout(
                    egui::vec2(art_size, 210.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                            if let Some(track) = current {
                                // Track Header + Translucent Circular Action Pills (Favorite + More)
                                ui.horizontal(|ui| {
                                    let (header_rect, _) = ui.allocate_exact_size(
                                        egui::vec2((art_size - 78.0).max(120.0), 44.0),
                                        Sense::hover(),
                                    );
                                    if carousel_t < 1.0 {
                                        if let Some(prev) = state.prev_snapshot.as_ref() {
                                            paint_track_header_text(
                                                ui.painter(),
                                                header_rect,
                                                &prev.title,
                                                &prev.artist,
                                                &prev.album,
                                                meta_out_alpha * controls_t,
                                            );
                                        }
                                    }
                                    paint_track_header_text(
                                        ui.painter(),
                                        header_rect,
                                        &track.title,
                                        &track.artist,
                                        &track.album,
                                        meta_in_alpha * controls_t,
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            if apple_more_pill_btn(ui) {
                                                action = Some(LyricsAction::ToggleQueue);
                                            }
                                            if apple_favorite_pill_btn(ui, state.favorite) {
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
                                if let Some(frac) = apple_pill_slider(
                                    ui,
                                    "lyrics_seek",
                                    art_size,
                                    progress,
                                    6.0,
                                    9.0,
                                    dur_ms > 0,
                                ) {
                                    action = Some(LyricsAction::SeekMs(
                                        (frac * dur_ms as f32).round() as u64,
                                    ));
                                }

                                // Elapsed — Compact Centered Lossless Pill — Remaining
                                let row_h = 22.0_f32;
                                let (meta_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(art_size, row_h),
                                    Sense::hover(),
                                );
                                let time_color = Color32::from_white_alpha(140);
                                let time_font = egui::FontId::proportional(11.5);
                                ui.painter().text(
                                    Pos2::new(meta_rect.left(), meta_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format_duration(pos_ms),
                                    time_font.clone(),
                                    time_color,
                                );
                                let rem = dur_ms.saturating_sub(pos_ms);
                                ui.painter().text(
                                    Pos2::new(meta_rect.right(), meta_rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    format!("-{}", format_duration(rem)),
                                    time_font,
                                    time_color,
                                );
                                let is_hires = snap.sample_rate.unwrap_or(44_100) > 48_000
                                    || snap.bit_depth.unwrap_or(16) > 16;
                                let badge_text = if is_hires {
                                    "Hi-Res Lossless"
                                } else {
                                    "Lossless"
                                };
                                paint_compact_lossless_pill(
                                    ui,
                                    meta_rect.center(),
                                    badge_text,
                                );

                                ui.add_space(14.0);
                                // Borderless Apple Music 5-Icon Transport Row on one horizontal centerline
                                let (row_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(art_size, 42.0),
                                    Sense::hover(),
                                );
                                let yc = row_rect.center().y;
                                let xc = row_rect.center().x;
                                let step = (art_size * 0.19).clamp(54.0, 76.0);
                                if apple_shuffle_btn(ui, Pos2::new(xc - step * 2.0, yc), shuffle) {
                                    action = Some(LyricsAction::ToggleShuffle);
                                }
                                if apple_skip_btn(ui, Pos2::new(xc - step, yc), false) {
                                    action = Some(LyricsAction::Prev);
                                }
                                if apple_play_pause_btn(ui, Pos2::new(xc, yc), snap.playing) {
                                    action = Some(LyricsAction::TogglePlay);
                                }
                                if apple_skip_btn(ui, Pos2::new(xc + step, yc), true) {
                                    action = Some(LyricsAction::Next);
                                }
                                if apple_repeat_btn(ui, Pos2::new(xc + step * 2.0, yc), repeat) {
                                    action = Some(LyricsAction::CycleRepeat);
                                }

                                ui.add_space(14.0);
                                let vol_row_resp = ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if snap.bit_perfect {
                                        let dim_col = Color32::from_rgba_unmultiplied(255, 255, 255, 89);
                                        let (spk_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(18.0, 16.0),
                                            Sense::hover(),
                                        );
                                        paint_dimmed_speaker(ui.painter(), spk_rect.center(), dim_col);
                                        let (lock_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(10.0, 14.0),
                                            Sense::hover(),
                                        );
                                        paint_tiny_lock_glyph(ui.painter(), lock_rect.center(), dim_col);
                                        let vol_w = (art_size - 82.0).max(70.0);
                                        apple_pill_slider(
                                            ui,
                                            "lyrics_vol",
                                            vol_w,
                                            1.0,
                                            6.0,
                                            6.0,
                                            false,
                                        );
                                    } else {
                                        if apple_speaker_btn(ui, false) {
                                            action = Some(LyricsAction::SetVolume(0.0));
                                        }
                                        let vol_w = (art_size - 62.0).max(80.0);
                                        if let Some(v) = apple_pill_slider(
                                            ui,
                                            "lyrics_vol",
                                            vol_w,
                                            snap.volume,
                                            6.0,
                                            8.0,
                                            true,
                                        ) {
                                            action = Some(LyricsAction::SetVolume(v));
                                        }
                                        if apple_speaker_btn(ui, true) {
                                            action = Some(LyricsAction::SetVolume(1.0));
                                        }
                                    }
                                });
                                if snap.bit_perfect {
                                    vol_row_resp.response.on_hover_text("Bit-Perfect");
                                }
                            }
                        },
                    );
            });

            // Right Column: Smooth Apple Music / Figcraft Teleprompter (staggered cascade)
            let stage_rect = right_rect
                .shrink2(egui::vec2(24.0, 12.0))
                .translate(egui::vec2(lyrics_dx, lyrics_dy));

            let has_synced = state
                .cached_lyrics
                .as_ref()
                .is_some_and(|l| l.sync != LyricSync::None);

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(stage_rect), |ui| {
                ui.set_opacity(lyrics_t);
                // Expand left clip boundary slightly so scaled 34px active text and its
                // soft outer glow never touch or get sliced by the clip edge.
                ui.set_clip_rect(Rect::from_min_max(
                    Pos2::new(stage_rect.min.x - 12.0, stage_rect.min.y),
                    stage_rect.max,
                ));

                if let Some(lyrics) = state.cached_lyrics.as_ref() {
                    let effective_pos_ms =
                        (snap.position_ms as i64 + state.sync_offset_ms).max(0) as u64;
                    let (seek_ms, animating) = state.teleprompter.show(
                        ui,
                        stage_rect,
                        lyrics,
                        state.cached_key,
                        effective_pos_ms,
                        snap.playing,
                    );
                    if let Some(ms) = seek_ms {
                        action = Some(LyricsAction::SeekMs(ms));
                    }
                    if animating {
                        ctx.request_repaint();
                    } else if snap.playing {
                        ctx.request_repaint_after(std::time::Duration::from_millis(33));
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
                            let codec_label = if !snap.codec_name.is_empty() {
                                snap.codec_name.clone()
                            } else {
                                format_codec_badge(&track.codec)
                            };
                            let spec_str = if snap.bit_perfect {
                                if snap.bitrate_kbps > 0 {
                                    format!(
                                        "BIT-PERFECT · {} · {} kbps · {}-bit / {:.1}kHz · {}",
                                        codec_label,
                                        snap.bitrate_kbps,
                                        snap.bit_depth.unwrap_or(24),
                                        snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0,
                                        lyrics_kind
                                    )
                                } else {
                                    format!(
                                        "BIT-PERFECT · {} · {}-bit / {:.1}kHz · {}",
                                        codec_label,
                                        snap.bit_depth.unwrap_or(24),
                                        snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0,
                                        lyrics_kind
                                    )
                                }
                            } else if snap.bitrate_kbps > 0 {
                                format!(
                                    "{} · {} kbps · {}",
                                    codec_label, snap.bitrate_kbps, lyrics_kind
                                )
                            } else {
                                format!("{} · {}", codec_label, lyrics_kind)
                            };
                            ui.label(
                                RichText::new(spec_str)
                                    .size(theme::TEXT_META)
                                    .color(if snap.bit_perfect {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 89)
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

    let elapsed_ms = frame_start.elapsed().as_secs_f64() * 1000.0;
    if elapsed_ms > 8.0 {
        eprintln!("[LyricsView] slow frame: {elapsed_ms:.2} ms");
    }

    action
}

fn paint_color_wash_backdrop(
    painter: &egui::Painter,
    rect: Rect,
    primary: Color32,
    secondary: Color32,
    anim: f32,
) {
    let tone = |c: Color32, mul: f32, lift: f32| -> Color32 {
        let a = (anim * 255.0).round() as u8;
        let r = ((c.r() as f32 * mul) + lift).clamp(8.0, 220.0).round() as u8;
        let g = ((c.g() as f32 * mul) + lift).clamp(6.0, 220.0).round() as u8;
        let b = ((c.b() as f32 * mul) + lift).clamp(10.0, 220.0).round() as u8;
        Color32::from_rgba_unmultiplied(r, g, b, a)
    };

    painter.rect_filled(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(18, 18, 22, (anim * 255.0).round() as u8),
    );

    // Smooth 4-corner full-bleed linear/bilinear wash derived from the cover's palette.
    let mut bg_mesh = Mesh::default();
    let tl = tone(primary, 0.38, 10.0);
    let tr = tone(secondary, 0.30, 8.0);
    let br = tone(secondary, 0.22, 6.0);
    let bl = tone(primary, 0.26, 8.0);
    bg_mesh.vertices.push(Vertex { pos: rect.left_top(), uv: Pos2::ZERO, color: tl });
    bg_mesh.vertices.push(Vertex { pos: rect.right_top(), uv: Pos2::ZERO, color: tr });
    bg_mesh.vertices.push(Vertex { pos: rect.right_bottom(), uv: Pos2::ZERO, color: br });
    bg_mesh.vertices.push(Vertex { pos: rect.left_bottom(), uv: Pos2::ZERO, color: bl });
    bg_mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(bg_mesh);

    // Wide radial color blooms so the entire screen immerses in the album palette.
    let w = rect.width();
    let h = rect.height();
    paint_radial_glow(
        painter,
        Pos2::new(rect.min.x + w * 0.22, rect.min.y + h * 0.32),
        w.max(h) * 0.65,
        primary.gamma_multiply(anim * 0.34),
    );
    paint_radial_glow(
        painter,
        Pos2::new(rect.min.x + w * 0.72, rect.min.y + h * 0.28),
        w.max(h) * 0.60,
        secondary.gamma_multiply(anim * 0.28),
    );
    paint_radial_glow(
        painter,
        Pos2::new(rect.min.x + w * 0.55, rect.min.y + h * 0.85),
        w.max(h) * 0.58,
        primary.gamma_multiply(anim * 0.22),
    );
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

fn apple_favorite_pill_btn(ui: &mut egui::Ui, favorited: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let bg_a = if resp.hovered() { 51 } else { 31 }; // 0.20 vs 0.12
    ui.painter()
        .circle_filled(rect.center(), 16.0, Color32::from_white_alpha(bg_a));
    let c = rect.center();
    let color = if favorited {
        Color32::from_rgb(0xFF, 0x37, 0x5F)
    } else {
        Color32::from_white_alpha(215)
    };
    // Crisp heart vector (two lobes + bottom point)
    let r = 3.2_f32;
    let l_c = Pos2::new(c.x - 2.7, c.y - 1.6);
    let r_c = Pos2::new(c.x + 2.7, c.y - 1.6);
    if favorited {
        ui.painter().circle_filled(l_c, r, color);
        ui.painter().circle_filled(r_c, r, color);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(c.x - 5.7, c.y - 0.8),
                Pos2::new(c.x + 5.7, c.y - 0.8),
                Pos2::new(c.x, c.y + 6.0),
            ],
            color,
            Stroke::NONE,
        ));
    } else {
        let s = Stroke::new(1.5_f32, color);
        let pts = vec![
            Pos2::new(c.x, c.y - 1.8),
            Pos2::new(c.x - 2.4, c.y - 4.4),
            Pos2::new(c.x - 5.6, c.y - 2.2),
            Pos2::new(c.x - 5.2, c.y + 1.0),
            Pos2::new(c.x, c.y + 5.6),
            Pos2::new(c.x + 5.2, c.y + 1.0),
            Pos2::new(c.x + 5.6, c.y - 2.2),
            Pos2::new(c.x + 2.4, c.y - 4.4),
            Pos2::new(c.x, c.y - 1.8),
        ];
        ui.painter().add(egui::Shape::line(pts, s));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn apple_more_pill_btn(ui: &mut egui::Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let bg_a = if resp.hovered() { 51 } else { 31 };
    ui.painter()
        .circle_filled(rect.center(), 16.0, Color32::from_white_alpha(bg_a));
    let c = rect.center();
    let dot_color = Color32::from_white_alpha(225);
    for dx in [-4.8_f32, 0.0, 4.8] {
        ui.painter()
            .circle_filled(Pos2::new(c.x + dx, c.y), 1.5, dot_color);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn apple_pill_slider(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    value: f32,
    base_h: f32,
    hover_h: f32,
    enabled: bool,
) -> Option<f32> {
    let value = value.clamp(0.0, 1.0);
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (hit_rect, resp) = ui.allocate_exact_size(egui::vec2(width.max(24.0), 16.0), sense);
    let active = enabled && (resp.hovered() || resp.dragged());
    let anim_t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with(id_salt), active, 0.14);
    let bar_h = base_h + (hover_h - base_h) * anim_t;

    let track_rect = Rect::from_center_size(
        hit_rect.center(),
        egui::vec2(hit_rect.width(), bar_h),
    );
    let rounding = bar_h * 0.5;
    // rgba(255, 255, 255, 0.22)
    let bg = Color32::from_white_alpha(if enabled { 56 } else { 24 });
    ui.painter().rect_filled(track_rect, rounding, bg);

    if value > 0.002 {
        let fill_w = (track_rect.width() * value).max(bar_h);
        let fill_rect = Rect::from_min_size(
            track_rect.min,
            egui::vec2(fill_w.min(track_rect.width()), track_h_clamp(bar_h)),
        );
        let fill_a = if resp.dragged() { 255 } else { 217 }; // 1.0 while dragging, 0.85 idle
        ui.painter().rect_filled(
            fill_rect,
            rounding,
            if enabled {
                Color32::from_white_alpha(fill_a)
            } else {
                Color32::from_white_alpha(89)
            },
        );
    }

    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(Pos2 { x, .. }) = resp.interact_pointer_pos() {
            let next = ((x - track_rect.min.x) / track_rect.width().max(1.0)).clamp(0.0, 1.0);
            return Some(next);
        }
    }
    None
}

fn track_h_clamp(h: f32) -> f32 {
    h.max(1.0)
}

fn paint_compact_lossless_pill(ui: &mut egui::Ui, center: Pos2, label: &str) {
    let font = egui::FontId::proportional(10.5);
    let galley = ui
        .ctx()
        .fonts(|f| f.layout_no_wrap(label.to_string(), font, Color32::from_white_alpha(215)));
    let wave_w = 14.0_f32;
    let gap = 5.0_f32;
    let pad_x = 10.0_f32;
    let pad_y = 3.0_f32;
    let pill_w = pad_x * 2.0 + wave_w + gap + galley.size().x;
    let pill_h = (galley.size().y + pad_y * 2.0).max(18.0);
    let pill_rect = Rect::from_center_size(center, egui::vec2(pill_w, pill_h));

    ui.painter()
        .rect_filled(pill_rect, 6.0, Color32::from_white_alpha(31)); // 0.12

    // Tiny Apple Lossless waveform glyph (5 bars)
    let wx0 = pill_rect.left() + pad_x;
    let wy = pill_rect.center().y;
    let wave_color = Color32::from_white_alpha(200);
    for (idx, h) in [4.0_f32, 8.0, 11.0, 8.0, 4.0].iter().enumerate() {
        let bx = wx0 + idx as f32 * 2.8;
        let bar = Rect::from_center_size(Pos2::new(bx, wy), egui::vec2(1.5, *h));
        ui.painter().rect_filled(bar, 0.75, wave_color);
    }

    let text_pos = Pos2::new(
        wx0 + wave_w + gap,
        pill_rect.center().y - galley.size().y * 0.5,
    );
    ui.painter()
        .galley(text_pos, galley, Color32::from_white_alpha(215));
}

fn apple_play_pause_btn(ui: &mut egui::Ui, center: Pos2, playing: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(44.0, 44.0));
    let resp = ui.interact(rect, ui.id().with("apple_play_pause"), Sense::click());
    let scale = if resp.is_pointer_button_down_on() {
        0.92_f32
    } else if resp.hovered() {
        1.04_f32
    } else {
        1.0_f32
    };
    let color = Color32::WHITE;
    if playing {
        let bar_w = 7.0 * scale;
        let bar_h = 26.0 * scale;
        let gap = 6.5 * scale;
        let left_bar = Rect::from_center_size(
            Pos2::new(center.x - (bar_w + gap) * 0.5, center.y),
            egui::vec2(bar_w, bar_h),
        );
        let right_bar = Rect::from_center_size(
            Pos2::new(center.x + (bar_w + gap) * 0.5, center.y),
            egui::vec2(bar_w, bar_h),
        );
        ui.painter().rect_filled(left_bar, 2.2 * scale, color);
        ui.painter().rect_filled(right_bar, 2.2 * scale, color);
    } else {
        let pts = vec![
            Pos2::new(center.x - 9.0 * scale, center.y - 14.0 * scale),
            Pos2::new(center.x + 14.0 * scale, center.y),
            Pos2::new(center.x - 9.0 * scale, center.y + 14.0 * scale),
        ];
        ui.painter()
            .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn apple_skip_btn(ui: &mut egui::Ui, center: Pos2, is_next: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(34.0, 34.0));
    let resp = ui.interact(
        rect,
        ui.id().with(("apple_skip", is_next)),
        Sense::click(),
    );
    let scale = if resp.is_pointer_button_down_on() {
        0.92_f32
    } else {
        1.0_f32
    };
    let color = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(217) // 0.85
    };
    let dir = if is_next { 1.0_f32 } else { -1.0_f32 };
    let round_stroke = Stroke::new(2.0 * scale, color);

    let tri1 = vec![
        Pos2::new(center.x - 11.0 * dir * scale, center.y - 7.5 * scale),
        Pos2::new(center.x - 0.5 * dir * scale, center.y),
        Pos2::new(center.x - 11.0 * dir * scale, center.y + 7.5 * scale),
    ];
    let tri2 = vec![
        Pos2::new(center.x - 1.0 * dir * scale, center.y - 7.5 * scale),
        Pos2::new(center.x + 9.5 * dir * scale, center.y),
        Pos2::new(center.x - 1.0 * dir * scale, center.y + 7.5 * scale),
    ];
    ui.painter()
        .add(egui::Shape::convex_polygon(tri1, color, round_stroke));
    ui.painter()
        .add(egui::Shape::convex_polygon(tri2, color, round_stroke));

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn apple_shuffle_btn(ui: &mut egui::Ui, center: Pos2, active: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("apple_shuffle"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(24.0, 24.0)),
            6.0,
            Color32::from_white_alpha(41), // 0.16
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(140) // 0.55
    };
    let s = Stroke::new(1.7_f32, color);
    // Two crossing paths
    ui.painter().line_segment(
        [
            Pos2::new(center.x - 7.5, center.y + 4.5),
            Pos2::new(center.x - 2.0, center.y + 4.5),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x - 2.0, center.y + 4.5),
            Pos2::new(center.x + 2.5, center.y - 4.5),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x + 2.5, center.y - 4.5),
            Pos2::new(center.x + 7.5, center.y - 4.5),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x - 7.5, center.y - 4.5),
            Pos2::new(center.x - 2.0, center.y - 4.5),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x - 2.0, center.y - 4.5),
            Pos2::new(center.x + 2.5, center.y + 4.5),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x + 2.5, center.y + 4.5),
            Pos2::new(center.x + 7.5, center.y + 4.5),
        ],
        s,
    );
    // Arrowheads
    for ay in [center.y - 4.5, center.y + 4.5] {
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(center.x + 5.2, ay - 2.6),
                Pos2::new(center.x + 8.6, ay),
                Pos2::new(center.x + 5.2, ay + 2.6),
            ],
            color,
            Stroke::NONE,
        ));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn apple_repeat_btn(ui: &mut egui::Ui, center: Pos2, repeat: &str) -> bool {
    let active = repeat != "off";
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("apple_repeat"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(24.0, 24.0)),
            6.0,
            Color32::from_white_alpha(41),
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(140)
    };
    let s = Stroke::new(1.7_f32, color);
    // Top bar + right turn + bottom bar + left turn with directional arrowheads
    let w = 7.0_f32;
    let h = 4.5_f32;
    ui.painter().line_segment(
        [
            Pos2::new(center.x - w, center.y - h + 2.0),
            Pos2::new(center.x - w, center.y - h),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x - w, center.y - h),
            Pos2::new(center.x + w - 1.5, center.y - h),
        ],
        s,
    );
    // Top-right arrowhead pointing right
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x + w - 3.5, center.y - h - 2.6),
            Pos2::new(center.x + w + 0.5, center.y - h),
            Pos2::new(center.x + w - 3.5, center.y - h + 2.6),
        ],
        color,
        Stroke::NONE,
    ));
    ui.painter().line_segment(
        [
            Pos2::new(center.x + w, center.y + h - 2.0),
            Pos2::new(center.x + w, center.y + h),
        ],
        s,
    );
    ui.painter().line_segment(
        [
            Pos2::new(center.x + w, center.y + h),
            Pos2::new(center.x - w + 1.5, center.y + h),
        ],
        s,
    );
    // Bottom-left arrowhead pointing left
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - w + 3.5, center.y + h - 2.6),
            Pos2::new(center.x - w - 0.5, center.y + h),
            Pos2::new(center.x - w + 3.5, center.y + h + 2.6),
        ],
        color,
        Stroke::NONE,
    ));
    if repeat == "one" {
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            "1",
            egui::FontId::proportional(8.5),
            color,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn paint_dimmed_speaker(painter: &egui::Painter, c: Pos2, color: Color32) {
    let body = Rect::from_center_size(Pos2::new(c.x - 4.0, c.y), egui::vec2(3.0, 4.8));
    painter.rect_filled(body, 0.8, color);
    let cone = vec![
        Pos2::new(c.x - 2.6, c.y - 2.4),
        Pos2::new(c.x + 1.4, c.y - 5.0),
        Pos2::new(c.x + 1.4, c.y + 5.0),
        Pos2::new(c.x - 2.6, c.y + 2.4),
    ];
    painter.add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));
}

fn paint_tiny_lock_glyph(painter: &egui::Painter, c: Pos2, color: Color32) {
    let body = Rect::from_center_size(Pos2::new(c.x, c.y + 2.0), egui::vec2(7.0, 5.2));
    painter.rect_filled(body, 1.2, color);
    let shackle = Rect::from_center_size(Pos2::new(c.x, c.y - 1.6), egui::vec2(4.4, 4.0));
    painter.rect_stroke(
        shackle,
        CornerRadius::same(2),
        Stroke::new(1.2_f32, color),
        egui::StrokeKind::Middle,
    );
}

fn apple_speaker_btn(ui: &mut egui::Ui, high: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(20.0, 16.0), Sense::click());
    let c = rect.center();
    let color = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(166) // 0.65
    };

    // Speaker body + cone
    let body = Rect::from_center_size(Pos2::new(c.x - 5.0, c.y), egui::vec2(3.2, 5.2));
    ui.painter().rect_filled(body, 0.8, color);
    let cone = vec![
        Pos2::new(c.x - 3.6, c.y - 2.6),
        Pos2::new(c.x + 0.6, c.y - 5.6),
        Pos2::new(c.x + 0.6, c.y + 5.6),
        Pos2::new(c.x - 3.6, c.y + 2.6),
    ];
    ui.painter()
        .add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));

    // Curved sound arcs (1 for low, 3 concentric for high)
    let draw_arc = |dx: f32, half_h: f32| {
        let pts = vec![
            Pos2::new(c.x + dx - 0.8, c.y - half_h),
            Pos2::new(c.x + dx + 0.8, c.y - half_h * 0.45),
            Pos2::new(c.x + dx + 0.8, c.y + half_h * 0.45),
            Pos2::new(c.x + dx - 0.8, c.y + half_h),
        ];
        ui.painter()
            .add(egui::Shape::line(pts, Stroke::new(1.3_f32, color)));
    };
    draw_arc(3.0, 2.6);
    if high {
        draw_arc(5.2, 4.4);
        draw_arc(7.4, 6.2);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

// =============================================================================
// Apple Music / Figcraft Teleprompter Renderer
// =============================================================================

const LEFT_PAD: f32 = 18.0;
const RIGHT_PAD: f32 = 32.0;
const LYRIC_FONT_SIZE: f32 = 32.0;
const BLUR_RADIUS_PX: f32 = 1.3;
const INACTIVE_ALPHA: f32 = 0.36;
const ANCHOR_RATIO: f32 = 0.50;

#[derive(Default)]
struct TeleprompterState {
    layout_key: u64,
    ppp: f32,
    lines: Vec<TeleprompterLine>,
    atlas_alpha: Option<AtlasCoverage>,
    content_height: f32,
    current_scroll_y: f32,
    target_scroll_y: f32,
    scroll_initialized: bool,
    user_scroll_until: f64,
    shaped_cache: ShapedTextCache,
}

struct TeleprompterLine {
    start_ms: u64,
    y_offset: f32,
    height: f32,
    text: String,
    needs_shaping: bool,
    galley: Arc<Galley>,
    shaped: Option<ShapedLineTex>,
    blur_tex: Option<(TextureHandle, Rect)>,
}

struct AtlasCoverage {
    size: [usize; 2],
    alpha: Vec<u8>,
}

impl TeleprompterState {
    fn reset(&mut self) {
        self.layout_key = 0;
        self.lines.clear();
        self.content_height = 0.0;
        self.current_scroll_y = 0.0;
        self.target_scroll_y = 0.0;
        self.scroll_initialized = false;
        self.user_scroll_until = 0.0;
    }

    fn release_textures(&mut self) {
        for line in &mut self.lines {
            line.blur_tex = None;
            line.shaped = None;
        }
        self.atlas_alpha = None;
        self.shaped_cache.release_textures();
    }

    fn ensure_layout(
        &mut self,
        ctx: &egui::Context,
        lyrics: &Lyrics,
        track_key: u64,
        wrap_width: f32,
        view_h: f32,
        ppp: f32,
    ) {
        let target_pitch = view_h / 9.5;
        let single_line_h = LYRIC_FONT_SIZE * 1.25;
        let line_spacing = (target_pitch - single_line_h).max(26.0);
        let key = {
            let mut h = DefaultHasher::new();
            track_key.hash(&mut h);
            wrap_width.round().to_bits().hash(&mut h);
            line_spacing.round().to_bits().hash(&mut h);
            ppp.to_bits().hash(&mut h);
            lyrics.lines.len().hash(&mut h);
            h.finish()
        };
        if self.layout_key == key && self.lines.len() == lyrics.lines.len() {
            return;
        }
        self.release_textures();

        let font = lyric_theme::lyric_font_for("sfpro", Weight::Bold, LYRIC_FONT_SIZE, "");

        let mut built = Vec::with_capacity(lyrics.lines.len());
        let mut y_offset = 0.0_f32;
        for line in &lyrics.lines {
            let text = if line.text.trim().is_empty() {
                " ".to_string()
            } else {
                line.text.clone()
            };
            let start_ms = line.start.max(0) as u64;
            let needs_shaping = needs_complex_shaping(&text);
            let galley =
                ctx.fonts(|fv| fv.layout(text.clone(), font.clone(), Color32::WHITE, wrap_width));
            let height = galley.size().y.max(single_line_h);
            built.push(TeleprompterLine {
                start_ms,
                y_offset,
                height,
                text,
                needs_shaping,
                galley,
                shaped: None,
                blur_tex: None,
            });
            y_offset += height + line_spacing;
        }

        self.lines = built;
        self.ppp = ppp;
        self.content_height = (y_offset - line_spacing).max(0.0);
        self.layout_key = key;
        self.scroll_initialized = false;

        self.refresh_atlas(ctx);
        for i in 0..self.lines.len().min(4) {
            self.ensure_blur_tex(ctx, i);
        }
    }

    fn ensure_shaped_budget(
        &mut self,
        ctx: &egui::Context,
        active_idx: usize,
        wrap_width: f32,
        view_h: f32,
        ppp: f32,
        max_per_frame: usize,
    ) -> bool {
        let n = self.lines.len();
        if n == 0 {
            return false;
        }
        let target_pitch = view_h / 9.5;
        let single_line_h = LYRIC_FONT_SIZE * 1.25;
        let line_spacing = (target_pitch - single_line_h).max(26.0);

        let mut order = Vec::with_capacity(n);
        let center = active_idx.min(n - 1);
        order.push(center);
        for d in 1..n {
            if center + d < n {
                order.push(center + d);
            }
            if let Some(prev) = center.checked_sub(d) {
                order.push(prev);
            }
        }

        let mut budget = max_per_frame;
        let mut pending = false;
        let mut height_changed = false;

        for idx in order {
            let line = &mut self.lines[idx];
            if !line.needs_shaping || line.shaped.is_some() {
                continue;
            }
            if budget == 0 {
                pending = true;
                break;
            }
            budget -= 1;
            if let Some(sh) = self.shaped_cache.get_or_shape_line(
                ctx,
                &line.text,
                LYRIC_FONT_SIZE,
                wrap_width,
                ppp,
                BLUR_RADIUS_PX,
            ) {
                let new_h = sh.logical_size.y.max(single_line_h);
                if (new_h - line.height).abs() > 0.5 {
                    line.height = new_h;
                    height_changed = true;
                }
                line.blur_tex = sh.blur_tex.clone();
                line.shaped = Some(sh);
            }
        }

        if height_changed {
            let mut y = 0.0_f32;
            for line in &mut self.lines {
                line.y_offset = y;
                y += line.height + line_spacing;
            }
            self.content_height = (y - line_spacing).max(0.0);
        }

        if pending {
            ctx.request_repaint();
        }
        pending
    }

    fn refresh_atlas(&mut self, ctx: &egui::Context) {
        let img = ctx.fonts(|f| f.image());
        self.atlas_alpha = Some(AtlasCoverage {
            size: img.size,
            alpha: img
                .pixels
                .iter()
                .map(|p| (p.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect(),
        });
    }

    fn ensure_blur_tex(&mut self, ctx: &egui::Context, idx: usize) {
        if self.lines[idx].blur_tex.is_some() || self.lines[idx].shaped.is_some() {
            return;
        }
        if self.atlas_alpha.is_none() {
            self.refresh_atlas(ctx);
        }
        let Some(atlas) = self.atlas_alpha.as_ref() else {
            return;
        };
        let galley = &self.lines[idx].galley;
        if let Some((img, rect)) = rasterize_galley_blur(atlas, galley, BLUR_RADIUS_PX, self.ppp) {
            let tex = ctx.load_texture(format!("tp-blur-{idx}"), img, TextureOptions::LINEAR);
            self.lines[idx].blur_tex = Some((tex, rect));
        }
    }

    fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        lyrics: &Lyrics,
        track_key: u64,
        pos_ms: u64,
        _playing: bool,
    ) -> (Option<u64>, bool) {
        let ctx = ui.ctx().clone();
        let wrap_width = (rect.width() - LEFT_PAD - RIGHT_PAD).max(140.0);
        let view_h = rect.height();
        let ppp = ctx.pixels_per_point();
        self.ensure_layout(&ctx, lyrics, track_key, wrap_width, view_h, ppp);

        if self.lines.is_empty() {
            return (None, false);
        }

        let is_synced = lyrics.sync != LyricSync::None;
        let active_index = if is_synced {
            self.lines.iter().rposition(|l| l.start_ms <= pos_ms)
        } else {
            None
        };
        let shaping_pending = self.ensure_shaped_budget(
            &ctx,
            active_index.unwrap_or(0),
            wrap_width,
            view_h,
            ppp,
            4,
        );

        let dt = ctx.input(|i| i.unstable_dt).clamp(0.001, 0.05);
        let now = ctx.input(|i| i.time);
        let mut animating = shaping_pending;

        let half_height = view_h * 0.5;
        let min_wheel_scroll = -half_height;
        let max_wheel_scroll = (self.content_height - half_height).max(0.0);

        let hovered = ui.rect_contains_pointer(rect);
        let wheel = if hovered {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        if wheel.abs() > 0.01 {
            self.current_scroll_y =
                (self.current_scroll_y - wheel).clamp(min_wheel_scroll, max_wheel_scroll);
            self.target_scroll_y = self.current_scroll_y;
            self.user_scroll_until = now + 2.5;
        }
        let user_scrolling = now < self.user_scroll_until;

        if !user_scrolling {
            let anchor_y = view_h * ANCHOR_RATIO;
            let anchor_idx = active_index.unwrap_or(0);
            let line = &self.lines[anchor_idx];
            let anchor_center = line.y_offset + line.height * 0.5;
            self.target_scroll_y = anchor_center - anchor_y;
        }

        if !self.scroll_initialized {
            self.current_scroll_y = self.target_scroll_y;
            self.scroll_initialized = true;
        } else if !user_scrolling {
            let delta = self.target_scroll_y - self.current_scroll_y;
            if delta.abs() <= 0.1 {
                self.current_scroll_y = self.target_scroll_y;
            } else {
                self.current_scroll_y += delta * (1.0 - (-10.0 * dt).exp());
                animating = true;
            }
        }

        let painter = ui.painter_at(rect);
        let first_shape = ctx.graphics(|g| {
            g.get(painter.layer_id())
                .map_or(ShapeIdx(0), |l| l.next_idx())
        });
        let x0 = rect.min.x + LEFT_PAD;
        let mut seek_ms = None;

        for i in 0..self.lines.len() {
            let y_top = rect.min.y + self.lines[i].y_offset - self.current_scroll_y;
            let line_h = self.lines[i].height;
            if y_top > rect.max.y + 40.0 || y_top + line_h < rect.min.y - 40.0 {
                continue;
            }

            // Visibility window: |index - active_index| <= 5 (~9-10 lines per page).
            let window_k = if !user_scrolling {
                if let Some(a) = active_index {
                    let dist = i.abs_diff(a);
                    if dist >= 6 {
                        0.0
                    } else if dist == 5 {
                        0.65
                    } else {
                        1.0
                    }
                } else {
                    1.0
                }
            } else {
                1.0
            };
            if window_k <= 0.001 {
                continue;
            }

            let is_active = active_index == Some(i);
            if !is_active {
                self.ensure_blur_tex(&ctx, i);
            }

            let line = &self.lines[i];
            let origin = Pos2::new(x0, y_top);

            if is_active {
                // Active line: whole line uniformly crisp #FFFFFF (100% opacity, 32px Bold)
                if let Some(shaped) = &line.shaped {
                    painter.image(
                        shaped.crisp_tex.id(),
                        Rect::from_min_size(origin, shaped.logical_size),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    painter.galley_with_override_text_color(
                        origin,
                        line.galley.clone(),
                        Color32::WHITE,
                    );
                }
            } else if let Some((tex, b_rect)) = &line.blur_tex {
                // Previous & upcoming lines: light 1.3px Gaussian-blurred TextureHandle
                let tex_rect = b_rect.translate(origin.to_vec2());
                let a = (INACTIVE_ALPHA * window_k * 255.0).round() as u8;
                painter.image(
                    tex.id(),
                    tex_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_white_alpha(a),
                );
            }

            let hit = Rect::from_min_size(Pos2::new(x0, y_top), Vec2::new(wrap_width, line_h))
                .intersect(rect);
            if hit.is_positive() {
                let resp = ui.interact(
                    hit,
                    ui.id().with(("tp-line", track_key, i)),
                    Sense::click(),
                );
                if resp.clicked() && is_synced {
                    seek_ms = Some(line.start_ms);
                }
                if resp.hovered() && is_synced {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }

        // Smoothly taper non-active lines toward 0.10 near the top and bottom edges
        apply_vertical_edge_fade(&ctx, painter.layer_id(), first_shape, rect, (view_h * 0.14).max(40.0));

        (seek_ms, animating)
    }
}

fn rasterize_galley_blur(
    atlas: &AtlasCoverage,
    galley: &Galley,
    blur_radius: f32,
    ppp: f32,
) -> Option<(ColorImage, Rect)> {
    let mut quads = Vec::new();
    let aw = atlas.size[0] as f32;
    let ah = atlas.size[1] as f32;
    if aw <= 0.0 || ah <= 0.0 {
        return None;
    }
    for row in &galley.rows {
        for gl in &row.glyphs {
            let uv = gl.uv_rect;
            if uv.is_nothing() {
                continue;
            }
            let r = Rect::from_min_size(gl.pos + uv.offset, uv.size);
            let uv_rect = Rect::from_min_max(
                Pos2::new(uv.min[0] as f32 / aw, uv.min[1] as f32 / ah),
                Pos2::new(uv.max[0] as f32 / aw, uv.max[1] as f32 / ah),
            );
            quads.push((r, uv_rect));
        }
    }
    if quads.is_empty() {
        return None;
    }
    let bounds = quads.iter().fold(Rect::NOTHING, |acc, (r, _)| acc.union(*r));
    let sigma = (blur_radius * ppp).max(0.5);
    let pad = (sigma * 2.5).ceil() / ppp;
    let origin = bounds.min - Vec2::splat(pad);
    let total = bounds.size() + Vec2::splat(pad * 2.0);
    let w = (total.x * ppp).ceil().max(1.0) as usize;
    let h = (total.y * ppp).ceil().max(1.0) as usize;
    if w > 4096 || h > 2048 {
        return None;
    }

    let mut buf = vec![0.0f32; w * h];
    for (r, uv) in &quads {
        let x0 = (((r.left() - origin.x) * ppp).floor() as isize).max(0) as usize;
        let y0 = (((r.top() - origin.y) * ppp).floor() as isize).max(0) as usize;
        let x1 = (((r.right() - origin.x) * ppp).ceil() as usize).min(w);
        let y1 = (((r.bottom() - origin.y) * ppp).ceil() as usize).min(h);
        let rw = (r.width() * ppp).max(1e-4);
        let rh = (r.height() * ppp).max(1e-4);
        for y in y0..y1 {
            let ty = ((y as f32 + 0.5) - (r.top() - origin.y) * ppp) / rh;
            let ay = ((uv.top() + ty * uv.height()) * ah).clamp(0.0, ah - 1.0) as usize;
            for x in x0..x1 {
                let tx = ((x as f32 + 0.5) - (r.left() - origin.x) * ppp) / rw;
                let ax = ((uv.left() + tx * uv.width()) * aw).clamp(0.0, aw - 1.0) as usize;
                let cov = atlas.alpha[ay * atlas.size[0] + ax] as f32 / 255.0;
                let d = &mut buf[y * w + x];
                *d = (*d + cov - *d * cov).min(1.0);
            }
        }
    }

    let rad = (sigma * 2.5).ceil() as usize;
    let mut kernel: Vec<f32> = (0..=2 * rad)
        .map(|i| {
            let d = i as f32 - rad as f32;
            (-(d * d) / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    let ksum: f32 = kernel.iter().sum();
    for k in &mut kernel {
        *k /= ksum;
    }
    let mut tmp = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut sum = 0.0;
            for (k_i, &kv) in kernel.iter().enumerate() {
                let sx =
                    (x as isize + k_i as isize - rad as isize).clamp(0, w as isize - 1) as usize;
                sum += buf[row + sx] * kv;
            }
            tmp[row + x] = sum;
        }
    }
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut sum = 0.0;
            for (k_i, &kv) in kernel.iter().enumerate() {
                let sy =
                    (y as isize + k_i as isize - rad as isize).clamp(0, h as isize - 1) as usize;
                sum += tmp[sy * w + x] * kv;
            }
            buf[row + x] = sum;
        }
    }

    let pixels = buf
        .iter()
        .map(|v| Color32::from_white_alpha((v.clamp(0.0, 1.0) * 255.0).round() as u8))
        .collect();
    let img = ColorImage { size: [w, h], pixels };
    Some((img, Rect::from_min_size(origin, Vec2::new(w as f32, h as f32) / ppp)))
}

fn apply_vertical_edge_fade(
    ctx: &egui::Context,
    layer: egui::LayerId,
    from: ShapeIdx,
    rect: Rect,
    zone: f32,
) {
    let fade_at = |y: f32| -> f32 {
        let top_k = ((y - rect.top()) / zone).clamp(0.0, 1.0);
        let bot_k = ((rect.bottom() - y) / zone).clamp(0.0, 1.0);
        let k = top_k.min(bot_k);
        k * k * (3.0 - 2.0 * k)
    };
    fn fade_shape(shape: &mut egui::Shape, fade_at: &impl Fn(f32) -> f32) {
        match shape {
            egui::Shape::Mesh(mesh) => {
                for v in &mut Arc::make_mut(mesh).vertices {
                    let k = fade_at(v.pos.y);
                    if k < 0.999 {
                        v.color = v.color.gamma_multiply(k);
                    }
                }
            }
            egui::Shape::Text(ts) => {
                let k = fade_at(ts.pos.y + ts.galley.size().y * 0.5);
                if k < 0.999 {
                    ts.override_text_color =
                        ts.override_text_color.map(|c| c.gamma_multiply(k));
                }
            }
            egui::Shape::Vec(list) => {
                for s in list {
                    fade_shape(s, fade_at);
                }
            }
            _ => {}
        }
    }
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        for idx in from.0..list.next_idx().0 {
            list.mutate_shape(ShapeIdx(idx), |clipped| fade_shape(&mut clipped.shape, &fade_at));
        }
    });
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Rect::from_min_max(
        Pos2::new(mix(a.min.x, b.min.x), mix(a.min.y, b.min.y)),
        Pos2::new(mix(a.max.x, b.max.x), mix(a.max.y, b.max.y)),
    )
}

fn lerp_color32(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

fn paint_track_cover_art(
    painter: &egui::Painter,
    ctx: &egui::Context,
    rect: Rect,
    cover_file: Option<&str>,
    art_variant: &str,
    alpha: f32,
    rounding: f32,
    covers: &mut CoverTextureCache,
) {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 0 {
        return;
    }
    if let Some(cf) = cover_file {
        if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Full720) {
            paint_rounded_image(painter, rect, tex, rounding, Color32::from_white_alpha(a));
            return;
        }
    }
    paint_art_variant(painter, rect, ArtVariant::from_str(art_variant), rounding);
}

fn paint_track_header_text(
    painter: &egui::Painter,
    rect: Rect,
    title: &str,
    artist: &str,
    album: &str,
    alpha: f32,
) {
    let clamped = alpha.clamp(0.0, 1.0);
    if clamped <= 0.01 {
        return;
    }
    let clipped = painter.with_clip_rect(rect);
    let title_col = Color32::from_white_alpha((clamped * 255.0).round() as u8);
    let sub_col = Color32::from_white_alpha((clamped * 166.0).round() as u8);

    let title_galley = clipped.layout(
        title.to_string(),
        egui::FontId::proportional(20.0),
        title_col,
        rect.width(),
    );
    clipped.galley(rect.min, title_galley, title_col);

    let sub_galley = clipped.layout(
        format!("{artist} — {album}"),
        egui::FontId::proportional(15.0),
        sub_col,
        rect.width(),
    );
    clipped.galley(Pos2::new(rect.min.x, rect.min.y + 24.0), sub_galley, sub_col);
}
