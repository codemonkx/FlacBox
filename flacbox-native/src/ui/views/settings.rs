use egui::{Color32, CornerRadius, Frame, Margin, Pos2, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;
use crate::ui::theme;

use super::ViewAction;

const TOGGLE_ON: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
const TOGGLE_OFF: Color32 = Color32::from_rgb(0x48, 0x48, 0x4A);
const PILL_ACTIVE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3E);
fn surface_fill() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 10)
}
fn hairline() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 15)
}

#[allow(clippy::too_many_arguments)]
pub fn render_settings_view(
    ui: &mut egui::Ui,
    snap: &AudioSnapshot,
    bit_perfect: bool,
    output_mode: OutputMode,
    use_album_gain: bool,
    selected_device: Option<&str>,
    devices: &[String],
    watched_folders: &[String],
    track_count: usize,
    album_count: usize,
) -> Option<ViewAction> {
    let mut action = None;

    let avail_w = ui.available_width();
    let total_w = (avail_w - 48.0).clamp(580.0, 1020.0);
    let side_pad = ((avail_w - total_w) * 0.5).max(24.0);
    let col_gap = 16.0_f32;
    let left_w = ((total_w - col_gap) * 0.54).floor();
    let right_w = (total_w - col_gap - left_w).max(260.0);

    ui.add_space(24.0);
    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.vertical(|ui| {
            ui.set_width(total_w);

            // Header row: Settings (24px Bold #FFFFFF) + right-aligned subtitle
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Settings")
                        .size(24.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("FlacBox v0.1.0 · Pure-Rust Bit-Perfect Player")
                            .size(theme::TEXT_META)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 115)),
                    );
                });
            });
            ui.add_space(16.0);

            // Two-column bento layout
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;

                // Left Column (54%): Audio Output Card
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    section_header(ui, "Audio Output");
                    grouped_surface(ui, |ui| {
                        // Row 1: Bit-Perfect Mode
                        if let Some(bp) = preference_toggle_row(
                            ui,
                            "settings_bit_perfect",
                            "Bit-Perfect Mode",
                            "Direct hardware sample rate, bypasses mixer",
                            bit_perfect,
                            false,
                        ) {
                            action = Some(ViewAction::SetBitPerfect {
                                enabled: bp,
                                mode: None,
                            });
                        }

                        hairline_divider(ui);

                        // Row 2: Output Backend
                        ui.horizontal(|ui| {
                            ui.set_height(32.0);
                            ui.label(
                                RichText::new("Output Backend")
                                    .size(theme::TEXT_BODY)
                                    .color(theme::INK),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if let Some((bp_enabled, mode)) =
                                        compact_backend_switcher(ui, output_mode)
                                    {
                                        action = Some(ViewAction::SetBitPerfect {
                                            enabled: bp_enabled,
                                            mode: Some(mode),
                                        });
                                    }
                                },
                            );
                        });

                        hairline_divider(ui);

                        // Row 3: Output Device
                        ui.horizontal(|ui| {
                            ui.set_height(30.0);
                            ui.label(
                                RichText::new("Output Device")
                                    .size(theme::TEXT_BODY)
                                    .color(theme::INK),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let dev_label = selected_device.unwrap_or("System Default");
                                    egui::ComboBox::from_id_salt("settings_output_device")
                                        .width((left_w * 0.48).clamp(160.0, 260.0))
                                        .selected_text(dev_label)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_label(
                                                    selected_device.is_none(),
                                                    "System Default",
                                                )
                                                .clicked()
                                            {
                                                action = Some(ViewAction::SetOutputDevice(None));
                                            }
                                            for dev in devices {
                                                let is_sel = selected_device == Some(dev.as_str());
                                                if ui.selectable_label(is_sel, dev).clicked() {
                                                    action = Some(ViewAction::SetOutputDevice(
                                                        Some(dev.clone()),
                                                    ));
                                                }
                                            }
                                        });
                                },
                            );
                        });

                        hairline_divider(ui);

                        // Row 4: Album ReplayGain
                        let rg_sub = if bit_perfect {
                            "Disabled in Bit-Perfect"
                        } else {
                            "Normalize album loudness during playback"
                        };
                        if let Some(rg) = preference_toggle_row(
                            ui,
                            "settings_replay_gain",
                            "Album ReplayGain",
                            rg_sub,
                            use_album_gain,
                            bit_perfect,
                        ) {
                            action = Some(ViewAction::SetReplayGainAlbum(rg));
                        }

                        hairline_divider(ui);

                        // Live Telemetry Row
                        let khz = snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0;
                        let bd = snap.bit_depth.unwrap_or(16);
                        let status_text = format!(
                            "{:.1} kHz · {}-bit · {} Underruns",
                            khz, bd, snap.underruns
                        );
                        ui.horizontal(|ui| {
                            ui.set_height(22.0);
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (dot_rect, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                            ui.painter().circle_filled(
                                dot_rect.center(),
                                3.2,
                                if snap.bit_perfect {
                                    TOGGLE_ON
                                } else {
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 90)
                                },
                            );
                            ui.label(
                                RichText::new(status_text)
                                    .size(theme::TEXT_META)
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 128)),
                            );
                        });
                    });
                });

                // Right Column (46%): Music Library Card + Compact Shortcuts Card
                ui.vertical(|ui| {
                    ui.set_width(right_w);

                    // Top Card: Music Library
                    section_header(ui, "Music Library");
                    grouped_surface(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(28.0);
                            ui.label(
                                RichText::new(format!(
                                    "{track_count} tracks · {album_count} albums"
                                ))
                                .size(theme::TEXT_BODY)
                                .color(theme::INK_SOFT),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if pill_action_btn(ui, "Rescan") {
                                        action = Some(ViewAction::RescanLibrary);
                                    }
                                    if pill_action_btn(ui, "+ Files") {
                                        action = Some(ViewAction::ImportFiles);
                                    }
                                    if pill_action_btn(ui, "+ Folder") {
                                        action = Some(ViewAction::ImportFolder);
                                    }
                                },
                            );
                        });

                        hairline_divider(ui);

                        if watched_folders.is_empty() {
                            ui.label(
                                RichText::new(
                                    "No watched folders yet. Add a folder to sync local music.",
                                )
                                .size(theme::TEXT_META)
                                .color(theme::INK_FAINT),
                            );
                        } else if watched_folders.len() > 4 {
                            egui::ScrollArea::vertical()
                                .id_salt("watched_folders_mini")
                                .max_height(116.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    render_watched_folders_list(ui, watched_folders, &mut action);
                                });
                        } else {
                            render_watched_folders_list(ui, watched_folders, &mut action);
                        }

                        hairline_divider(ui);

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 14.0;
                            if compact_link_btn(ui, "Prune Missing") {
                                action = Some(ViewAction::PruneMissingTracks);
                            }
                            if compact_link_btn(ui, "Clear Cache") {
                                action = Some(ViewAction::ClearCoverCache);
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // Bottom Card: Keyboard Shortcuts (compact 2x3 grid)
                    section_header(ui, "Keyboard Shortcuts");
                    grouped_surface(ui, |ui| {
                        let rows = [
                            (("Play/Pause", "Space"), ("Next/Prev", "N / P")),
                            (("Seek ±5s", "← / →"), ("Lyrics", "L")),
                            (("Up Next", "Q"), ("Close", "Esc")),
                        ];
                        let cell_gap = 16.0_f32;
                        let cell_w = ((ui.available_width() - cell_gap) * 0.5).max(110.0);
                        for (idx, (left_item, right_item)) in rows.into_iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = cell_gap;
                                shortcut_grid_cell(ui, cell_w, left_item.0, left_item.1);
                                shortcut_grid_cell(ui, cell_w, right_item.0, right_item.1);
                            });
                            if idx + 1 < 3 {
                                hairline_divider_tight(ui);
                            }
                        }
                    });
                });
            });

            ui.add_space(86.0);
        });
    });

    action
}

fn render_watched_folders_list(
    ui: &mut egui::Ui,
    watched_folders: &[String],
    action: &mut Option<ViewAction>,
) {
    let total = watched_folders.len();
    for (idx, folder) in watched_folders.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            paint_folder_icon(ui);
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(folder)
                        .size(theme::TEXT_META)
                        .color(theme::INK_DIM),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let row_hovered = ui.rect_contains_pointer(egui::Rect::from_min_size(
                    ui.min_rect().min - egui::vec2(320.0, 4.0),
                    egui::vec2(400.0, 26.0),
                ));
                if hover_remove_link(ui, row_hovered) {
                    *action = Some(ViewAction::RemoveWatchedFolder(folder.clone()));
                }
            });
        });
        if idx + 1 < total {
            hairline_divider_tight(ui);
        }
    }
}

fn shortcut_grid_cell(ui: &mut egui::Ui, width: f32, label: &str, key: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 26.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(
                RichText::new(label)
                    .size(theme::TEXT_META)
                    .color(theme::INK_DIM),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                keycap_badge(ui, key);
            });
        },
    );
}

fn section_header(ui: &mut egui::Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(theme::TEXT_SECTION)
            .strong()
            .color(theme::INK),
    );
    ui.add_space(8.0);
}

fn grouped_surface(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(surface_fill())
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(240.0));
            add_contents(ui);
        });
}

fn preference_toggle_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    subtitle: &str,
    value: bool,
    dimmed: bool,
) -> Option<bool> {
    let mut toggled = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(title)
                    .size(theme::TEXT_BODY)
                    .color(if dimmed { theme::INK_DIM } else { theme::INK }),
            );
            ui.label(
                RichText::new(subtitle)
                    .size(theme::TEXT_META)
                    .color(if dimmed {
                        theme::INK_FAINT
                    } else {
                        theme::INK_SOFT
                    }),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if macos_toggle_pill(ui, id_salt, value, dimmed) {
                toggled = Some(!value);
            }
        });
    });
    toggled
}

fn macos_toggle_pill(ui: &mut egui::Ui, id_salt: &str, on: bool, dimmed: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), Sense::click());
    let anim_t = ui.ctx().animate_bool_responsive(ui.id().with(id_salt), on);

    let on_col = if dimmed {
        TOGGLE_ON.gamma_multiply(0.45)
    } else {
        TOGGLE_ON
    };
    let off_col = if dimmed {
        TOGGLE_OFF.gamma_multiply(0.6)
    } else {
        TOGGLE_OFF
    };
    let track_fill = Color32::from_rgba_unmultiplied(
        lerp_u8(off_col.r(), on_col.r(), anim_t),
        lerp_u8(off_col.g(), on_col.g(), anim_t),
        lerp_u8(off_col.b(), on_col.b(), anim_t),
        lerp_u8(off_col.a(), on_col.a(), anim_t),
    );

    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), track_fill);

    let r = rect.height() * 0.5;
    let knob_r = r - 2.5;
    let x_min = rect.min.x + r;
    let x_max = rect.max.x - r;
    let knob_x = x_min + (x_max - x_min) * anim_t;
    let knob_col = if dimmed {
        Color32::from_white_alpha(180)
    } else {
        Color32::WHITE
    };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, knob_col);

    resp.clicked()
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn compact_backend_switcher(
    ui: &mut egui::Ui,
    output_mode: OutputMode,
) -> Option<(bool, OutputMode)> {
    let mut selected = None;

    #[cfg(target_os = "linux")]
    let options: [(&str, bool, OutputMode); 3] = [
        ("ALSA Direct", true, OutputMode::AlsaDirect),
        ("Rate-Matched", true, OutputMode::PipeWireRateMatched),
        ("PipeWire", false, OutputMode::Shared),
    ];
    #[cfg(windows)]
    let options: [(&str, bool, OutputMode); 2] = [
        ("WASAPI Exclusive", true, OutputMode::WasapiExclusive),
        ("Shared", false, OutputMode::Shared),
    ];
    #[cfg(not(any(target_os = "linux", windows)))]
    let options: [(&str, bool, OutputMode); 1] = [("Shared", false, OutputMode::Shared)];

    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 10))
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (label, bp_enabled, mode) in options {
                    let is_active = output_mode == mode;
                    let font = egui::FontId::proportional(theme::TEXT_META);
                    let galley = ui
                        .painter()
                        .layout_no_wrap(label.to_string(), font.clone(), theme::INK);
                    let w = galley.size().x + 18.0;
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::vec2(w, 24.0), Sense::click());
                    if is_active {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), PILL_ACTIVE);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            Color32::from_white_alpha(12),
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        font,
                        if is_active {
                            theme::INK
                        } else {
                            theme::INK_DIM
                        },
                    );
                    if resp.clicked() {
                        selected = Some((bp_enabled, mode));
                    }
                }
            });
        });

    selected
}

fn pill_action_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let font = egui::FontId::proportional(theme::TEXT_META);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme::INK);
    let w = galley.size().x + 18.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), Sense::click());
    let fill = if resp.hovered() {
        PILL_ACTIVE
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        theme::INK,
    );
    resp.clicked()
}

fn hover_remove_link(ui: &mut egui::Ui, row_hovered: bool) -> bool {
    let font = egui::FontId::proportional(theme::TEXT_META);
    let galley = ui
        .painter()
        .layout_no_wrap("Remove".to_string(), font.clone(), theme::INK_DIM);
    let w = galley.size().x + 10.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 22.0), Sense::click());
    let visible = row_hovered || resp.hovered();
    if visible {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Remove",
            font,
            if resp.hovered() {
                theme::INK
            } else {
                theme::INK_SOFT
            },
        );
    }
    resp.clicked()
}

fn compact_link_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let resp = ui.add(
        egui::Label::new(
            RichText::new(label)
                .size(theme::TEXT_META)
                .color(theme::INK_SOFT),
        )
        .sense(Sense::click()),
    );
    if resp.hovered() {
        let r = resp.rect;
        ui.painter().line_segment(
            [Pos2::new(r.min.x, r.max.y), Pos2::new(r.max.x, r.max.y)],
            Stroke::new(1.0_f32, theme::INK_SOFT),
        );
    }
    resp.clicked()
}

fn keycap_badge(ui: &mut egui::Ui, key: &str) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(key)
                    .size(theme::TEXT_META)
                    .strong()
                    .color(theme::INK),
            );
        });
}

fn paint_folder_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
    let c = rect.center();
    let col = theme::INK_FAINT;
    let body = egui::Rect::from_center_size(c + egui::vec2(0.0, 1.0), egui::vec2(11.5, 8.0));
    ui.painter().rect_stroke(
        body,
        CornerRadius::same(2),
        Stroke::new(1.1_f32, col),
        egui::StrokeKind::Inside,
    );
    let tab = egui::Rect::from_min_size(body.min - egui::vec2(0.0, 2.0), egui::vec2(4.8, 2.0));
    ui.painter()
        .rect_filled(tab, CornerRadius::same(1), col);
}

fn hairline_divider(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x, rect.center().y),
            Pos2::new(rect.max.x, rect.center().y),
        ],
        Stroke::new(1.0_f32, hairline()),
    );
    ui.add_space(8.0);
}

fn hairline_divider_tight(ui: &mut egui::Ui) {
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x, rect.center().y),
            Pos2::new(rect.max.x, rect.center().y),
        ],
        Stroke::new(1.0_f32, hairline()),
    );
    ui.add_space(2.0);
}
