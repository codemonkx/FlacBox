use egui::{CornerRadius, Frame, Margin, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;
use crate::library_store::{format_codec_badge, format_duration, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::lyrics_view::parse_lrc;
use crate::ui::sliders::pill_slider;
use crate::ui::theme;

use super::ViewAction;

pub fn render_now_playing_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    current: Option<&ScannedTrack>,
    snap: &AudioSnapshot,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    egui::ScrollArea::vertical()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(36, 28))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Now Playing")
                            .size(theme::TEXT_PAGE)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(20.0);

                    let Some(track) = current else {
                        ui.label(
                            RichText::new("No track is currently playing. Select a song or album to begin.")
                                .size(theme::TEXT_BODY)
                                .color(theme::INK_DIM),
                        );
                        return;
                    };

                    ui.horizontal_top(|ui| {
                        // Left: Large 720px cover + metadata + transport/seek
                        let left_w = 340.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_w, 560.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                let (art_rect, _) = ui.allocate_exact_size(
                                    egui::vec2(300.0, 300.0),
                                    Sense::hover(),
                                );
                                if let Some(cf) = track.cover_file.as_deref() {
                                    if let Some(tex) =
                                        covers.get_or_request(ctx, cf, CoverSize::Full720)
                                    {
                                        paint_rounded_image(
                                            ui.painter(),
                                            art_rect,
                                            tex,
                                            16.0,
                                            theme::INK,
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

                                ui.add_space(16.0);
                                ui.label(
                                    RichText::new(&track.title)
                                        .size(22.0)
                                        .strong()
                                        .color(theme::INK),
                                );
                                ui.label(
                                    RichText::new(&track.artist)
                                        .size(theme::TEXT_SECTION)
                                        .color(theme::INK_SOFT),
                                );
                                if ui
                                    .link(
                                        RichText::new(&track.album)
                                            .size(theme::TEXT_BODY)
                                            .color(theme::ACCENT_BRIGHT),
                                    )
                                    .clicked()
                                {
                                    action = Some(ViewAction::OpenAlbum {
                                        album: track.album.clone(),
                                        origin_rect: None,
                                    });
                                }

                                ui.add_space(12.0);
                                let mode_str = match snap.output_mode {
                                    OutputMode::Shared => "Shared",
                                    OutputMode::PipeWireRateMatched => "PipeWire Rate-Matched",
                                    OutputMode::AlsaDirect => "ALSA Direct Exclusive",
                                    OutputMode::WasapiExclusive => "WASAPI Exclusive",
                                };
                                let tech_text = format!(
                                    "{} • {} Hz / {}-bit • {}",
                                    format_codec_badge(&track.codec),
                                    snap.sample_rate.unwrap_or(44_100),
                                    snap.bit_depth.unwrap_or(16),
                                    if snap.bit_perfect {
                                        format!("BIT-PERFECT ({mode_str})")
                                    } else {
                                        mode_str.to_string()
                                    }
                                );
                                Frame::new()
                                    .fill(theme::BADGE)
                                    .stroke(Stroke::new(1.0_f32, theme::LINE))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(tech_text)
                                                .size(11.0)
                                                .color(if snap.bit_perfect {
                                                    theme::ACCENT_BRIGHT
                                                } else {
                                                    theme::CODEC
                                                }),
                                        );
                                    });

                                ui.add_space(14.0);
                                let dur_ms = snap.duration_ms.unwrap_or(track.duration_ms);
                                let pos_ms = snap.position_ms.min(dur_ms.max(snap.position_ms));
                                let progress = if dur_ms > 0 {
                                    pos_ms as f32 / dur_ms as f32
                                } else {
                                    0.0
                                };
                                if let Some(frac) =
                                    pill_slider(ui, "np_seek", 300.0, progress, dur_ms > 0)
                                {
                                    action = Some(ViewAction::SeekMs(
                                        (frac * dur_ms as f32).round() as u64,
                                    ));
                                }
                                ui.horizontal(|ui| {
                                    ui.set_width(300.0);
                                    ui.label(
                                        RichText::new(format_duration(pos_ms))
                                            .size(11.0)
                                            .color(theme::INK_FAINT),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format_duration(dur_ms))
                                                    .size(11.0)
                                                    .color(theme::INK_FAINT),
                                            );
                                        },
                                    );
                                });

                                ui.add_space(10.0);
                                ui.horizontal(|ui| {
                                    if ui.button("⏮ Prev").clicked() {
                                        action = Some(ViewAction::PrevTrack);
                                    }
                                    if ui
                                        .button(if snap.playing { "⏸ Pause" } else { "▶ Play" })
                                        .clicked()
                                    {
                                        action = Some(ViewAction::TogglePlay);
                                    }
                                    if ui.button("⏭ Next").clicked() {
                                        action = Some(ViewAction::NextTrack);
                                    }
                                    if ui.button("🎤 Full-Screen Lyrics").clicked() {
                                        action = Some(ViewAction::OpenLyrics);
                                    }
                                });
                            },
                        );

                        ui.add_space(28.0);

                        // Right: Synced / Plain Lyrics Preview Card
                        Frame::new()
                            .fill(theme::SETTINGS_CARD)
                            .stroke(Stroke::new(1.0_f32, theme::LINE))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::same(20))
                            .show(ui, |ui| {
                                ui.set_min_width((ui.available_width() - 20.0).max(260.0));
                                ui.set_min_height(420.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("Lyrics Preview")
                                            .size(theme::TEXT_SECTION)
                                            .strong()
                                            .color(theme::INK),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.button("Expand Full-Screen").clicked() {
                                                action = Some(ViewAction::OpenLyrics);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(12.0);
                                let lines = track
                                    .lrc
                                    .as_deref()
                                    .map(parse_lrc)
                                    .unwrap_or_default();
                                if lines.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "No embedded USLT/LYRICS or sidecar .lrc lyrics found.",
                                        )
                                        .size(theme::TEXT_BODY)
                                        .color(theme::INK_FAINT),
                                    );
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("np_lyrics_preview")
                                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                                        .max_height(360.0)
                                        .show(ui, |ui| {
                                            for line in lines {
                                                let active = line.time_ms.is_some_and(|ts| {
                                                    snap.position_ms >= ts
                                                        && snap.position_ms < ts + 6000
                                                });
                                                ui.label(
                                                    RichText::new(&line.text)
                                                        .size(if active { 16.0 } else { 14.0 })
                                                        .strong()
                                                        .color(if active {
                                                            theme::INK
                                                        } else {
                                                            theme::INK_DIM
                                                        }),
                                                );
                                                ui.add_space(4.0);
                                            }
                                        });
                                }
                            });
                    });
                });
        });

    action
}

