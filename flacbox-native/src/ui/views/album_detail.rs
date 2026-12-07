use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke};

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
    dialog_t: f32,
    origin_card_rect: Option<Rect>,
    origin_cover_rect: Option<Rect>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let t = dialog_t.clamp(0.0, 1.0);
    let panel_rect = ui.available_rect_before_wrap();

    let target_w = (panel_rect.width() - 64.0).clamp(520.0, 920.0);
    let target_h = (panel_rect.height() - 108.0).clamp(420.0, 760.0);
    let target_dialog_rect = Rect::from_center_size(
        Pos2::new(panel_rect.center().x, panel_rect.min.y + 18.0 + target_h * 0.5),
        egui::vec2(target_w, target_h),
    );

    let dialog_rect = if let Some(orig) = origin_card_rect {
        lerp_rect(orig, target_dialog_rect, dialog_t)
    } else {
        target_dialog_rect
    };

    let dialog_radius = 12.0 + (16.0 - 12.0) * t;
    let bg_fill = lerp_color32(
        Color32::from_rgb(0x1E, 0x1E, 0x24),
        Color32::from_rgb(0x1A, 0x1A, 0x1F),
        t,
    );

    // Drop shadow behind morphing dialog
    for (expand, y_off, alpha) in [
        (14.0_f32, 16.0_f32, 0.22_f32),
        (6.0_f32, 8.0_f32, 0.26_f32),
        (2.0_f32, 3.0_f32, 0.24_f32),
    ] {
        ui.painter().rect_filled(
            dialog_rect.expand(expand).translate(egui::vec2(0.0, y_off)),
            CornerRadius::same((dialog_radius + 4.0).round() as u8),
            Color32::from_black_alpha((alpha * t * 255.0).round() as u8),
        );
    }

    // Dialog surface + subtle 1px border
    ui.painter().rect_filled(
        dialog_rect,
        CornerRadius::same(dialog_radius.round() as u8),
        bg_fill,
    );
    ui.painter().rect_stroke(
        dialog_rect,
        CornerRadius::same(dialog_radius.round() as u8),
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, (20.0 * t).round() as u8),
        ),
        egui::StrokeKind::Inside,
    );

    let target_cover_rect = Rect::from_min_size(
        Pos2::new(
            target_dialog_rect.min.x + 28.0,
            target_dialog_rect.min.y + 62.0,
        ),
        egui::vec2(210.0, 210.0),
    );
    let cover_rect = if let Some(orig_c) = origin_cover_rect {
        lerp_rect(orig_c, target_cover_rect, dialog_t)
    } else {
        target_cover_rect
    };

    let content_t = ((dialog_t - 0.30) / 0.70).clamp(0.0, 1.0);
    let content_dy = 10.0 * (1.0 - content_t);

    // Paint morphed cover directly inside dialog clip (zero extra decorative shapes behind it)
    let clipped_painter = ui.painter().with_clip_rect(dialog_rect);
    if let Some(cf) = album.cover_file.as_deref() {
        let size = if t > 0.25 {
            CoverSize::Full720
        } else {
            CoverSize::Grid280
        };
        if let Some(tex) = covers.get_or_request(ctx, cf, size) {
            paint_rounded_image(&clipped_painter, cover_rect, tex, 12.0, Color32::WHITE);
        } else {
            paint_art_variant(
                &clipped_painter,
                cover_rect,
                ArtVariant::from_str(&album.art),
                12.0,
            );
        }
    } else {
        paint_art_variant(
            &clipped_painter,
            cover_rect,
            ArtVariant::from_str(&album.art),
            12.0,
        );
    }

    // Crossfaded Header Actions & Tracklist Reveal
    if content_t > 0.01 {
        let content_rect = dialog_rect
            .shrink2(egui::vec2(28.0, 20.0))
            .translate(egui::vec2(0.0, content_dy));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
            ui.set_clip_rect(dialog_rect);
            ui.set_opacity(content_t);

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

            // Metadata beside the 210x210 cover
            let meta_rect = Rect::from_min_max(
                Pos2::new(
                    target_cover_rect.max.x + 24.0,
                    target_cover_rect.min.y + content_dy,
                ),
                Pos2::new(content_rect.max.x, target_cover_rect.max.y + content_dy),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(meta_rect), |ui| {
                ui.add_space(14.0);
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

            // Scrollable Tracklist below the cover
            let list_rect = Rect::from_min_max(
                Pos2::new(content_rect.min.x, target_cover_rect.max.y + 22.0 + content_dy),
                Pos2::new(content_rect.max.x, dialog_rect.max.y - 14.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (idx, track) in album_tracks.iter().enumerate() {
                            let is_active = current_path == Some(track.path.as_str());
                            if render_track_row(ui, ctx, track, Some(idx), is_active, covers) {
                                action = Some(ViewAction::PlayTrack(track.path.clone()));
                            }
                        }
                        ui.add_space(12.0);
                    });
            });
        });
    }

    action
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
        theme::GLASS
    };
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
