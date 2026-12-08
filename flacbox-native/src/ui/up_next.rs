use egui::{CornerRadius, Frame, Margin, Order, Pos2, Rect, RichText, Sense, Stroke};

use crate::library_store::{format_codec_badge, format_duration, ScannedTrack};

use super::{
    album_art::{paint_art_variant, paint_rounded_image, ArtVariant, CoverSize, CoverTextureCache},
    theme,
};

pub enum UpNextAction {
    Close,
    ClearQueue,
    ToggleAutoplay,
    JumpToQueueIndex(usize),
    MoveQueueItem { from: usize, to: usize },
    RemoveQueueIndex(usize),
    PlayHistoryPath(String),
}

#[allow(clippy::too_many_arguments)]
pub fn render_up_next_popover(
    ctx: &egui::Context,
    open: bool,
    current: Option<&ScannedTrack>,
    queue: &[String],
    history: &[String],
    tracks: &[ScannedTrack],
    autoplay: bool,
    covers: &mut CoverTextureCache,
) -> Option<UpNextAction> {
    let anim = ctx.animate_bool_with_time(egui::Id::new("up_next_anim"), open, 0.22);
    if !open && anim <= 0.01 {
        return None;
    }

    let mut action = None;
    let screen = ctx.screen_rect();
    let card_w = 340.0;
    let max_h = (screen.height() - 84.0).max(260.0);
    let y_shift = (1.0 - anim) * -10.0;
    let anchor = Pos2::new(screen.max.x - card_w - 14.0, 60.0 + y_shift);

    egui::Area::new(egui::Id::new("up_next_floating_card"))
        .order(Order::Tooltip)
        .fixed_pos(anchor)
        .interactable(open)
        .show(ctx, |ui| {
            ui.set_max_width(card_w);
            ui.set_max_height(max_h);

            let bg_alpha = (anim * 250.0).round() as u8;
            let bg = Color32::from_rgba_unmultiplied(0x16, 0x16, 0x1B, bg_alpha);
            Frame::new()
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, theme::LINE_BRIGHT))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(card_w - 32.0);

                    // Header
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Up Next")
                                .size(18.0)
                                .strong()
                                .color(theme::INK),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(RichText::new("×").size(14.0).color(theme::INK_DIM))
                                .clicked()
                            {
                                action = Some(UpNextAction::Close);
                            }
                            if !queue.is_empty()
                                && ui
                                    .button(
                                        RichText::new("Clear")
                                            .size(theme::TEXT_META)
                                            .color(theme::ACCENT_BRIGHT),
                                    )
                                    .clicked()
                            {
                                action = Some(UpNextAction::ClearQueue);
                            }
                        });
                    });

                    ui.add_space(10.0);

                    // Autoplay Card
                    Frame::new()
                        .fill(theme::GLASS_SOFT)
                        .stroke(Stroke::new(1.0_f32, theme::LINE))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("Autoplay")
                                            .size(theme::TEXT_META)
                                            .strong()
                                            .color(theme::INK),
                                    );
                                    ui.label(
                                        RichText::new("Keep playing similar local tracks")
                                            .size(11.0)
                                            .color(theme::INK_FAINT),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if toggle_switch(ui, autoplay) {
                                            action = Some(UpNextAction::ToggleAutoplay);
                                        }
                                    },
                                );
                            });
                        });

                    ui.add_space(12.0);

                    egui::ScrollArea::vertical()
                        .id_salt("up_next_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .max_height(max_h - 140.0)
                        .show(ui, |ui| {
                            if let Some(cur) = current {
                                ui.label(
                                    RichText::new("NOW PLAYING")
                                        .size(10.0)
                                        .strong()
                                        .color(theme::INK_FAINT),
                                );
                                ui.add_space(6.0);
                                mini_track_card(ui, ctx, cur, covers);
                                ui.add_space(12.0);
                            }

                            ui.label(
                                RichText::new("PLAYING NEXT")
                                    .size(10.0)
                                    .strong()
                                    .color(theme::INK_FAINT),
                            );
                            ui.add_space(6.0);

                            if queue.is_empty() {
                                ui.label(
                                    RichText::new("Queue is empty. Pick a track or album to queue.")
                                        .size(theme::TEXT_META)
                                        .color(theme::INK_FAINT),
                                );
                            } else {
                                for (idx, path) in queue.iter().enumerate() {
                                    if let Some(track) = tracks.iter().find(|t| &t.path == path) {
                                        if let Some(a) = queue_row(
                                            ui,
                                            ctx,
                                            track,
                                            idx,
                                            queue.len(),
                                            covers,
                                        ) {
                                            action = Some(a);
                                        }
                                    }
                                }
                            }

                            if !history.is_empty() {
                                ui.add_space(14.0);
                                ui.label(
                                    RichText::new("HISTORY")
                                        .size(10.0)
                                        .strong()
                                        .color(theme::INK_FAINT),
                                );
                                ui.add_space(6.0);
                                for path in history.iter().take(12) {
                                    if let Some(track) = tracks.iter().find(|t| &t.path == path) {
                                        if history_row(ui, ctx, track, covers) {
                                            action = Some(UpNextAction::PlayHistoryPath(
                                                track.path.clone(),
                                            ));
                                        }
                                    }
                                }
                            }
                        });
                });
        });

    action
}

use egui::Color32;

fn toggle_switch(ui: &mut egui::Ui, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 18.0), Sense::click());
    let bg = if on {
        theme::ACCENT_BRIGHT
    } else {
        theme::TRACK
    };
    ui.painter().rect_filled(rect, 9.0, bg);
    let knob_x = if on {
        rect.max.x - 9.0
    } else {
        rect.min.x + 9.0
    };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 7.0, theme::INK);
    resp.clicked()
}

fn mini_track_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    track: &ScannedTrack,
    covers: &mut CoverTextureCache,
) {
    Frame::new()
        .fill(theme::GLASS)
        .stroke(Stroke::new(1.0_f32, theme::LINE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                draw_thumb(ui, ctx, track, 36.0, covers);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.title)
                                .size(theme::TEXT_META)
                                .strong()
                                .color(theme::INK),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "{} • {}",
                                track.artist,
                                format_codec_badge(&track.codec)
                            ))
                            .size(11.0)
                            .color(theme::INK_DIM),
                        )
                        .truncate(),
                    );
                });
            });
        });
}

fn queue_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    track: &ScannedTrack,
    idx: usize,
    total: usize,
    covers: &mut CoverTextureCache,
) -> Option<UpNextAction> {
    let mut action = None;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 42.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), theme::GLASS_SOFT);
    }

    let inner = rect.shrink2(egui::vec2(6.0, 4.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal_centered(|ui| {
            draw_thumb(ui, ctx, track, 30.0, covers);
            ui.add_space(6.0);
            let text_w = (ui.available_width() - 78.0).max(80.0);
            ui.allocate_ui_with_layout(
                egui::vec2(text_w, 32.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.title)
                                .size(theme::TEXT_META)
                                .color(theme::INK),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.artist)
                                .size(11.0)
                                .color(theme::INK_DIM),
                        )
                        .truncate(),
                    );
                },
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("×").clicked() {
                    action = Some(UpNextAction::RemoveQueueIndex(idx));
                }
                if idx + 1 < total && ui.small_button("↓").clicked() {
                    action = Some(UpNextAction::MoveQueueItem {
                        from: idx,
                        to: idx + 1,
                    });
                }
                if idx > 0 && ui.small_button("↑").clicked() {
                    action = Some(UpNextAction::MoveQueueItem {
                        from: idx,
                        to: idx - 1,
                    });
                }
            });
        });
    });

    if action.is_none() && resp.clicked() {
        action = Some(UpNextAction::JumpToQueueIndex(idx));
    }
    action
}

fn history_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    track: &ScannedTrack,
    covers: &mut CoverTextureCache,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 38.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), theme::GLASS_SOFT);
    }
    let inner = rect.shrink2(egui::vec2(6.0, 4.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal_centered(|ui| {
            draw_thumb(ui, ctx, track, 26.0, covers);
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{} — {}", track.title, track.artist))
                        .size(11.0)
                        .color(theme::INK_DIM),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format_duration(track.duration_ms))
                        .size(10.0)
                        .color(theme::INK_FAINT),
                );
            });
        });
    });
    resp.clicked()
}

fn draw_thumb(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    track: &ScannedTrack,
    size: f32,
    covers: &mut CoverTextureCache,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    if let Some(cf) = track.cover_file.as_deref() {
        if let Some(tex) = covers.get_or_request(ctx, cf, CoverSize::Grid280) {
            paint_rounded_image(ui.painter(), rect, tex, 6.0, theme::INK);
            return;
        }
    }
    paint_art_variant(ui.painter(), rect, ArtVariant::from_str(&track.art), 6.0);
}

