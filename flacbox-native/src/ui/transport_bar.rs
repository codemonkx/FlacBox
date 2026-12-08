use egui::{Align2, Color32, CornerRadius, Frame, Order, Pos2, Rect, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::library_store::ScannedTrack;

use super::{
    album_art::{paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache},
    theme,
};

pub enum TransportAction {
    TogglePlay,
    Prev,
    Next,
    ToggleShuffle,
    CycleRepeat,
    SeekMs(u64),
    SetVolume(f32),
    ToggleLyrics,
    ToggleQueue,
}

#[allow(clippy::too_many_arguments)]
pub fn render_transport_bar(
    ctx: &egui::Context,
    content_rect: Rect,
    current: Option<&ScannedTrack>,
    snap: &AudioSnapshot,
    shuffle: bool,
    repeat: &str,
    lyrics_open: bool,
    lyrics_transition: f32,
    queue_open: bool,
    active_cover: Option<&egui::TextureHandle>,
    covers: &mut CoverTextureCache,
    out_art_rect: &mut Option<Rect>,
    out_volume_icon_rect: &mut Option<Rect>,
    out_volume_popover_rect: &mut Option<Rect>,
    last_volume_scroll_time: Option<std::time::Instant>,
) -> Option<TransportAction> {
    let mut action = None;
    let pill_fade = (1.0 - (lyrics_transition / 0.4).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let pill_y_off = 22.0 * (1.0 - pill_fade);

    let pill_w = (content_rect.width() - 48.0).clamp(480.0, 680.0);
    let pill_h = 54.0_f32;
    let sidebar_w = content_rect.min.x;

    let fav_id = egui::Id::new("floating_pill_favorite");
    let vol_pop_id = egui::Id::new("floating_pill_vol_open");
    let mut favorited = ctx.data_mut(|d| d.get_temp::<bool>(fav_id).unwrap_or(false));
    let mut vol_open = ctx.data_mut(|d| d.get_temp::<bool>(vol_pop_id).unwrap_or(false));
    let mut vol_anchor_center = Pos2::ZERO;
    let mut vol_btn_rect = Rect::NOTHING;
    let mut vol_hovered = false;
    let mut actual_pill_rect = Rect::NOTHING;
    *out_volume_popover_rect = None;

    egui::Area::new(egui::Id::new("floating_player_pill"))
        .order(Order::Foreground)
        .interactable(lyrics_transition <= 0.02)
        .anchor(
            Align2::CENTER_BOTTOM,
            egui::vec2(sidebar_w * 0.5, -18.0 + pill_y_off),
        )
        .show(ctx, |ui| {
            ui.set_opacity(pill_fade);
            Frame::NONE.show(ui, |ui| {
                let (pill_rect, _) =
                    ui.allocate_exact_size(egui::vec2(pill_w, pill_h), Sense::hover());
                actual_pill_rect = pill_rect;
                if pill_fade <= 0.005 {
                    let inner = pill_rect.shrink2(egui::vec2(14.0, 6.0));
                    let left_w = 138.0_f32;
                    let center_min_x = inner.min.x + left_w + 10.0;
                    let resting_art = Rect::from_min_size(
                        Pos2::new(center_min_x, inner.center().y - 19.0 - pill_y_off),
                        egui::vec2(38.0, 38.0),
                    );
                    *out_art_rect = Some(resting_art);
                    return;
                }

            // Soft ambient drop shadow beneath the floating pill
            for (expand_x, y_off, alpha) in [
                (8.0_f32, 10.0_f32, 0.16_f32),
                (4.0_f32, 5.0_f32, 0.22_f32),
                (1.0_f32, 2.0_f32, 0.26_f32),
            ] {
                let s_rect = pill_rect
                    .expand2(egui::vec2(expand_x, 2.0))
                    .translate(egui::vec2(0.0, y_off));
                ui.painter().rect_filled(
                    s_rect,
                    CornerRadius::same(29),
                    Color32::from_black_alpha((alpha * 255.0).round() as u8),
                );
            }

            // Frosted dark glass capsule
            ui.painter().rect_filled(
                pill_rect,
                CornerRadius::same(27),
                Color32::from_rgba_unmultiplied(34, 34, 38, 232),
            );
            ui.painter().rect_stroke(
                pill_rect,
                CornerRadius::same(27),
                Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
                egui::StrokeKind::Inside,
            );

            // Disable label text selection inside the pill
            ui.style_mut().interaction.selectable_labels = false;

            let inner = pill_rect.shrink2(egui::vec2(14.0, 6.0));
            let left_w = 138.0_f32;
            let right_w = 152.0_f32;
            let center_w = (inner.width() - left_w - right_w - 20.0).clamp(160.0, 340.0);

            let left_rect = Rect::from_min_size(inner.min, egui::vec2(left_w, inner.height()));
            let center_rect = Rect::from_min_size(
                Pos2::new(left_rect.max.x + 10.0, inner.min.y),
                egui::vec2(center_w, inner.height()),
            );
            let right_rect = Rect::from_min_size(
                Pos2::new(inner.max.x - right_w, inner.min.y),
                egui::vec2(right_w, inner.height()),
            );

            // 1. Left Transport Cluster (5 borderless Apple Music vector controls)
            let yc = left_rect.center().y;
            let mut tx = left_rect.min.x + 10.0;
            let step = 27.5_f32;
            if pill_shuffle_btn(ui, Pos2::new(tx, yc), shuffle) {
                action = Some(TransportAction::ToggleShuffle);
            }
            tx += step;
            if pill_skip_btn(ui, Pos2::new(tx, yc), false) {
                action = Some(TransportAction::Prev);
            }
            tx += step;
            if pill_play_pause_btn(ui, Pos2::new(tx, yc), snap.playing) {
                action = Some(TransportAction::TogglePlay);
            }
            tx += step;
            if pill_skip_btn(ui, Pos2::new(tx, yc), true) {
                action = Some(TransportAction::Next);
            }
            tx += step;
            if pill_repeat_btn(ui, Pos2::new(tx, yc), repeat) {
                action = Some(TransportAction::CycleRepeat);
            }

            // 2. Center Track Info + Integrated Bottom Progress Bar
            let art_rect = Rect::from_min_size(
                Pos2::new(center_rect.min.x, center_rect.center().y - 19.0),
                egui::vec2(38.0, 38.0),
            );
            *out_art_rect = Some(art_rect.translate(egui::vec2(0.0, -pill_y_off)));
            let art_resp = ui.interact(art_rect, ui.id().with("pill_art_lyrics"), Sense::click());
            if art_resp.hovered() && current.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if art_resp.clicked() && current.is_some() {
                action = Some(TransportAction::ToggleLyrics);
            }
            if lyrics_transition <= 0.02 {
                if let Some(track) = current {
                    if let Some(tex) = active_cover {
                        paint_rounded_image(ui.painter(), art_rect, tex.id(), 7.0, Color32::WHITE);
                    } else if let Some(cf) = track.cover_file.as_deref() {
                        if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Grid280) {
                            paint_rounded_image(ui.painter(), art_rect, tex, 7.0, Color32::WHITE);
                        } else {
                            paint_art_variant(
                                ui.painter(),
                                art_rect,
                                ArtVariant::from_str(&track.art),
                                7.0,
                            );
                        }
                    } else {
                        paint_art_variant(
                            ui.painter(),
                            art_rect,
                            ArtVariant::from_str(&track.art),
                            7.0,
                        );
                    }
                } else {
                    ui.painter().rect_filled(art_rect, 7.0, theme::RAISED);
                }
            }

            let text_left = art_rect.max.x + 10.0;
            let text_w = (center_rect.max.x - text_left).max(60.0);
            let text_top = center_rect.min.y + 2.0;

            if let Some(track) = current {
                let title_rect =
                    Rect::from_min_size(Pos2::new(text_left, text_top), egui::vec2(text_w - 22.0, 16.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(title_rect), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.title)
                                .size(13.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .truncate(),
                    );
                });
                // Subtle Lossless waveform badge at top-right of title row
                paint_tiny_lossless_wave(
                    ui.painter(),
                    Pos2::new(center_rect.max.x - 10.0, text_top + 8.0),
                );

                let artist_rect = Rect::from_min_size(
                    Pos2::new(text_left, text_top + 16.0),
                    egui::vec2(text_w, 15.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(artist_rect), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.artist)
                                .size(12.0)
                                .color(Color32::from_white_alpha(153)), // 0.60
                        )
                        .truncate(),
                    );
                });

                // Integrated bottom progress bar (2.5px -> 4.5px on hover/drag)
                let dur_ms = snap.duration_ms.unwrap_or(track.duration_ms);
                let pos_ms = snap.position_ms.min(dur_ms.max(snap.position_ms));
                let progress = if dur_ms > 0 {
                    pos_ms as f32 / dur_ms as f32
                } else {
                    0.0
                };
                let bar_hit_rect = Rect::from_min_size(
                    Pos2::new(text_left, center_rect.max.y - 7.0),
                    egui::vec2(text_w, 9.0),
                );
                if let Some(frac) = pill_bottom_seekbar(
                    ui,
                    "floating_pill_seek",
                    bar_hit_rect,
                    progress,
                    dur_ms > 0,
                ) {
                    action = Some(TransportAction::SeekMs(
                        (frac * dur_ms as f32).round() as u64,
                    ));
                }
            } else {
                let empty_rect = Rect::from_min_size(
                    Pos2::new(text_left, center_rect.center().y - 9.0),
                    egui::vec2(text_w, 18.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(empty_rect), |ui| {
                    ui.label(
                        RichText::new("FlacBox — Select a track")
                            .size(13.0)
                            .color(theme::INK_DIM),
                    );
                });
            }

            // 3. Right Utility Icons (Favorite, More, Lyrics, Up Next, Volume)
            let ry = right_rect.center().y;
            let mut rx = right_rect.min.x + 12.0;
            let r_step = 30.0_f32;

            if pill_favorite_btn(ui, Pos2::new(rx, ry), favorited) {
                favorited = !favorited;
                ctx.data_mut(|d| d.insert_temp(fav_id, favorited));
            }
            rx += r_step;
            if pill_more_btn(ui, Pos2::new(rx, ry)) {
                action = Some(TransportAction::ToggleQueue);
            }
            rx += r_step;
            if pill_lyrics_btn(ui, Pos2::new(rx, ry), lyrics_open) {
                action = Some(TransportAction::ToggleLyrics);
            }
            rx += r_step;
            if pill_queue_btn(ui, Pos2::new(rx, ry), queue_open) {
                action = Some(TransportAction::ToggleQueue);
            }
            rx += r_step;
            vol_anchor_center = Pos2::new(rx, ry);
            let (vol_clicked, btn_rect, hovered) =
                pill_volume_btn(ui, vol_anchor_center, vol_open, snap.volume);
            vol_btn_rect = btn_rect;
            vol_hovered = hovered;
            *out_volume_icon_rect = Some(btn_rect);
            if vol_clicked {
                vol_open = !vol_open;
                ctx.data_mut(|d| d.insert_temp(vol_pop_id, vol_open));
            }
            });
        });

    // Floating glass volume popover above the volume icon
    if vol_open {
        let pop_w = 170.0_f32;
        let pop_h = 36.0_f32;
        let pop_rect = Rect::from_min_size(
            Pos2::new(
                (vol_anchor_center.x - pop_w * 0.5).min(content_rect.max.x - pop_w - 16.0),
                actual_pill_rect.min.y - pop_h - 8.0,
            ),
            egui::vec2(pop_w, pop_h),
        );
        *out_volume_popover_rect = Some(pop_rect);
        let mut close_pop = false;
        egui::Area::new(egui::Id::new("floating_volume_popover"))
            .order(Order::Foreground)
            .fixed_pos(pop_rect.min)
            .show(ctx, |ui| {
                ui.set_min_size(pop_rect.size());
                ui.set_max_size(pop_rect.size());
                ui.painter().rect_filled(
                    pop_rect,
                    CornerRadius::same(18),
                    Color32::from_rgba_unmultiplied(36, 36, 40, 242),
                );
                ui.painter().rect_stroke(
                    pop_rect,
                    CornerRadius::same(18),
                    Stroke::new(1.0_f32, Color32::from_white_alpha(30)),
                    egui::StrokeKind::Inside,
                );
                let inner = pop_rect.shrink2(egui::vec2(14.0, 8.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    let row_resp = ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let spk_col = if snap.bit_perfect {
                            Color32::from_white_alpha(89)
                        } else {
                            Color32::from_white_alpha(180)
                        };
                        let (spk_rect, _) =
                            ui.allocate_exact_size(egui::vec2(14.0, 16.0), Sense::hover());
                        paint_pop_speaker(ui.painter(), spk_rect.center(), spk_col);
                        if snap.bit_perfect {
                            let (lock_rect, _) =
                                ui.allocate_exact_size(egui::vec2(10.0, 14.0), Sense::hover());
                            paint_tiny_lock_glyph(ui.painter(), lock_rect.center(), spk_col);
                        }
                        let slider_w = (inner.width() - if snap.bit_perfect { 38.0 } else { 24.0 }).max(50.0);
                        if let Some(v) = pop_volume_slider(
                            ui,
                            slider_w,
                            if snap.bit_perfect { 1.0 } else { snap.volume },
                            !snap.bit_perfect,
                        ) {
                            action = Some(TransportAction::SetVolume(v));
                        }
                    });
                    if snap.bit_perfect {
                        row_resp.response.on_hover_text("Bit-Perfect");
                    }
                });
            });
        if ctx.input(|i| i.pointer.any_click()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                let btn_rect = Rect::from_center_size(vol_anchor_center, egui::vec2(32.0, 32.0));
                if !pop_rect.contains(p) && !btn_rect.contains(p) {
                    close_pop = true;
                }
            }
        }
        if close_pop {
            ctx.data_mut(|d| d.insert_temp(vol_pop_id, false));
        }
    } else if vol_btn_rect != Rect::NOTHING {
        let scroll_elapsed = last_volume_scroll_time.map(|t| t.elapsed().as_secs_f32());
        let scroll_active = scroll_elapsed.is_some_and(|e| e < 1.2);
        if vol_hovered || scroll_active {
            let hud_alpha = if vol_hovered {
                1.0
            } else if let Some(e) = scroll_elapsed {
                if e < 0.9 {
                    1.0
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                    ((1.2 - e) / 0.3).clamp(0.0, 1.0)
                }
            } else {
                0.0
            };
            if hud_alpha > 0.01 {
                if scroll_active && !vol_hovered {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
                let pct = (snap.volume.clamp(0.0, 1.0) * 100.0).round() as u32;
                let hud_w = 46.0_f32;
                let hud_h = 24.0_f32;
                let hud_rect = Rect::from_min_size(
                    Pos2::new(
                        (vol_btn_rect.center().x - hud_w * 0.5)
                            .clamp(content_rect.min.x + 8.0, content_rect.max.x - hud_w - 8.0),
                        vol_btn_rect.min.y - hud_h - 10.0,
                    ),
                    egui::vec2(hud_w, hud_h),
                );
                let painter = ctx.layer_painter(egui::LayerId::new(
                    Order::Foreground,
                    egui::Id::new("volume_hud_pill"),
                ));
                painter.rect_filled(
                    hud_rect,
                    CornerRadius::same(12),
                    Color32::from_rgba_unmultiplied(
                        22,
                        22,
                        27,
                        (238.0 * hud_alpha * pill_fade).round() as u8,
                    ),
                );
                painter.rect_stroke(
                    hud_rect,
                    CornerRadius::same(12),
                    Stroke::new(
                        1.0_f32,
                        Color32::from_white_alpha((34.0 * hud_alpha * pill_fade).round() as u8),
                    ),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    hud_rect.center(),
                    Align2::CENTER_CENTER,
                    format!("{pct}%"),
                    egui::FontId::proportional(11.5),
                    Color32::from_white_alpha((245.0 * hud_alpha * pill_fade).round() as u8),
                );
            }
        }
    }

    action
}

fn pill_bottom_seekbar(
    ui: &mut egui::Ui,
    id_salt: &str,
    hit_rect: Rect,
    value: f32,
    enabled: bool,
) -> Option<f32> {
    let value = value.clamp(0.0, 1.0);
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(hit_rect, ui.id().with(id_salt), sense);
    let hovered = enabled && (resp.hovered() || resp.dragged());
    let anim_t = ui
        .ctx()
        .animate_bool_with_time(ui.id().with((id_salt, "h")), hovered, 0.14);
    let bar_h = 2.5 + 2.0 * anim_t; // 2.5px -> 4.5px

    let track_rect = Rect::from_center_size(
        hit_rect.center(),
        egui::vec2(hit_rect.width(), bar_h),
    );
    let r = bar_h * 0.5;
    ui.painter()
        .rect_filled(track_rect, r, Color32::from_white_alpha(51)); // 0.20

    if hovered {
        if let Some(Pos2 { x, .. }) = resp.hover_pos() {
            let hover_frac = ((x - track_rect.min.x) / track_rect.width().max(1.0)).clamp(0.0, 1.0);
            let pw = (track_rect.width() * hover_frac).max(bar_h).min(track_rect.width());
            let preview_rect = Rect::from_min_size(track_rect.min, egui::vec2(pw, bar_h));
            ui.painter().rect_filled(
                preview_rect,
                r,
                Color32::from_white_alpha((72.0 * anim_t).round() as u8),
            );
            let knob_x = track_rect.min.x + track_rect.width() * hover_frac;
            ui.painter().circle_filled(
                Pos2::new(knob_x, track_rect.center().y),
                (4.0 * anim_t).max(1.5),
                Color32::from_white_alpha((235.0 * anim_t).round() as u8),
            );
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if value > 0.002 {
        let fw = (track_rect.width() * value).max(bar_h).min(track_rect.width());
        let fill_rect = Rect::from_min_size(track_rect.min, egui::vec2(fw, bar_h));
        ui.painter().rect_filled(fill_rect, r, Color32::WHITE);
    }
    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(Pos2 { x, .. }) = resp.interact_pointer_pos() {
            return Some(((x - track_rect.min.x) / track_rect.width().max(1.0)).clamp(0.0, 1.0));
        }
    }
    None
}

fn pop_volume_slider(
    ui: &mut egui::Ui,
    width: f32,
    value: f32,
    enabled: bool,
) -> Option<f32> {
    let value = value.clamp(0.0, 1.0);
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (hit_rect, resp) = ui.allocate_exact_size(egui::vec2(width, 16.0), sense);
    let track_rect = Rect::from_center_size(hit_rect.center(), egui::vec2(width, 5.0));
    ui.painter().rect_filled(
        track_rect,
        2.5,
        Color32::from_white_alpha(if enabled { 56 } else { 24 }),
    );
    if value > 0.002 {
        let fw = (width * value).max(5.0).min(width);
        ui.painter().rect_filled(
            Rect::from_min_size(track_rect.min, egui::vec2(fw, 5.0)),
            2.5,
            if enabled {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(89)
            },
        );
    }
    if enabled && (resp.hovered() || resp.dragged()) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(Pos2 { x, .. }) = resp.interact_pointer_pos() {
            return Some(((x - track_rect.min.x) / track_rect.width().max(1.0)).clamp(0.0, 1.0));
        }
    }
    None
}

fn paint_pop_speaker(painter: &egui::Painter, c: Pos2, color: Color32) {
    let body = Rect::from_center_size(Pos2::new(c.x - 3.0, c.y), egui::vec2(2.6, 4.4));
    painter.rect_filled(body, 0.6, color);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(c.x - 1.8, c.y - 2.2),
            Pos2::new(c.x + 1.6, c.y - 4.6),
            Pos2::new(c.x + 1.6, c.y + 4.6),
            Pos2::new(c.x - 1.8, c.y + 2.2),
        ],
        color,
        Stroke::NONE,
    ));
}

fn paint_tiny_lock_glyph(painter: &egui::Painter, c: Pos2, color: Color32) {
    let body = Rect::from_center_size(Pos2::new(c.x, c.y + 2.0), egui::vec2(6.5, 4.8));
    painter.rect_filled(body, 1.0, color);
    let shackle = Rect::from_center_size(Pos2::new(c.x, c.y - 1.4), egui::vec2(4.0, 3.6));
    painter.rect_stroke(
        shackle,
        CornerRadius::same(2),
        Stroke::new(1.1_f32, color),
        egui::StrokeKind::Middle,
    );
}

fn paint_tiny_lossless_wave(painter: &egui::Painter, c: Pos2) {
    let color = Color32::from_white_alpha(160);
    for (idx, h) in [3.5_f32, 6.5, 9.0, 6.5, 3.5].iter().enumerate() {
        let bx = c.x - 5.2 + idx as f32 * 2.5;
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(bx, c.y), egui::vec2(1.3, *h)),
            0.65,
            color,
        );
    }
}

fn pill_play_pause_btn(ui: &mut egui::Ui, center: Pos2, playing: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("pill_play_pause"), Sense::click());
    let scale = if resp.is_pointer_button_down_on() {
        0.90_f32
    } else if resp.hovered() {
        1.06_f32
    } else {
        1.0_f32
    };
    let color = Color32::WHITE;
    if playing {
        let bw = 4.2 * scale;
        let bh = 16.0 * scale;
        let gap = 4.0 * scale;
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(center.x - (bw + gap) * 0.5, center.y), egui::vec2(bw, bh)),
            1.4,
            color,
        );
        ui.painter().rect_filled(
            Rect::from_center_size(Pos2::new(center.x + (bw + gap) * 0.5, center.y), egui::vec2(bw, bh)),
            1.4,
            color,
        );
    } else {
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(center.x - 5.5 * scale, center.y - 8.5 * scale),
                Pos2::new(center.x + 8.5 * scale, center.y),
                Pos2::new(center.x - 5.5 * scale, center.y + 8.5 * scale),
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

fn pill_skip_btn(ui: &mut egui::Ui, center: Pos2, is_next: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(26.0, 26.0));
    let resp = ui.interact(rect, ui.id().with(("pill_skip", is_next)), Sense::click());
    let scale = if resp.is_pointer_button_down_on() {
        0.92_f32
    } else {
        1.0_f32
    };
    let color = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(217)
    };
    let dir = if is_next { 1.0_f32 } else { -1.0_f32 };
    let round_stroke = Stroke::new(1.5 * scale, color);
    let tri1 = vec![
        Pos2::new(center.x - 8.5 * dir * scale, center.y - 5.8 * scale),
        Pos2::new(center.x - 0.5 * dir * scale, center.y),
        Pos2::new(center.x - 8.5 * dir * scale, center.y + 5.8 * scale),
    ];
    let tri2 = vec![
        Pos2::new(center.x - 0.8 * dir * scale, center.y - 5.8 * scale),
        Pos2::new(center.x + 7.2 * dir * scale, center.y),
        Pos2::new(center.x - 0.8 * dir * scale, center.y + 5.8 * scale),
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

fn pill_shuffle_btn(ui: &mut egui::Ui, center: Pos2, active: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(24.0, 24.0));
    let resp = ui.interact(rect, ui.id().with("pill_shuffle"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(22.0, 22.0)),
            6.0,
            Color32::from_white_alpha(40),
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(150)
    };
    let s = Stroke::new(1.5_f32, color);
    ui.painter().line_segment(
        [Pos2::new(center.x - 6.0, center.y + 3.8), Pos2::new(center.x + 6.0, center.y - 3.8)],
        s,
    );
    ui.painter().line_segment(
        [Pos2::new(center.x - 6.0, center.y - 3.8), Pos2::new(center.x + 6.0, center.y + 3.8)],
        s,
    );
    for ay in [center.y - 3.8, center.y + 3.8] {
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(center.x + 4.2, ay - 2.2),
                Pos2::new(center.x + 7.2, ay),
                Pos2::new(center.x + 4.2, ay + 2.2),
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

fn pill_repeat_btn(ui: &mut egui::Ui, center: Pos2, repeat: &str) -> bool {
    let active = repeat != "off";
    let rect = Rect::from_center_size(center, egui::vec2(24.0, 24.0));
    let resp = ui.interact(rect, ui.id().with("pill_repeat"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(22.0, 22.0)),
            6.0,
            Color32::from_white_alpha(40),
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(150)
    };
    let s = Stroke::new(1.5_f32, color);
    let w = 6.0_f32;
    let h = 3.8_f32;
    ui.painter().line_segment(
        [Pos2::new(center.x - w, center.y - h), Pos2::new(center.x + w - 1.0, center.y - h)],
        s,
    );
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x + w - 3.0, center.y - h - 2.2),
            Pos2::new(center.x + w + 0.5, center.y - h),
            Pos2::new(center.x + w - 3.0, center.y - h + 2.2),
        ],
        color,
        Stroke::NONE,
    ));
    ui.painter().line_segment(
        [Pos2::new(center.x + w, center.y + h), Pos2::new(center.x - w + 1.0, center.y + h)],
        s,
    );
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - w + 3.0, center.y + h - 2.2),
            Pos2::new(center.x - w - 0.5, center.y + h),
            Pos2::new(center.x - w + 3.0, center.y + h + 2.2),
        ],
        color,
        Stroke::NONE,
    ));
    if repeat == "one" {
        ui.painter().text(
            center,
            egui::Align2::CENTER_CENTER,
            "1",
            egui::FontId::proportional(8.0),
            color,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn pill_favorite_btn(ui: &mut egui::Ui, center: Pos2, favorited: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("pill_fav"), Sense::click());
    let color = if favorited {
        Color32::from_rgb(0xFF, 0x37, 0x5F)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(184) // 0.72
    };
    if favorited {
        ui.painter().circle_filled(Pos2::new(center.x - 2.4, center.y - 1.4), 2.8, color);
        ui.painter().circle_filled(Pos2::new(center.x + 2.4, center.y - 1.4), 2.8, color);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(center.x - 5.0, center.y - 0.6),
                Pos2::new(center.x + 5.0, center.y - 0.6),
                Pos2::new(center.x, center.y + 5.2),
            ],
            color,
            Stroke::NONE,
        ));
    } else {
        ui.painter().add(egui::Shape::line(
            vec![
                Pos2::new(center.x, center.y - 1.6),
                Pos2::new(center.x - 2.2, center.y - 4.0),
                Pos2::new(center.x - 5.0, center.y - 2.0),
                Pos2::new(center.x - 4.6, center.y + 0.8),
                Pos2::new(center.x, center.y + 5.0),
                Pos2::new(center.x + 4.6, center.y + 0.8),
                Pos2::new(center.x + 5.0, center.y - 2.0),
                Pos2::new(center.x + 2.2, center.y - 4.0),
                Pos2::new(center.x, center.y - 1.6),
            ],
            Stroke::new(1.5_f32, color),
        ));
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn pill_more_btn(ui: &mut egui::Ui, center: Pos2) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("pill_more"), Sense::click());
    let color = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(184)
    };
    for dx in [-4.5_f32, 0.0, 4.5] {
        ui.painter().circle_filled(Pos2::new(center.x + dx, center.y), 1.4, color);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn pill_lyrics_btn(ui: &mut egui::Ui, center: Pos2, active: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("pill_lyrics"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(24.0, 24.0)),
            6.0,
            Color32::from_white_alpha(44),
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(184)
    };
    let bubble = Rect::from_center_size(Pos2::new(center.x, center.y - 1.0), egui::vec2(14.0, 11.0));
    ui.painter().rect_stroke(
        bubble,
        CornerRadius::same(3),
        Stroke::new(1.5_f32, color),
        egui::StrokeKind::Middle,
    );
    // Tiny quote lines inside bubble
    for (dy, w) in [(-2.0_f32, 7.0_f32), (1.0, 5.0)] {
        ui.painter().line_segment(
            [
                Pos2::new(bubble.left() + 3.2, bubble.center().y + dy),
                Pos2::new(bubble.left() + 3.2 + w, bubble.center().y + dy),
            ],
            Stroke::new(1.3_f32, color),
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn pill_queue_btn(ui: &mut egui::Ui, center: Pos2, active: bool) -> bool {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("pill_queue"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(24.0, 24.0)),
            6.0,
            Color32::from_white_alpha(44),
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(184)
    };
    let s = Stroke::new(1.6_f32, color);
    for dy in [-4.0_f32, 0.0, 4.0] {
        ui.painter().line_segment(
            [Pos2::new(center.x - 6.5, center.y + dy), Pos2::new(center.x + 6.5, center.y + dy)],
            s,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn pill_volume_btn(
    ui: &mut egui::Ui,
    center: Pos2,
    active: bool,
    volume: f32,
) -> (bool, Rect, bool) {
    let rect = Rect::from_center_size(center, egui::vec2(28.0, 28.0));
    let resp = ui.interact(rect, ui.id().with("pill_volume"), Sense::click());
    if active {
        ui.painter().rect_filled(
            Rect::from_center_size(center, egui::vec2(24.0, 24.0)),
            6.0,
            Color32::from_white_alpha(44),
        );
    }
    let color = if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(184)
    };
    let body = Rect::from_center_size(Pos2::new(center.x - 4.5, center.y), egui::vec2(3.0, 5.0));
    ui.painter().rect_filled(body, 0.7, color);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(center.x - 3.3, center.y - 2.5),
            Pos2::new(center.x + 0.7, center.y - 5.2),
            Pos2::new(center.x + 0.7, center.y + 5.2),
            Pos2::new(center.x - 3.3, center.y + 2.5),
        ],
        color,
        Stroke::NONE,
    ));
    let pct = (volume.clamp(0.0, 1.0) * 100.0).round() as u32;
    if pct == 0 {
        ui.painter().line_segment(
            [
                Pos2::new(center.x + 2.8, center.y - 3.2),
                Pos2::new(center.x + 7.2, center.y + 3.2),
            ],
            Stroke::new(1.4_f32, color),
        );
        ui.painter().line_segment(
            [
                Pos2::new(center.x + 7.2, center.y - 3.2),
                Pos2::new(center.x + 2.8, center.y + 3.2),
            ],
            Stroke::new(1.4_f32, color),
        );
    } else {
        let draw_arc = |dx: f32, half_h: f32| {
            ui.painter().add(egui::Shape::line(
                vec![
                    Pos2::new(center.x + dx - 0.6, center.y - half_h),
                    Pos2::new(center.x + dx + 0.6, center.y - half_h * 0.45),
                    Pos2::new(center.x + dx + 0.6, center.y + half_h * 0.45),
                    Pos2::new(center.x + dx - 0.6, center.y + half_h),
                ],
                Stroke::new(1.25_f32, color),
            ));
        };
        draw_arc(2.8, 2.5);
        if pct >= 34 {
            draw_arc(4.8, 4.3);
        }
        if pct >= 67 {
            draw_arc(6.8, 6.0);
        }
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (resp.clicked(), rect, resp.hovered())
}
