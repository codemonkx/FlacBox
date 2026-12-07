use egui::{CornerRadius, Pos2, Rect, RichText, Sense, Stroke, ViewportCommand};

use crate::audio::AudioSnapshot;
use crate::library_store::{format_codec_badge, format_duration, ScannedTrack};

use super::{
    album_art::{paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache},
    sliders::pill_slider,
    theme,
    window_controls::render_window_controls,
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
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    current: Option<&ScannedTrack>,
    snap: &AudioSnapshot,
    shuffle: bool,
    repeat: &str,
    lyrics_open: bool,
    queue_open: bool,
    covers: &mut CoverTextureCache,
) -> Option<TransportAction> {
    let mut action = None;
    let bar_rect = ui.max_rect();

    // Drag background behind controls
    let bg_resp = ui.interact(bar_rect, ui.id().with("top_bar_drag"), Sense::drag());
    if bg_resp.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }

    let inner = bar_rect.shrink2(egui::vec2(16.0, 6.0));
    let left_w = 176.0_f32;
    let right_w = 340.0_f32;
    let avail_center = (inner.width() - left_w - right_w - 24.0).max(200.0);
    let center_w = avail_center.clamp(220.0, 460.0);

    let left_rect = Rect::from_min_size(inner.min, egui::vec2(left_w, inner.height()));
    let center_x = (inner.center().x - center_w * 0.5)
        .max(left_rect.max.x + 12.0)
        .min(inner.max.x - right_w - center_w - 12.0);
    let center_rect = Rect::from_min_size(
        Pos2::new(center_x, inner.min.y + 1.0),
        egui::vec2(center_w, inner.height() - 2.0),
    );
    let right_rect = Rect::from_min_size(
        Pos2::new(inner.max.x - right_w, inner.min.y),
        egui::vec2(right_w, inner.height()),
    );

    // 1. Left: Transport buttons
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(left_rect), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if icon_pill_btn(ui, "⇄", shuffle, "Shuffle") {
                action = Some(TransportAction::ToggleShuffle);
            }
            if icon_pill_btn(ui, "⏮", false, "Previous") {
                action = Some(TransportAction::Prev);
            }
            if play_btn(ui, snap.playing) {
                action = Some(TransportAction::TogglePlay);
            }
            if icon_pill_btn(ui, "⏭", false, "Next") {
                action = Some(TransportAction::Next);
            }
            let repeat_label = if repeat == "one" { "↻1" } else { "↻" };
            if icon_pill_btn(ui, repeat_label, repeat != "off", "Repeat") {
                action = Some(TransportAction::CycleRepeat);
            }
        });
    });

    // 2. Center: Track Pill + Seekbar
    ui.painter()
        .rect_filled(center_rect, CornerRadius::same(10), theme::GLASS_SOFT);
    ui.painter().rect_stroke(
        center_rect,
        CornerRadius::same(10),
        Stroke::new(1.0_f32, theme::LINE),
        egui::StrokeKind::Middle,
    );

    let pill_inner = center_rect.shrink2(egui::vec2(8.0, 4.0));
    let art_rect = Rect::from_min_size(
        Pos2::new(pill_inner.min.x, pill_inner.center().y - 18.0),
        egui::vec2(36.0, 36.0),
    );
    if let Some(track) = current {
        if let Some(cf) = track.cover_file.as_deref() {
            if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Grid280) {
                paint_rounded_image(ui.painter(), art_rect, tex, 6.0, theme::INK);
            } else {
                paint_art_variant(
                    ui.painter(),
                    art_rect,
                    ArtVariant::from_str(&track.art),
                    6.0,
                );
            }
        } else {
            paint_art_variant(
                ui.painter(),
                art_rect,
                ArtVariant::from_str(&track.art),
                6.0,
            );
        }
    } else {
        ui.painter().rect_filled(art_rect, 6.0, theme::RAISED);
    }

    let info_rect = Rect::from_min_max(
        Pos2::new(art_rect.max.x + 10.0, pill_inner.min.y),
        pill_inner.max,
    );
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;

            // Top row: strictly clipped title/artist on left + fixed badge on right
            let top_row_rect = Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(info_rect.width(), 16.0),
            );
            ui.allocate_rect(top_row_rect, Sense::hover());

            let badge_w = 88.0;
            let title_rect = Rect::from_min_size(
                top_row_rect.min,
                egui::vec2((top_row_rect.width() - badge_w - 6.0).max(40.0), 16.0),
            );
            let badge_rect = Rect::from_min_size(
                Pos2::new(top_row_rect.max.x - badge_w, top_row_rect.min.y),
                egui::vec2(badge_w, 16.0),
            );

            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(title_rect), |ui| {
                ui.set_clip_rect(title_rect);
                if let Some(track) = current {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("{} — {}", track.title, track.artist))
                                .size(theme::TEXT_META)
                                .strong()
                                .color(theme::INK),
                        )
                        .truncate(),
                    );
                } else {
                    ui.add(
                        egui::Label::new(
                            RichText::new("No track selected")
                                .size(theme::TEXT_META)
                                .color(theme::INK_DIM),
                        )
                        .truncate(),
                    );
                }
            });

            if let Some(track) = current {
                let badge = if snap.bit_perfect {
                    if let Some(sr) = snap.sample_rate {
                        format!("BIT-PERFECT {}k", sr as f32 / 1000.0)
                    } else {
                        "BIT-PERFECT".to_string()
                    }
                } else {
                    format_codec_badge(&track.codec)
                };
                let badge_color = if snap.bit_perfect {
                    theme::ACCENT_BRIGHT
                } else {
                    theme::CODEC
                };
                ui.painter().text(
                    Pos2::new(badge_rect.max.x, badge_rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    badge,
                    egui::FontId::proportional(10.0),
                    badge_color,
                );
            }

            // Bottom row: elapsed + pill seekbar + remaining
            let dur_ms = snap
                .duration_ms
                .or_else(|| current.map(|t| t.duration_ms))
                .unwrap_or(0);
            let pos_ms = snap.position_ms.min(dur_ms.max(snap.position_ms));
            let progress = if dur_ms > 0 {
                pos_ms as f32 / dur_ms as f32
            } else {
                0.0
            };

            let bot_row_rect = Rect::from_min_size(
                Pos2::new(info_rect.min.x, top_row_rect.max.y + 1.0),
                egui::vec2(info_rect.width(), 16.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bot_row_rect), |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new(format_duration(pos_ms))
                            .size(10.0)
                            .color(theme::INK_FAINT),
                    );
                    let seek_w = (ui.available_width() - 40.0).max(60.0);
                    if let Some(frac) = pill_slider(
                        ui,
                        "top_seek",
                        seek_w,
                        progress,
                        current.is_some() && dur_ms > 0,
                    ) {
                        action = Some(TransportAction::SeekMs(
                            (frac * dur_ms as f32).round() as u64,
                        ));
                    }
                    let rem = dur_ms.saturating_sub(pos_ms);
                    ui.label(
                        RichText::new(format!("-{}", format_duration(rem)))
                            .size(10.0)
                            .color(theme::INK_FAINT),
                    );
                });
            });
        });
    });

    // 3. Right: Volume pill + Lyrics + Up Next + WindowControls pinned flush right
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(right_rect), |ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            render_window_controls(ui, ctx);
            ui.add_space(6.0);

            if toggle_chip(ui, "Up Next", queue_open) {
                action = Some(TransportAction::ToggleQueue);
            }
            if toggle_chip(ui, "Lyrics", lyrics_open) {
                action = Some(TransportAction::ToggleLyrics);
            }

            ui.add_space(4.0);
            if snap.bit_perfect {
                ui.label(
                    RichText::new("Bit-Perfect")
                        .size(11.0)
                        .strong()
                        .color(theme::ACCENT_BRIGHT),
                );
            } else if let Some(v) = pill_slider(ui, "top_vol", 82.0, snap.volume, true) {
                action = Some(TransportAction::SetVolume(v));
            }
        });
    });

    action
}

fn icon_pill_btn(ui: &mut egui::Ui, label: &str, active: bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(14), theme::GLASS);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if active {
            theme::ACCENT_BRIGHT
        } else {
            theme::INK_SOFT
        },
    );
    resp.on_hover_text(tip).clicked()
}

fn play_btn(ui: &mut egui::Ui, playing: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let fill = if resp.hovered() {
        theme::INK_SOFT
    } else {
        theme::INK
    };
    ui.painter().circle_filled(rect.center(), 15.0, fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        if playing { "⏸" } else { "▶" },
        egui::FontId::proportional(13.0),
        theme::CANVAS,
    );
    resp.clicked()
}

fn toggle_chip(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let w = if label.len() > 6 { 68.0 } else { 56.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let fill = if active {
        theme::ACCENT_BRIGHT.gamma_multiply(0.22)
    } else if resp.hovered() {
        theme::GLASS_STRONG
    } else {
        theme::GLASS_SOFT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(14), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(14),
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
        egui::FontId::proportional(theme::TEXT_META),
        if active {
            theme::ACCENT_BRIGHT
        } else {
            theme::INK_SOFT
        },
    );
    resp.clicked()
}
