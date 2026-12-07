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
    hidden_album: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::symmetric(28, 24))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Recently Added")
                                    .size(theme::TEXT_PAGE)
                                    .strong()
                                    .color(theme::INK),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} Albums · {} Tracks · Bit-Perfect Lossless",
                                    albums.len(),
                                    tracks.len()
                                ))
                                .size(13.5)
                                .color(theme::INK_DIM),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            if header_pill_btn(ui, "⇄  Shuffle", false) {
                                action = Some(ViewAction::PlayAll { shuffle: true });
                            }
                            if header_pill_btn(ui, "▶  Play All", true) {
                                action = Some(ViewAction::PlayAll { shuffle: false });
                            }
                        });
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
                    if let Some(a) =
                        render_album_grid_slice(ui, ctx, &recent_albums, hidden_album, covers)
                    {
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
                    ui.add_space(76.0);
                });
        });

    action
}

pub fn render_albums_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    albums: &[AlbumInfo],
    hidden_album: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    Frame::new()
        .inner_margin(Margin {
            left: 28,
            right: 28,
            top: 24,
            bottom: 0,
        })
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
                .show_rows(ui, row_h, num_rows + 1, |ui, row_range| {
                    for row_idx in row_range {
                        if row_idx >= num_rows {
                            ui.add_space(76.0);
                            continue;
                        }
                        let start = row_idx * cols;
                        let end = (start + cols).min(albums.len());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for album in &albums[start..end] {
                                if let Some(a) = render_album_card(
                                    ui,
                                    ctx,
                                    album,
                                    card_w,
                                    hidden_album,
                                    covers,
                                ) {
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
    hidden_album: Option<&str>,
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
                if let Some(a) =
                    render_album_card(ui, ctx, album, card_w, hidden_album, covers)
                {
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
    hidden_album: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let total_h = card_w + 42.0;
    let (card_rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, total_h), Sense::click());
    let art_rect = Rect::from_min_size(card_rect.min, egui::vec2(card_w, card_w));
    if hidden_album == Some(album.title.as_str()) {
        return None;
    }
    let hovered = resp.hovered();

    // Soft ambient shadow on hover
    if hovered {
        for (expand, y_off, alpha) in [(6.0_f32, 6.0_f32, 0.24_f32), (2.0_f32, 3.0_f32, 0.20_f32)] {
            ui.painter().rect_filled(
                art_rect.expand(expand).translate(egui::vec2(0.0, y_off)),
                theme::RADIUS_CARD + 3.0,
                egui::Color32::from_black_alpha((alpha * 255.0).round() as u8),
            );
        }
    }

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

    // Subtle HI-RES badge in top-right corner for high-res albums
    if album.is_hires {
        let badge_rect = Rect::from_min_size(
            Pos2::new(art_rect.max.x - 52.0, art_rect.min.y + 8.0),
            egui::vec2(44.0, 16.0),
        );
        ui.painter().rect_filled(
            badge_rect,
            4.0,
            egui::Color32::from_rgba_unmultiplied(18, 18, 22, 196),
        );
        ui.painter().rect_stroke(
            badge_rect,
            4.0,
            Stroke::new(0.8_f32, egui::Color32::from_white_alpha(40)),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "HI-RES",
            egui::FontId::proportional(8.5),
            egui::Color32::from_white_alpha(230),
        );
    }

    // Hover bottom-left frosted circular Play overlay (36x36px)
    let mut play_clicked = false;
    if hovered {
        ui.painter().rect_filled(
            art_rect,
            theme::RADIUS_CARD,
            egui::Color32::from_black_alpha(48),
        );
        let play_center = Pos2::new(art_rect.min.x + 26.0, art_rect.max.y - 26.0);
        ui.painter().circle_filled(
            play_center,
            18.0,
            egui::Color32::from_rgba_unmultiplied(30, 30, 36, 210),
        );
        ui.painter().circle_stroke(
            play_center,
            18.0,
            Stroke::new(1.0_f32, egui::Color32::from_white_alpha(48)),
        );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(play_center.x - 4.0, play_center.y - 6.5),
                Pos2::new(play_center.x + 7.0, play_center.y),
                Pos2::new(play_center.x - 4.0, play_center.y + 6.5),
            ],
            egui::Color32::WHITE,
            Stroke::NONE,
        ));
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.clicked() && pos.distance(play_center) <= 20.0 {
                play_clicked = true;
            }
        }
    }

    let display_title = clean_album_display_title(&album.title);
    let max_chars = (card_w / 6.8) as usize;
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 8.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&display_title, max_chars),
        egui::FontId::proportional(theme::TEXT_META),
        theme::INK,
    );
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 25.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&album.artist, max_chars + 2),
        egui::FontId::proportional(11.5),
        theme::INK_FAINT,
    );

    if play_clicked {
        Some(ViewAction::PlayAlbum {
            album: album.title.clone(),
            shuffle: false,
        })
    } else if resp.clicked() {
        Some(ViewAction::OpenAlbum {
            album: album.title.clone(),
            card_rect,
            cover_rect: art_rect,
        })
    } else {
        None
    }
}

fn clean_album_display_title(raw: &str) -> String {
    let mut out = raw.trim().to_string();
    for suffix in [
        "(Original Motion Picture Soundtrack)",
        "[Original Motion Picture Soundtrack]",
        "(Original Background Score)",
        "[Original Background Score]",
        "(Original Soundtrack)",
        "- Original Motion Picture Soundtrack",
    ] {
        if let Some(idx) = out.to_lowercase().find(&suffix.to_lowercase()) {
            let mut trimmed = out[..idx].to_string();
            trimmed.push_str(&out[idx + suffix.len()..]);
            out = trimmed.trim().to_string();
        }
    }
    out
}

fn header_pill_btn(ui: &mut egui::Ui, label: &str, primary: bool) -> bool {
    let w = if primary { 104.0 } else { 98.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
    let fill = if primary {
        if resp.hovered() {
            egui::Color32::from_rgb(0xFF, 0x3B, 0x56)
        } else {
            egui::Color32::from_rgb(0xFA, 0x2D, 0x48)
        }
    } else if resp.hovered() {
        egui::Color32::from_white_alpha(34)
    } else {
        egui::Color32::from_white_alpha(20)
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(16), fill);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(16),
            Stroke::new(1.0_f32, egui::Color32::from_white_alpha(24)),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.5),
        egui::Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

