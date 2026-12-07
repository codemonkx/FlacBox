use egui::{CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke};

use crate::library_store::{format_duration, AlbumInfo, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

use super::{render_track_row, ViewAction};

pub fn render_album_detail(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    album: &AlbumInfo,
    album_tracks: &[&ScannedTrack],
    current_path: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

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
                        if let Some(cf) = album.cover_file.as_deref() {
                            if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Full720) {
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

                        ui.add_space(24.0);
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
                        if render_track_row(ui, ctx, track, Some(idx), is_active, covers) {
                            action = Some(ViewAction::PlayTrack(track.path.clone()));
                        }
                    }
                    ui.add_space(76.0);
                });
        });

    action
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

