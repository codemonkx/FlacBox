pub mod album_detail;
pub mod albums_grid;
pub mod lists;
pub mod settings;
pub mod welcome;

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke};

use crate::bitperfect::OutputMode;
use crate::library_store::{format_codec_badge, format_duration, ScannedTrack};
use crate::ui::album_art::{
    paint_art_variant_alpha, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache,
};
use crate::ui::theme;

pub enum ViewAction {
    PlayTrack(String),
    PlaySongAt(usize),
    PlayNextTrack(String),
    AddToQueueTrack(String),
    PlayAll { shuffle: bool },
    PlayAlbum { album: String, shuffle: bool },
    PlayNextAlbum(String),
    AddToQueueAlbum(String),
    GoToAlbum(String),
    OpenAlbum {
        album: String,
        origin_rect: Option<Rect>,
    },
    BackToAlbums,
    ImportFiles,
    ImportFolder,
    ClearSearch,
    SelectArtist(String),
    TogglePlay,
    PrevTrack,
    NextTrack,
    SeekMs(u64),
    OpenLyrics,
    SetBitPerfect { enabled: bool, mode: Option<OutputMode> },
    SetOutputDevice(Option<String>),
    SetReplayGainAlbum(bool),
    RemoveWatchedFolder(String),
    RescanLibrary,
    PruneMissingTracks,
    ClearCoverCache,
}

pub fn render_track_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    track: &ScannedTrack,
    index: Option<usize>,
    is_active: bool,
    covers: &mut CoverTextureCache,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 44.0), Sense::click());
    let hovered = resp.hovered();
    let alpha = ui.opacity();
    let c = |color: Color32| color.gamma_multiply(alpha);

    if is_active {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), c(theme::GLASS_STRONG));
    } else if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(8),
            Color32::from_white_alpha((20.0 * alpha).round() as u8),
        );
    }

    let mut x = rect.min.x + 12.0;
    if let Some(idx) = index {
        ui.painter().text(
            Pos2::new(x + 8.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            format!("{}", idx + 1),
            egui::FontId::proportional(theme::TEXT_META),
            c(if is_active {
                theme::ACCENT_BRIGHT
            } else {
                theme::INK_FAINT
            }),
        );
        x += 28.0;
    } else {
        let art_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 16.0), egui::vec2(32.0, 32.0));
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
                art_rect,
                tex,
                6.0,
                Color32::from_white_alpha((255.0 * alpha).round() as u8),
            );
        } else {
            paint_art_variant_alpha(
                ui.painter(),
                art_rect,
                ArtVariant::from_str(&track.art),
                6.0,
                alpha,
            );
        }
        x += 42.0;
    }

    let right_pad = 150.0;
    let text_w = (rect.max.x - x - right_pad).max(80.0);
    let title_w = text_w * 0.56;

    ui.painter().text(
        Pos2::new(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        truncate_chars(&track.title, (title_w / 7.2) as usize),
        egui::FontId::proportional(theme::TEXT_BODY),
        c(if is_active {
            theme::ACCENT_BRIGHT
        } else {
            theme::INK
        }),
    );

    let meta_x = x + title_w + 12.0;
    let sub = if index.is_some() {
        track.artist.clone()
    } else {
        format!("{} — {}", track.artist, track.album)
    };
    ui.painter().text(
        Pos2::new(meta_x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        truncate_chars(&sub, ((text_w * 0.42) / 6.8) as usize),
        egui::FontId::proportional(theme::TEXT_META),
        Color32::from_white_alpha((148.0 * alpha).round() as u8),
    );

    // Codec badge + duration on the right
    let badge = format_codec_badge(&track.codec);
    let badge_rect = Rect::from_center_size(
        Pos2::new(rect.max.x - 86.0, rect.center().y),
        egui::vec2(72.0, 20.0),
    );
    ui.painter()
        .rect_filled(badge_rect, CornerRadius::same(6), c(theme::BADGE));
    ui.painter().rect_stroke(
        badge_rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, c(theme::LINE)),
        egui::StrokeKind::Middle,
    );
    ui.painter().text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        badge,
        egui::FontId::proportional(10.0),
        c(theme::CODEC),
    );

    ui.painter().text(
        Pos2::new(rect.max.x - 14.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        format_duration(track.duration_ms),
        egui::FontId::monospace(theme::TEXT_META),
        Color32::from_white_alpha((148.0 * alpha).round() as u8),
    );

    resp.clicked()
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let max_chars = max_chars.max(8);
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn paint_crimson_equalizer(
    painter: &egui::Painter,
    ctx: &egui::Context,
    scaled_art: Rect,
    alpha: f32,
    playing: bool,
) {
    let pill = Rect::from_min_size(
        Pos2::new(scaled_art.min.x + 10.0, scaled_art.max.y - 30.0),
        egui::vec2(24.0, 20.0),
    );
    painter.rect_filled(
        pill,
        CornerRadius::same(6),
        Color32::from_rgba_unmultiplied(18, 18, 24, (214.0 * alpha).round() as u8),
    );
    painter.rect_stroke(
        pill,
        CornerRadius::same(6),
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(250, 45, 72, (110.0 * alpha).round() as u8),
        ),
        egui::StrokeKind::Inside,
    );

    let time = if playing {
        ctx.input(|i| i.time as f32)
    } else {
        0.0
    };
    let bar_w = 2.6_f32;
    let gap = 2.4_f32;
    let total_w = bar_w * 3.0 + gap * 2.0;
    let start_x = pill.center().x - total_w * 0.5;
    let bottom_y = pill.max.y - 4.5;
    let max_h = 11.0_f32;
    let crimson = Color32::from_rgba_unmultiplied(250, 45, 72, (255.0 * alpha).round() as u8);

    for (idx, phase) in [0.0_f32, 2.1_f32, 4.2_f32].iter().enumerate() {
        let norm = if playing {
            0.30 + 0.70 * (0.5 + 0.5 * (time * 8.2 + phase).sin())
        } else {
            [0.45, 0.72, 0.38][idx]
        };
        let h = (max_h * norm).max(3.0);
        let x = start_x + idx as f32 * (bar_w + gap);
        let bar = Rect::from_min_max(Pos2::new(x, bottom_y - h), Pos2::new(x + bar_w, bottom_y));
        painter.rect_filled(bar, CornerRadius::same(1), crimson);
    }
}

pub fn frosted_context_menu_item(ui: &mut egui::Ui, label: &str) -> bool {
    let w = ui.available_width().max(152.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(7),
            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        );
    }
    ui.painter().text(
        Pos2::new(rect.min.x + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_white_alpha(225)
        },
    );
    let clicked = resp.clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

