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
    transition_t: f32,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let eased = transition_t.clamp(0.0, 1.0);
    let c = |color: Color32| color.gamma_multiply(eased);
    let panel_rect = ui.available_rect_before_wrap();

    // Grounded full-canvas background (#18181C) fading cleanly over the grid
    ui.painter().rect_filled(
        panel_rect,
        0.0,
        Color32::from_rgba_unmultiplied(0x18, 0x18, 0x1C, (255.0 * eased).round() as u8),
    );

    // Subtle 0.97 -> 1.0 scale settle and +18px -> 0px vertical slide
    let scale = 0.97 + 0.03 * eased;
    let dy = 18.0 * (1.0 - eased);
    let settled_rect =
        Rect::from_center_size(panel_rect.center(), panel_rect.size() * scale)
            .translate(egui::vec2(0.0, dy));

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(settled_rect), |ui| {
        ui.set_clip_rect(panel_rect);
        ui.set_opacity(eased);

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
                                    .color(c(theme::INK_SOFT)),
                            )
                            .clicked()
                        {
                            action = Some(ViewAction::BackToAlbums);
                        }

                        ui.add_space(18.0);
                        ui.horizontal(|ui| {
                            let (art_rect, _) =
                                ui.allocate_exact_size(egui::vec2(210.0, 210.0), Sense::hover());
                            if let Some(cf) = album.cover_file.as_deref() {
                                if let Some(tex) =
                                    covers.get_or_request(ctx, cf, CoverSize::Full720)
                                {
                                    paint_rounded_image(
                                        ui.painter(),
                                        art_rect,
                                        tex,
                                        12.0,
                                        Color32::from_white_alpha((255.0 * eased).round() as u8),
                                    );
                                } else {
                                    paint_art_variant_alpha(
                                        ui.painter(),
                                        art_rect,
                                        ArtVariant::from_str(&album.art),
                                        12.0,
                                        eased,
                                    );
                                }
                            } else {
                                paint_art_variant_alpha(
                                    ui.painter(),
                                    art_rect,
                                    ArtVariant::from_str(&album.art),
                                    12.0,
                                    eased,
                                );
                            }

                            ui.add_space(24.0);
                            ui.vertical(|ui| {
                                ui.add_space(16.0);
                                ui.label(
                                    RichText::new(&album.title)
                                        .size(theme::TEXT_HERO)
                                        .strong()
                                        .color(c(theme::INK)),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(&album.artist)
                                        .size(theme::TEXT_SECTION)
                                        .color(c(theme::INK_SOFT)),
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
                                    .color(c(theme::INK_DIM)),
                                );
                                ui.add_space(18.0);
                                ui.horizontal(|ui| {
                                    if accent_button(ui, "▶  Play", true, eased) {
                                        action = Some(ViewAction::PlayAlbum {
                                            album: album.title.clone(),
                                            shuffle: false,
                                        });
                                    }
                                    ui.add_space(10.0);
                                    if accent_button(ui, "⇄  Shuffle", false, eased) {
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
                            if render_track_row(ui, ctx, track, Some(idx), is_active, covers) {
                                action = Some(ViewAction::PlayTrack(track.path.clone()));
                            }
                        }
                        ui.add_space(76.0);
                    });
            });
    });

    action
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
