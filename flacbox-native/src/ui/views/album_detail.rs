use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke};

use crate::library_store::{format_duration, AlbumInfo, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

use super::{render_track_row, ViewAction};

#[allow(clippy::too_many_arguments)]
pub fn render_album_detail(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    album: &AlbumInfo,
    album_tracks: &[&ScannedTrack],
    current_path: Option<&str>,
    is_playing: bool,
    transition_t: f32,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let t = transition_t.clamp(0.0, 1.0);
    let x_offset = 56.0 * (1.0 - t);

    let full_rect = ui.available_rect_before_wrap();
    let shifted_rect = full_rect.translate(egui::vec2(x_offset, 0.0));

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(shifted_rect), |ui| {
        ui.set_opacity(t);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(28, 24))
                    .show(ui, |ui| {
                        if ui
                            .button(
                                RichText::new("‹ Albums")
                                    .size(theme::TEXT_BODY)
                                    .color(theme::INK_SOFT),
                            )
                            .clicked()
                        {
                            action = Some(ViewAction::BackToAlbums);
                        }

                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            let (art_rect, _) =
                                ui.allocate_exact_size(egui::vec2(210.0, 210.0), Sense::hover());

                            // Animated vector vinyl disc peeking out behind the sleeve
                            let peek_t = ((t - 0.35) / 0.65).clamp(0.0, 1.0);
                            let peek_x = 34.0 * peek_t;
                            if peek_x > 0.5 {
                                let album_playing = is_playing
                                    && current_path.is_some_and(|cp| {
                                        album_tracks.iter().any(|tr| tr.path == cp)
                                    });
                                let spin_angle = if album_playing {
                                    ctx.request_repaint();
                                    (ctx.input(|i| i.time) * 0.85) as f32
                                } else {
                                    0.0
                                };
                                let label_tint = album
                                    .cover_file
                                    .as_deref()
                                    .and_then(|cf| covers.palette_for(cf))
                                    .map(|(c1, _)| c1)
                                    .unwrap_or(theme::ACCENT_BRIGHT);
                                paint_vinyl_disc(
                                    ui.painter(),
                                    art_rect,
                                    peek_x,
                                    spin_angle,
                                    label_tint,
                                    t,
                                );
                            }

                            if let Some(cf) = album.cover_file.as_deref() {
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
                                        ArtVariant::from_str(&album.art),
                                        16.0,
                                    );
                                }
                            } else {
                                paint_art_variant(
                                    ui.painter(),
                                    art_rect,
                                    ArtVariant::from_str(&album.art),
                                    16.0,
                                );
                            }

                            ui.add_space(44.0);
                            ui.vertical(|ui| {
                                ui.add_space(16.0);
                                ui.label(
                                    RichText::new(&album.title)
                                        .size(theme::TEXT_HERO)
                                        .strong()
                                        .color(theme::INK),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&album.artist)
                                        .size(theme::TEXT_SECTION)
                                        .color(theme::INK_SOFT),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} • {} tracks • {}",
                                        album.codec,
                                        album.track_count,
                                        format_duration(album.duration_ms)
                                    ))
                                    .size(theme::TEXT_META)
                                    .color(theme::INK_DIM),
                                );
                                ui.add_space(18.0);
                                ui.horizontal(|ui| {
                                    if accent_button(ui, "▶  Play", true) {
                                        action = Some(ViewAction::PlayAlbum {
                                            album: album.title.clone(),
                                            shuffle: false,
                                        });
                                    }
                                    ui.add_space(10.0);
                                    if accent_button(ui, "⇄  Shuffle", false) {
                                        action = Some(ViewAction::PlayAlbum {
                                            album: album.title.clone(),
                                            shuffle: true,
                                        });
                                    }
                                });
                            });
                        });

                        ui.add_space(24.0);
                        for (idx, track) in album_tracks.iter().enumerate() {
                            let is_active = current_path == Some(track.path.as_str());
                            let row_t = if t >= 0.999 || idx >= 16 {
                                1.0
                            } else {
                                (t * 1.4 - idx as f32 * 0.06).clamp(0.0, 1.0)
                            };
                            let row_dy = 14.0 * (1.0 - row_t);
                            ui.scope(|ui| {
                                ui.set_opacity(t * row_t);
                                if row_dy > 0.1 {
                                    ui.add_space(row_dy * 0.35);
                                }
                                if render_track_row(ui, ctx, track, Some(idx), is_active, covers) {
                                    action = Some(ViewAction::PlayTrack(track.path.clone()));
                                }
                            });
                        }
                        ui.add_space(76.0);
                    });
            });
    });

    action
}

fn paint_vinyl_disc(
    painter: &egui::Painter,
    sleeve_rect: Rect,
    peek_x: f32,
    spin_angle: f32,
    label_tint: Color32,
    opacity: f32,
) {
    let disc_r = 96.0_f32;
    let center = Pos2::new(sleeve_rect.max.x - disc_r + peek_x, sleeve_rect.center().y);
    let a = |alpha: u8| -> u8 { ((alpha as f32) * opacity).round().clamp(0.0, 255.0) as u8 };

    // Soft drop shadow behind disc edge
    painter.circle_filled(
        center + egui::vec2(2.0, 3.0),
        disc_r + 2.0,
        Color32::from_black_alpha(a(90)),
    );
    // Matte vinyl disc body
    painter.circle_filled(center, disc_r, Color32::from_rgba_unmultiplied(20, 20, 24, a(255)));
    painter.circle_stroke(
        center,
        disc_r,
        Stroke::new(1.0_f32, Color32::from_white_alpha(a(22))),
    );

    // Concentric groove rings
    for r in [84.0_f32, 72.0, 60.0, 48.0, 38.0] {
        painter.circle_stroke(
            center,
            r,
            Stroke::new(0.8_f32, Color32::from_white_alpha(a(13))),
        );
    }

    // Rotating specular notch so spin is visible when playing
    for offset in [0.0_f32, std::f32::consts::PI] {
        let ang = spin_angle + offset;
        let dir = egui::vec2(ang.cos(), ang.sin());
        painter.line_segment(
            [center + dir * 42.0, center + dir * 88.0],
            Stroke::new(1.4_f32, Color32::from_white_alpha(a(22))),
        );
    }

    // Miniature #FA2D48 / artwork-tinted center label + spindle hole
    let label_col = Color32::from_rgba_unmultiplied(
        ((label_tint.r() as f32 * 0.5 + 250.0 * 0.5).round()) as u8,
        ((label_tint.g() as f32 * 0.5 + 45.0 * 0.5).round()) as u8,
        ((label_tint.b() as f32 * 0.5 + 72.0 * 0.5).round()) as u8,
        a(245),
    );
    painter.circle_filled(center, 28.0, label_col);
    painter.circle_filled(center, 4.5, Color32::from_rgba_unmultiplied(24, 24, 28, a(255)));
}

fn accent_button(ui: &mut egui::Ui, label: &str, primary: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(118.0, 36.0), Sense::click());
    let fill = if primary {
        if resp.hovered() {
            theme::ACCENT
        } else {
            theme::ACCENT_BRIGHT
        }
    } else if resp.hovered() {
        theme::GLASS_STRONG
    } else {
        theme::GLASS_SOFT
    };
    let _ = Rect::NOTHING;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(18), fill);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(18),
            Stroke::new(1.0_f32, theme::LINE),
            egui::StrokeKind::Middle,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(theme::TEXT_BODY),
        theme::INK,
    );
    resp.clicked()
}

