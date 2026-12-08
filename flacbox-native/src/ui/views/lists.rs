use egui::{CornerRadius, Frame, Margin, RichText, Sense, Stroke};

use crate::library_store::{AlbumInfo, ArtistInfo, ScannedTrack};
use crate::ui::album_art::CoverTextureCache;
use crate::ui::theme;

use super::{render_track_row, ViewAction};

pub fn render_songs_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tracks: &[ScannedTrack],
    current_path: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    Frame::new()
        .inner_margin(Margin::symmetric(32, 24))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Songs")
                        .size(theme::TEXT_PAGE)
                        .strong()
                        .color(theme::INK),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("{} tracks", tracks.len()))
                        .size(theme::TEXT_BODY)
                        .color(theme::INK_FAINT),
                );
            });
            ui.add_space(14.0);

            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show_rows(ui, 44.0, tracks.len() + 1, |ui, row_range| {
                    for idx in row_range {
                        if idx >= tracks.len() {
                            ui.add_space(76.0);
                            continue;
                        }
                        let track = &tracks[idx];
                        let is_active = current_path == Some(track.path.as_str());
                        if render_track_row(ui, ctx, track, None, is_active, covers) {
                            action = Some(ViewAction::PlayTrack(track.path.clone()));
                        }
                    }
                });
        });

    action
}

pub fn render_artists_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    artists: &[ArtistInfo],
    tracks: &[ScannedTrack],
    selected_artist: Option<&str>,
    current_path: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let active_artist = selected_artist.or_else(|| artists.first().map(|a| a.name.as_str()));

    Frame::new()
        .inner_margin(Margin::symmetric(32, 24))
        .show(ui, |ui| {
            ui.label(
                RichText::new("Artists")
                    .size(theme::TEXT_PAGE)
                    .strong()
                    .color(theme::INK),
            );
            ui.add_space(14.0);

            ui.horizontal_top(|ui| {
                // Left artist column
                let list_w = 240.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(list_w, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("artists_left")
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .auto_shrink([false, false])
                            .show_rows(ui, 38.0, artists.len(), |ui, row_range| {
                                for idx in row_range {
                                    let artist = &artists[idx];
                                    let selected = active_artist == Some(artist.name.as_str());
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(list_w - 8.0, 36.0),
                                        Sense::click(),
                                    );
                                    if selected {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(8),
                                            theme::GLASS_STRONG,
                                        );
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(8),
                                            theme::GLASS_SOFT,
                                        );
                                    }
                                    ui.painter().text(
                                        egui::Pos2::new(rect.min.x + 12.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &artist.name,
                                        egui::FontId::proportional(theme::TEXT_BODY),
                                        if selected { theme::INK } else { theme::INK_DIM },
                                    );
                                    if resp.clicked() {
                                        action = Some(ViewAction::SelectArtist(artist.name.clone()));
                                    }
                                }
                            });
                    },
                );

                ui.add_space(16.0);

                // Right tracks column for selected artist
                ui.vertical(|ui| {
                    if let Some(name) = active_artist {
                        ui.label(
                            RichText::new(name)
                                .size(theme::TEXT_SECTION)
                                .strong()
                                .color(theme::INK),
                        );
                        ui.add_space(10.0);

                        let matching: Vec<&ScannedTrack> = tracks
                            .iter()
                            .filter(|t| {
                                let a = t.album_artist.as_deref().unwrap_or(&t.artist);
                                a.eq_ignore_ascii_case(name) || t.artist.eq_ignore_ascii_case(name)
                            })
                            .collect();

                        egui::ScrollArea::vertical()
                            .id_salt("artists_right")
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .auto_shrink([false, false])
                            .show_rows(ui, 46.0, matching.len() + 1, |ui, row_range| {
                                for idx in row_range {
                                    if idx >= matching.len() {
                                        ui.add_space(76.0);
                                        continue;
                                    }
                                    let track = matching[idx];
                                    let is_active = current_path == Some(track.path.as_str());
                                    if render_track_row(ui, ctx, track, None, is_active, covers) {
                                        action = Some(ViewAction::PlayTrack(track.path.clone()));
                                    }
                                }
                            });
                    }
                });
            });
        });

    action
}

pub fn render_search_results(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    query: &str,
    tracks: &[ScannedTrack],
    albums: &[AlbumInfo],
    current_path: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let q = query.trim().to_lowercase();

    let matching_albums: Vec<&AlbumInfo> = albums
        .iter()
        .filter(|a| a.title.to_lowercase().contains(&q) || a.artist.to_lowercase().contains(&q))
        .take(12)
        .collect();
    let matching_tracks: Vec<&ScannedTrack> = tracks
        .iter()
        .filter(|t| {
            t.title.to_lowercase().contains(&q)
                || t.artist.to_lowercase().contains(&q)
                || t.album.to_lowercase().contains(&q)
        })
        .collect();

    Frame::new()
        .inner_margin(Margin::symmetric(32, 24))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Search: “{query}”"))
                        .size(theme::TEXT_PAGE)
                        .strong()
                        .color(theme::INK),
                );
                ui.add_space(12.0);
                if ui.button("Clear").clicked() {
                    action = Some(ViewAction::ClearSearch);
                }
            });
            ui.add_space(14.0);

            if !matching_albums.is_empty() {
                ui.label(
                    RichText::new("Matching Albums")
                        .size(theme::TEXT_SECTION)
                        .strong()
                        .color(theme::INK),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for album in matching_albums {
                        let btn = egui::Button::new(format!("{} — {}", album.title, album.artist))
                            .corner_radius(CornerRadius::same(8))
                            .stroke(Stroke::new(1.0_f32, theme::LINE));
                        if ui.add(btn).clicked() {
                            action = Some(ViewAction::OpenAlbum {
                                album: album.title.clone(),
                                origin_rect: None,
                            });
                        }
                    }
                });
                ui.add_space(16.0);
            }

            ui.label(
                RichText::new(format!("Matching Tracks ({})", matching_tracks.len()))
                    .size(theme::TEXT_SECTION)
                    .strong()
                    .color(theme::INK),
            );
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, false])
                .show_rows(ui, 46.0, matching_tracks.len() + 1, |ui, row_range| {
                    for idx in row_range {
                        if idx >= matching_tracks.len() {
                            ui.add_space(76.0);
                            continue;
                        }
                        let track = matching_tracks[idx];
                        let is_active = current_path == Some(track.path.as_str());
                        if render_track_row(ui, ctx, track, None, is_active, covers) {
                            action = Some(ViewAction::PlayTrack(track.path.clone()));
                        }
                    }
                });
        });

    action
}

pub fn render_favorites_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tracks: &[ScannedTrack],
    current_path: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    Frame::new()
        .inner_margin(Margin::symmetric(32, 24))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Favorites")
                        .size(theme::TEXT_PAGE)
                        .strong()
                        .color(theme::INK),
                );
                ui.add_space(10.0);
                ui.label(
                    RichText::new(format!("{} tracks", tracks.len()))
                        .size(theme::TEXT_BODY)
                        .color(theme::INK_FAINT),
                );
            });
            ui.add_space(14.0);

            if tracks.is_empty() {
                ui.add_space(40.0);
                ui.label(
                    RichText::new("No favorite tracks yet — click the ♥ icon on the player pill to save favorites.")
                        .size(theme::TEXT_BODY)
                        .color(theme::INK_FAINT),
                );
            } else {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show_rows(ui, 44.0, tracks.len() + 1, |ui, row_range| {
                        for idx in row_range {
                            if idx >= tracks.len() {
                                ui.add_space(76.0);
                                continue;
                            }
                            let track = &tracks[idx];
                            let is_active = current_path == Some(track.path.as_str());
                            if render_track_row(ui, ctx, track, None, is_active, covers) {
                                action = Some(ViewAction::PlayTrack(track.path.clone()));
                            }
                        }
                    });
            }
        });

    action
}

