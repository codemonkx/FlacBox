use egui::{Frame, Margin, Pos2, Rect, RichText, Sense, Stroke};

use crate::library_store::{AlbumInfo, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

use super::{render_track_row, truncate_chars, ViewAction};

pub fn render_recently_added(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tracks: &[ScannedTrack],
    albums: &[AlbumInfo],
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
                    ui.label(
                        RichText::new("Recently Added")
                            .size(theme::TEXT_PAGE)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(14.0);

                    // Stats row
                    ui.horizontal(|ui| {
                        stat_card(ui, "LOCAL TRACKS", &format!("{} files", tracks.len()));
                        ui.add_space(12.0);
                        stat_card(ui, "LOCAL ALBUMS", &format!("{} albums", albums.len()));
                    });

                    ui.add_space(22.0);
                    ui.label(
                        RichText::new("Albums")
                            .size(theme::TEXT_SECTION)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(12.0);

                    let recent_albums: Vec<&AlbumInfo> = albums.iter().take(20).collect();
                    if let Some(a) = render_album_grid_slice(ui, ctx, &recent_albums, covers) {
                        action = Some(a);
                    }

                    ui.add_space(22.0);
                    ui.label(
                        RichText::new("Recently Imported")
                            .size(theme::TEXT_SECTION)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(10.0);

                    for track in tracks.iter().take(25) {
                        let is_active = current_path == Some(track.path.as_str());
                        if render_track_row(ui, ctx, track, None, is_active, covers) {
                            action = Some(ViewAction::PlayTrack(track.path.clone()));
                        }
                    }
                });
        });

    action
}

pub fn render_albums_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    albums: &[AlbumInfo],
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    Frame::new()
        .inner_margin(Margin::symmetric(28, 24))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Albums")
                        .size(theme::TEXT_PAGE)
                        .strong()
                        .color(theme::INK),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("{} albums", albums.len()))
                        .size(theme::TEXT_BODY)
                        .color(theme::INK_FAINT),
                );
            });
            ui.add_space(16.0);

            let avail_w = ui.available_width().max(240.0);
            let gap = 14.0;
            let cols = ((avail_w + gap) / (156.0 + gap)).floor().clamp(3.0, 10.0) as usize;
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(76.0);
            let row_h = card_w + 42.0 + gap;
            let num_rows = albums.len().div_ceil(cols);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show_rows(ui, row_h, num_rows, |ui, row_range| {
                    for row_idx in row_range {
                        let start = row_idx * cols;
                        let end = (start + cols).min(albums.len());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for album in &albums[start..end] {
                                if let Some(a) = render_album_card(ui, ctx, album, card_w, covers) {
                                    action = Some(a);
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                });
        });

    action
}

fn render_album_grid_slice(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    albums: &[&AlbumInfo],
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let avail_w = ui.available_width().max(240.0);
    let gap = 14.0;
    let cols = ((avail_w + gap) / (156.0 + gap)).floor().clamp(3.0, 10.0) as usize;
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(76.0);

    for chunk in albums.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for album in chunk {
                if let Some(a) = render_album_card(ui, ctx, album, card_w, covers) {
                    action = Some(a);
                }
            }
        });
        ui.add_space(gap);
    }
    action
}

fn render_album_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    album: &AlbumInfo,
    card_w: f32,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let total_h = card_w + 40.0;
    let (card_rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, total_h), Sense::click());
    let art_rect = Rect::from_min_size(card_rect.min, egui::vec2(card_w, card_w));

    if let Some(cf) = album.cover_file.as_deref() {
        if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Grid280) {
            paint_rounded_image(
                ui.painter(),
                art_rect,
                tex,
                theme::RADIUS_CARD,
                theme::INK,
            );
        } else {
            paint_art_variant(
                ui.painter(),
                art_rect,
                ArtVariant::from_str(&album.art),
                theme::RADIUS_CARD,
            );
        }
    } else {
        paint_art_variant(
            ui.painter(),
            art_rect,
            ArtVariant::from_str(&album.art),
            theme::RADIUS_CARD,
        );
    }

    // Hover play button overlay
    let mut play_clicked = false;
    if resp.hovered() {
        ui.painter().rect_filled(
            art_rect,
            theme::RADIUS_CARD,
            egui::Color32::from_black_alpha(65),
        );
        let play_center = Pos2::new(art_rect.max.x - 20.0, art_rect.max.y - 20.0);
        ui.painter()
            .circle_filled(play_center, 14.0, theme::ACCENT_BRIGHT);
        ui.painter().text(
            play_center,
            egui::Align2::CENTER_CENTER,
            "▶",
            egui::FontId::proportional(11.0),
            theme::INK,
        );
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.clicked() && pos.distance(play_center) <= 16.0 {
                play_clicked = true;
            }
        }
    }

    let max_chars = (card_w / 6.8) as usize;
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 8.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&album.title, max_chars),
        egui::FontId::proportional(theme::TEXT_META),
        theme::INK,
    );
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 24.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&format!("{} • {}", album.artist, album.codec), max_chars + 2),
        egui::FontId::proportional(11.0),
        theme::INK_FAINT,
    );

    if play_clicked {
        Some(ViewAction::PlayAlbum {
            album: album.title.clone(),
            shuffle: false,
        })
    } else if resp.clicked() {
        Some(ViewAction::OpenAlbum(album.title.clone()))
    } else {
        None
    }
}

fn stat_card(ui: &mut egui::Ui, label: &str, value: &str) {
    Frame::new()
        .fill(theme::GLASS_SOFT)
        .stroke(Stroke::new(1.0_f32, theme::LINE))
        .corner_radius(theme::card_rounding())
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_min_width(220.0);
            ui.label(
                RichText::new(label)
                    .size(theme::TEXT_MICRO)
                    .strong()
                    .color(theme::INK_FAINT),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(value)
                    .size(theme::TEXT_SECTION)
                    .strong()
                    .color(theme::INK),
            );
        });
}

