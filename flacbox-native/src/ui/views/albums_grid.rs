use egui::{Color32, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke};

use crate::library_store::{AlbumInfo, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant_alpha, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

use super::{
    frosted_context_menu_item, paint_crimson_equalizer, render_track_row, truncate_chars,
    ViewAction,
};

#[allow(clippy::too_many_arguments)]
pub fn render_recently_added(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    tracks: &[ScannedTrack],
    albums: &[AlbumInfo],
    current_path: Option<&str>,
    active_album: Option<&str>,
    is_playing: bool,
    hidden_album: Option<&str>,
    scroll_y: &mut f32,
    lock_scroll: bool,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    let scroll_out = egui::ScrollArea::vertical()
        .id_salt("recently_added_scroll")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .vertical_scroll_offset(*scroll_y)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            Frame::new()
                .inner_margin(Margin::ZERO)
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

                    ui.add_space(22.0);
                    ui.label(
                        RichText::new("Albums")
                            .size(theme::TEXT_SECTION)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(12.0);

                    let recent_albums: Vec<&AlbumInfo> = albums.iter().take(20).collect();
                    if let Some(a) = render_album_grid_slice(
                        ui,
                        ctx,
                        &recent_albums,
                        active_album,
                        is_playing,
                        hidden_album,
                        covers,
                    ) {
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
                    ui.add_space(96.0);
                });
        });

    if !lock_scroll {
        *scroll_y = scroll_out.state.offset.y;
    }

    action
}

#[allow(clippy::too_many_arguments)]
pub fn render_albums_view(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    albums: &[AlbumInfo],
    active_album: Option<&str>,
    is_playing: bool,
    hidden_album: Option<&str>,
    scroll_y: &mut f32,
    lock_scroll: bool,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;

    Frame::new()
        .inner_margin(Margin::ZERO)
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
            let gap = 22.0;
            let cols = ((avail_w + gap) / (195.0 + gap)).floor().clamp(2.0, 8.0) as usize;
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
            let card_h = card_w + 42.0;
            let row_h = card_h + gap;
            let total_rows = albums.len().div_ceil(cols);

            let scroll_out = egui::ScrollArea::vertical()
                .id_salt("albums_grid_scroll")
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
                            let end = (start + cols).min(albums.len());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = gap;
                                for album in &albums[start..end] {
                                    if let Some(a) = render_album_card(
                                        ui,
                                        ctx,
                                        album,
                                        card_w,
                                        active_album == Some(album.title.as_str()),
                                        is_playing,
                                        hidden_album == Some(album.title.as_str()),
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
            if !lock_scroll {
                *scroll_y = scroll_out.state.offset.y;
            }
        });

    action
}

fn render_album_grid_slice(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    albums: &[&AlbumInfo],
    active_album: Option<&str>,
    is_playing: bool,
    hidden_album: Option<&str>,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let mut action = None;
    let avail_w = ui.available_width().max(240.0);
    let gap = 22.0;
    let cols = ((avail_w + gap) / (195.0 + gap)).floor().clamp(2.0, 8.0) as usize;
    let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);

    for chunk in albums.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for album in chunk {
                if let Some(a) = render_album_card(
                    ui,
                    ctx,
                    album,
                    card_w,
                    active_album == Some(album.title.as_str()),
                    is_playing,
                    hidden_album == Some(album.title.as_str()),
                    covers,
                ) {
                    action = Some(a);
                }
            }
        });
        ui.add_space(gap);
    }
    action
}

#[allow(clippy::too_many_arguments)]
fn render_album_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    album: &AlbumInfo,
    card_w: f32,
    is_active: bool,
    is_playing: bool,
    hide_cover: bool,
    covers: &mut CoverTextureCache,
) -> Option<ViewAction> {
    let total_h = card_w + 42.0;
    let (card_rect, resp) = ui.allocate_exact_size(egui::vec2(card_w, total_h), Sense::click());
    let art_rect = Rect::from_min_size(card_rect.min, egui::vec2(card_w, card_w));
    let hovered = resp.hovered();
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("album_hover"), hovered, 0.16);
    let scale = 1.0 + 0.025 * hover_t;
    let scaled_art = Rect::from_center_size(art_rect.center(), art_rect.size() * scale);
    let alpha = ui.opacity();
    let c = |color: Color32| color.gamma_multiply(alpha);

    // Soft ambient shadow on hover
    if hover_t > 0.01 && !hide_cover {
        for (expand, y_off, shadow_alpha) in
            [(6.0_f32, 6.0_f32, 0.24_f32), (2.0_f32, 3.0_f32, 0.20_f32)]
        {
            ui.painter().rect_filled(
                scaled_art.expand(expand).translate(egui::vec2(0.0, y_off)),
                theme::RADIUS_CARD + 3.0,
                Color32::from_black_alpha((shadow_alpha * hover_t * alpha * 255.0).round() as u8),
            );
        }
    }

    if !hide_cover {
        if let Some(tex) = covers.get_or_request_album(
            ctx,
            album.cover_file.as_deref(),
            &album.first_track_path,
            &album.title,
            &album.artist,
            CoverSize::Grid280,
        ) {
            paint_rounded_image(
                ui.painter(),
                scaled_art,
                tex,
                theme::RADIUS_CARD,
                Color32::from_white_alpha((255.0 * alpha).round() as u8),
            );
        } else {
            paint_art_variant_alpha(
                ui.painter(),
                scaled_art,
                ArtVariant::from_str(&album.art),
                theme::RADIUS_CARD,
                alpha,
            );
        }

        // Subtle cover border that brightens on hover (rgba(255, 255, 255, 0.12))
        let border_col = if is_active {
            theme::ACCENT_BRIGHT.gamma_multiply(alpha)
        } else {
            Color32::from_white_alpha(((10.0 + 21.0 * hover_t) * alpha).round() as u8)
        };
        ui.painter().rect_stroke(
            scaled_art,
            theme::RADIUS_CARD,
            Stroke::new(if is_active { 1.6_f32 } else { 1.0_f32 }, border_col),
            egui::StrokeKind::Inside,
        );

        if is_active {
            paint_crimson_equalizer(ui.painter(), ctx, scaled_art, alpha, is_playing);
        }

        // Subtle HI-RES badge in top-right corner for high-res albums
        if album.is_hires {
            let badge_rect = Rect::from_min_size(
                Pos2::new(scaled_art.max.x - 52.0, scaled_art.min.y + 8.0),
                egui::vec2(44.0, 16.0),
            );
            ui.painter().rect_filled(
                badge_rect,
                4.0,
                c(Color32::from_rgba_unmultiplied(18, 18, 22, 196)),
            );
            ui.painter().rect_stroke(
                badge_rect,
                4.0,
                Stroke::new(0.8_f32, c(Color32::from_white_alpha(40))),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "HI-RES",
                egui::FontId::proportional(8.5),
                c(Color32::from_white_alpha(230)),
            );
        }
    }

    // Hover bottom-right frosted circular Play overlay (36x36px)
    let mut play_clicked = false;
    let play_center = Pos2::new(scaled_art.max.x - 26.0, scaled_art.max.y - 26.0);
    if hover_t > 0.01 {
        let ha = hover_t * alpha;
        ui.painter().rect_filled(
            scaled_art,
            theme::RADIUS_CARD,
            Color32::from_black_alpha((44.0 * ha).round() as u8),
        );
        ui.painter().circle_filled(
            play_center,
            18.0,
            Color32::from_rgba_unmultiplied(30, 30, 36, (214.0 * ha).round() as u8),
        );
        ui.painter().circle_stroke(
            play_center,
            18.0,
            Stroke::new(1.0_f32, Color32::from_white_alpha((54.0 * ha).round() as u8)),
        );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(play_center.x - 4.0, play_center.y - 6.5),
                Pos2::new(play_center.x + 7.0, play_center.y),
                Pos2::new(play_center.x - 4.0, play_center.y + 6.5),
            ],
            Color32::from_white_alpha((255.0 * ha).round() as u8),
            Stroke::NONE,
        ));
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if let Some(pos) = resp.interact_pointer_pos()
            && resp.clicked() && pos.distance(play_center) <= 20.0 {
                play_clicked = true;
            }
    }

    let display_title = clean_album_display_title(&album.title);
    let max_chars = (card_w / 6.8) as usize;
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 8.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&display_title, max_chars),
        egui::FontId::proportional(theme::TEXT_META),
        c(theme::INK),
    );
    ui.painter().text(
        Pos2::new(card_rect.min.x, art_rect.max.y + 25.0),
        egui::Align2::LEFT_TOP,
        truncate_chars(&album.artist, max_chars + 2),
        egui::FontId::proportional(11.5),
        c(theme::INK_FAINT),
    );

    let mut ctx_action = None;
    resp.context_menu(|ui| {
        ui.style_mut().visuals.window_fill = Color32::from_rgba_unmultiplied(24, 24, 30, 244);
        ui.style_mut().visuals.window_stroke =
            Stroke::new(1.0_f32, Color32::from_white_alpha(28));
        ui.style_mut().visuals.window_corner_radius = egui::CornerRadius::same(12);
        ui.set_min_width(164.0);
        if frosted_context_menu_item(ui, "▶  Play Now") {
            ctx_action = Some(ViewAction::PlayAlbum {
                album: album.title.clone(),
                shuffle: false,
            });
        }
        if frosted_context_menu_item(ui, "⏭  Play Next") {
            ctx_action = Some(ViewAction::PlayNextAlbum(album.title.clone()));
        }
        if frosted_context_menu_item(ui, "➕  Add to Queue") {
            ctx_action = Some(ViewAction::AddToQueueAlbum(album.title.clone()));
        }
    });

    if ctx_action.is_some() {
        ctx_action
    } else if play_clicked {
        Some(ViewAction::PlayAlbum {
            album: album.title.clone(),
            shuffle: false,
        })
    } else if resp.clicked() {
        Some(ViewAction::OpenAlbum {
            album: album.title.clone(),
            origin_rect: Some(scaled_art),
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

pub(super) fn header_pill_btn(ui: &mut egui::Ui, label: &str, primary: bool) -> bool {
    let w = if primary { 104.0 } else { 98.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
    let alpha = ui.opacity();
    let c = |color: Color32| color.gamma_multiply(alpha);
    let fill = if primary {
        if resp.hovered() {
            Color32::from_rgb(0xFF, 0x3B, 0x56)
        } else {
            Color32::from_rgb(0xFA, 0x2D, 0x48)
        }
    } else if resp.hovered() {
        Color32::from_white_alpha(34)
    } else {
        Color32::from_white_alpha(20)
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(16), c(fill));
    if !primary {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(16),
            Stroke::new(1.0_f32, c(Color32::from_white_alpha(24))),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(12.5),
        c(Color32::WHITE),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

