use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke};

use crate::library_store::{AlbumInfo, ArtistInfo, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant_alpha, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

use super::{
    albums_grid::header_pill_btn, frosted_context_menu_item, paint_crimson_equalizer,
    render_track_row, truncate_chars, ViewAction,
};

pub fn render_songs_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tracks: &[ScannedTrack],
    current_path: Option<&str>,
    is_playing: bool,
    scroll_y: &mut f32,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    Frame::new()
        .inner_margin(Margin::ZERO)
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

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(84.0);
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if header_pill_btn(ui, "⇄  Shuffle", false) {
                        action = Some(ViewAction::PlayAll { shuffle: true });
                    }
                    if header_pill_btn(ui, "▶  Play All", true) {
                        action = Some(ViewAction::PlayAll { shuffle: false });
                    }
                });
            });
            ui.add_space(14.0);

            let avail_w = ui.available_width().max(240.0);
            let gap = 22.0;
            let cols = ((avail_w + gap) / (195.0 + gap)).floor().clamp(2.0, 8.0) as usize;
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
            let card_h = card_w + 42.0;
            let row_h = card_h + gap;
            let total_rows = tracks.len().div_ceil(cols);

            let scroll_out = egui::ScrollArea::vertical()
                .id_salt("songs_grid_scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .vertical_scroll_offset(*scroll_y)
                .auto_shrink([false, false])
                .show_viewport(ui, |ui, viewport| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if total_rows > 0 {
                        let first_row = ((viewport.min.y / row_h).floor().max(0.0) as usize)
                            .min(total_rows);
                        let last_row =
                            ((viewport.max.y / row_h).ceil().max(0.0) as usize + 1).min(total_rows);
                        if first_row > 0 {
                            ui.add_space(first_row as f32 * row_h);
                        }
                        for row_idx in first_row..last_row {
                            let start = row_idx * cols;
                            let end = (start + cols).min(tracks.len());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for (offset, track) in tracks[start..end].iter().enumerate() {
                                    let idx = start + offset;
                                    let is_active = current_path == Some(track.path.as_str());
                                    if let Some(a) = render_song_card(
                                        ui,
                                        ctx,
                                        track,
                                        idx,
                                        card_w,
                                        is_active,
                                        is_playing,
                                        covers,
                                    ) {
                                        action = Some(a);
                                    }
                                }
                            });
                            if row_idx + 1 < total_rows {
                                ui.add_space(gap);
                            }
                        }
                        let trailing_rows = total_rows.saturating_sub(last_row);
                        if trailing_rows > 0 {
                            ui.add_space(trailing_rows as f32 * row_h - gap);
                        }
                    }
                    ui.add_space(96.0);
                });
            *scroll_y = scroll_out.state.offset.y;
        });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_song_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    track: &ScannedTrack,
    idx: usize,
    card_w: f32,
    is_active: bool,
    is_playing: bool,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let total_h = card_w + 42.0;
    let (card_rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, total_h), Sense::click());
    let art_rect = Rect::from_min_size(card_rect.min, egui::vec2(card_w, card_w));
    let hovered = resp.hovered();
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("song_hover"), hovered, 0.16);
    let scale = 1.0 + 0.025 * hover_t;
    let scaled_art = Rect::from_center_size(art_rect.center(), art_rect.size() * scale);

    if hover_t > 0.01 {
        for (expand, y_off, shadow_alpha) in
            [(6.0_f32, 6.0_f32, 0.24_f32), (2.0_f32, 3.0_f32, 0.20_f32)]
        {
            ui.painter().rect_filled(
                scaled_art.expand(expand).translate(egui::vec2(0.0, y_off)),
                theme::RADIUS_CARD + 3.0,
                Color32::from_black_alpha((shadow_alpha * hover_t * 255.0).round() as u8),
            );
        }
    }

    if let Some(tex) = covers.get_or_request_album(
        ctx,
        track.cover_file.as_deref(),
        &track.path,
        &track.album,
        track.album_artist.as_deref().unwrap_or(&track.artist),
        CoverSize::Grid280,
    ) {
        paint_rounded_image(
            ui.painter(),
            scaled_art,
            tex,
            theme::RADIUS_CARD,
            Color32::WHITE,
        );
    } else {
        paint_art_variant_alpha(
            ui.painter(),
            scaled_art,
            ArtVariant::from_str(&track.art),
            theme::RADIUS_CARD,
            1.0,
        );
    }

    let border_col = if is_active {
        theme::ACCENT_BRIGHT
    } else {
        Color32::from_white_alpha((10.0 + 21.0 * hover_t).round() as u8)
    };
    ui.painter().rect_stroke(
        scaled_art,
        theme::RADIUS_CARD,
        Stroke::new(if is_active { 1.6_f32 } else { 1.0_f32 }, border_col),
        egui::StrokeKind::Inside,
    );

    if is_active {
        paint_crimson_equalizer(ui.painter(), ctx, scaled_art, 1.0, is_playing);
    }

    let is_hires = track.bitrate.is_some_and(|b| b > 1500)
        || track.codec.to_lowercase().contains("dsd")
        || track.codec.to_lowercase().contains("24");
    if is_hires {
        let badge_rect = Rect::from_min_size(
            Pos2::new(scaled_art.max.x - 52.0, scaled_art.min.y + 8.0),
            egui::vec2(44.0, 16.0),
        );
        ui.painter().rect_filled(
            badge_rect,
            4.0,
            Color32::from_rgba_unmultiplied(18, 18, 22, 196),
        );
        ui.painter().rect_stroke(
            badge_rect,
            4.0,
            Stroke::new(0.8_f32, Color32::from_white_alpha(40)),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "HI-RES",
            egui::FontId::proportional(8.5),
            Color32::from_white_alpha(230),
        );
    }

    let play_center = Pos2::new(scaled_art.max.x - 26.0, scaled_art.max.y - 26.0);
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            scaled_art,
            theme::RADIUS_CARD,
            Color32::from_black_alpha((44.0 * hover_t).round() as u8),
        );
        ui.painter().circle_filled(
            play_center,
            18.0,
            Color32::from_rgba_unmultiplied(30, 30, 36, (214.0 * hover_t).round() as u8),
        );
        ui.painter().circle_stroke(
            play_center,
            18.0,
            Stroke::new(1.0_f32, Color32::from_white_alpha((54.0 * hover_t).round() as u8)),
        );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(play_center.x - 4.0, play_center.y - 6.5),
                Pos2::new(play_center.x + 7.0, play_center.y),
                Pos2::new(play_center.x - 4.0, play_center.y + 6.5),
            ],
            Color32::from_white_alpha((255.0 * hover_t).round() as u8),
            Stroke::NONE,
        ));
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let max_chars = (card_w / 6.8) as usize;
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 8.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&track.title, max_chars),
        egui::FontId::proportional(theme::TEXT_META),
        if is_active {
            theme::ACCENT_BRIGHT
        } else {
            theme::INK
        },
    );
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 25.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&track.artist, max_chars + 2),
        egui::FontId::proportional(11.5),
        theme::INK_FAINT,
    );

    let mut ctx_action = None;
    resp.context_menu(|ui| {
        ui.style_mut().visuals.window_fill = Color32::from_rgba_unmultiplied(24, 24, 30, 244);
        ui.style_mut().visuals.window_stroke =
            Stroke::new(1.0_f32, Color32::from_white_alpha(28));
        ui.style_mut().visuals.window_corner_radius = egui::CornerRadius::same(12);
        ui.set_min_width(164.0);
        if frosted_context_menu_item(ui, "▶  Play Now") {
            ctx_action = Some(ViewAction::PlaySongAt(idx));
        }
        if frosted_context_menu_item(ui, "⏭  Play Next") {
            ctx_action = Some(ViewAction::PlayNextTrack(track.path.clone()));
        }
        if frosted_context_menu_item(ui, "➕  Add to Queue") {
            ctx_action = Some(ViewAction::AddToQueueTrack(track.path.clone()));
        }
        if frosted_context_menu_item(ui, "💿  Go to Album") {
            ctx_action = Some(ViewAction::GoToAlbum(track.album.clone()));
        }
    });

    if ctx_action.is_some() {
        ctx_action
    } else if resp.clicked() || resp.double_clicked() {
        Some(ViewAction::PlaySongAt(idx))
    } else {
        None
    }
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
        .inner_margin(Margin::ZERO)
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
        .inner_margin(Margin::ZERO)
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
        .inner_margin(Margin::ZERO)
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

