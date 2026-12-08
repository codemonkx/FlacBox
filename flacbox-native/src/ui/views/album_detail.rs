use egui::{Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke};

use crate::library_store::{format_duration, AlbumInfo, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant_alpha, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

use super::{render_track_row, ViewAction};

pub fn render_album_detail(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    album: &AlbumInfo,
    album_tracks: &[&ScannedTrack],
    current_path: Option<&str>,
    origin_rect: Option<Rect>,
    eased_t: f32,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let eased = eased_t.clamp(0.0, 1.0);
    let header_t = ((eased - 0.15) / 0.85).clamp(0.0, 1.0);
    let tracks_t = ((eased - 0.25) / 0.75).clamp(0.0, 1.0);
    let hc = |color: Color32| color.gamma_multiply(header_t);
    let panel_rect = ui.available_rect_before_wrap();

    // Grounded full-canvas background (#18181C) fading cleanly over the grid
    ui.painter().rect_filled(
        panel_rect,
        0.0,
        Color32::from_rgba_unmultiplied(0x18, 0x18, 0x1C, (255.0 * eased).round() as u8),
    );

    let mut target_cover_rect = Rect::NOTHING;

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel_rect), |ui| {
        ui.set_clip_rect(panel_rect);

        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(28, 24))
                    .show(ui, |ui| {
                        ui.scope(|ui| {
                            ui.set_opacity(header_t);
                            if ui
                                .button(
                                    RichText::new("‹ Albums")
                                        .size(theme::TEXT_BODY)
                                        .color(hc(theme::INK_SOFT)),
                                )
                                .clicked()
                            {
                                action = Some(ViewAction::BackToAlbums);
                            }
                        });

                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            let (art_rect, _) =
                                ui.allocate_exact_size(egui::vec2(210.0, 210.0), Sense::hover());
                            target_cover_rect = art_rect;

                            ui.add_space(24.0 + 18.0 * (1.0 - header_t));
                            ui.scope(|ui| {
                                ui.set_opacity(header_t);
                                ui.vertical(|ui| {
                                    ui.add_space(16.0);
                                    ui.label(
                                        RichText::new(&album.title)
                                            .size(theme::TEXT_HERO)
                                            .strong()
                                            .color(hc(theme::INK)),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(&album.artist)
                                            .size(theme::TEXT_SECTION)
                                            .color(hc(theme::INK_SOFT)),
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
                                        .color(hc(theme::INK_DIM)),
                                    );
                                    ui.add_space(18.0);
                                    ui.horizontal(|ui| {
                                        if accent_button(ui, "▶  Play", true, header_t) {
                                            action = Some(ViewAction::PlayAlbum {
                                                album: album.title.clone(),
                                                shuffle: false,
                                            });
                                        }
                                        ui.add_space(10.0);
                                        if accent_button(ui, "⇄  Shuffle", false, header_t) {
                                            action = Some(ViewAction::PlayAlbum {
                                                album: album.title.clone(),
                                                shuffle: true,
                                            });
                                        }
                                    });
                                });
                            });
                        });

                        ui.add_space(24.0 + 16.0 * (1.0 - tracks_t));
                        ui.scope(|ui| {
                            ui.set_opacity(tracks_t);
                            for (idx, track) in album_tracks.iter().enumerate() {
                                let is_active = current_path == Some(track.path.as_str());
                                if render_track_row(ui, ctx, track, Some(idx), is_active, covers) {
                                    action = Some(ViewAction::PlayTrack(track.path.clone()));
                                }
                            }
                        });
                        ui.add_space(76.0);
                    });
            });
    });

    // Shared-element hero cover morphing between grid thumbnail rect and detail header rect
    if target_cover_rect != Rect::NOTHING {
        let hero_rect = match origin_rect {
            Some(orig) => lerp_rect(orig, target_cover_rect, eased),
            None => target_cover_rect,
        };
        let hero_radius = 10.0 + 2.0 * eased;
        let cover_alpha = if origin_rect.is_some() { 1.0 } else { eased };
        let hero_painter = ui.painter().with_clip_rect(panel_rect);

        if let Some(tex) = covers.get_or_request_album(
            ctx,
            album.cover_file.as_deref(),
            &album.first_track_path,
            &album.title,
            &album.artist,
            CoverSize::Full720,
        ) {
            paint_rounded_image(
                &hero_painter,
                hero_rect,
                tex,
                hero_radius,
                Color32::from_white_alpha((255.0 * cover_alpha).round() as u8),
            );
        } else {
            paint_art_variant_alpha(
                &hero_painter,
                hero_rect,
                ArtVariant::from_str(&album.art),
                hero_radius,
                cover_alpha,
            );
        }
    }

    action
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let min = egui::Pos2::new(
        a.min.x + (b.min.x - a.min.x) * t,
        a.min.y + (b.min.y - a.min.y) * t,
    );
    let max = egui::Pos2::new(
        a.max.x + (b.max.x - a.max.x) * t,
        a.max.y + (b.max.y - a.max.y) * t,
    );
    Rect::from_min_max(min, max)
}

fn accent_button(ui: &mut egui::Ui, label: &str, primary: bool, alpha: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(118.0, 36.0), Sense::click());
    let c = |color: Color32| color.gamma_multiply(alpha);
    let fill = if primary {
        if resp.hovered() {
            theme::ACCENT
        } else {
            theme::ACCENT_BRIGHT
        }
    } else if resp.hovered() {
        theme::GLASS_STRONG
    } else {
        theme::GLASS
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(18), c(fill));
    if !primary {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(18),
            Stroke::new(1.0_f32, c(theme::LINE)),
            egui::StrokeKind::Middle,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(theme::TEXT_BODY),
        c(theme::INK),
    );
    resp.clicked()
}
