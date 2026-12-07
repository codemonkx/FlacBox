use egui::{CornerRadius, Frame, Margin, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;
use crate::ui::theme;

use super::ViewAction;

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

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width();
            let col_w = (avail_w - 48.0).clamp(320.0, 720.0);
            let side_pad = ((avail_w - col_w) * 0.5).max(16.0);

            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(side_pad);
                ui.vertical(|ui| {
                    ui.set_width(col_w);

                    ui.label(
                        RichText::new("Settings")
                            .size(theme::TEXT_PAGE)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Audio engine, local music library, and playback shortcuts")
                            .size(theme::TEXT_META)
                            .color(theme::INK_FAINT),
                    );
                    ui.add_space(18.0);

                    // Card 1: Audio & Bit-Perfect Output
                    settings_card(ui, col_w, "Audio & Bit-Perfect Output", |ui| {
                        // Row 1: Bit-Perfect Mode toggle
                        if toggle_row(
                            ui,
                            "settings_bit_perfect",
                            "Bit-Perfect Mode",
                            "Bypass software mixing/volume & match hardware sample rate",
                            bit_perfect,
                            false,
                        ) {
                            action = Some(ViewAction::SetBitPerfect {
                                enabled: !bit_perfect,
                                mode: None,
                            });
                        }

                        row_divider(ui);

                        // Row 2: Album ReplayGain toggle (dimmed when Bit-Perfect is active)
                        let rg_subtitle = if bit_perfect {
                            "Auto-bypassed in Bit-Perfect mode"
                        } else {
                            "Normalize playback loudness across albums"
                        };
                        if toggle_row(
                            ui,
                            "settings_replay_gain",
                            "Album ReplayGain",
                            rg_subtitle,
                            use_album_gain,
                            bit_perfect,
                        ) {
                            action = Some(ViewAction::SetReplayGainAlbum(!use_album_gain));
                        }

                        row_divider(ui);

                        // Row 3: Output Backend segmented pill control
                        ui.label(
                            RichText::new("Output Backend")
                                .size(theme::TEXT_BODY)
                                .color(theme::INK),
                        );
                        ui.add_space(8.0);

                        #[cfg(target_os = "linux")]
                        let segments: [(&str, OutputMode, bool); 3] = [
                            ("Shared (PipeWire/Pulse)", OutputMode::Shared, false),
                            (
                                "PipeWire Rate-Matched",
                                OutputMode::PipeWireRateMatched,
                                true,
                            ),
                            ("ALSA Direct (hw:X,Y)", OutputMode::AlsaDirect, true),
                        ];
                        #[cfg(windows)]
                        let segments: [(&str, OutputMode, bool); 2] = [
                            ("Shared (WASAPI)", OutputMode::Shared, false),
                            ("WASAPI Exclusive", OutputMode::WasapiExclusive, true),
                        ];
                        #[cfg(not(any(target_os = "linux", windows)))]
                        let segments: [(&str, OutputMode, bool); 1] =
                            [("Shared", OutputMode::Shared, false)];

                        if let Some((chosen_mode, bp_flag)) =
                            segmented_backend_pill(ui, output_mode, &segments)
                        {
                            action = Some(ViewAction::SetBitPerfect {
                                enabled: bp_flag,
                                mode: Some(chosen_mode),
                            });
                        }

                        row_divider(ui);

                        // Row 4: Full-row Output Device selector dropdown
                        ui.horizontal(|ui| {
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
                                        .width(280.0)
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

                        ui.add_space(14.0);

                        // Translucent telemetry pill
                        let gain_label = if snap.bit_perfect {
                            "Unity Gain"
                        } else {
                            "Mixer / ReplayGain"
                        };
                        let telemetry_text = match (snap.sample_rate, snap.bit_depth) {
                            (Some(sr), Some(bd)) => format!(
                                "{sr} Hz · {bd}-bit · {} Underruns · {gain_label}",
                                snap.underruns
                            ),
                            _ => format!(
                                "Standby · {} Underruns · {gain_label}",
                                snap.underruns
                            ),
                        };
                        telemetry_pill(ui, &telemetry_text, snap.bit_perfect);
                    });

                    ui.add_space(16.0);

                    // Card 2: Music Library & Watched Folders
                    settings_card(ui, col_w, "Music Library & Watched Folders", |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{track_count} tracks · {album_count} albums"
                                ))
                                .size(theme::TEXT_BODY)
                                .color(theme::INK_DIM),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if pill_action_button(ui, "Rescan", false) {
                                        action = Some(ViewAction::RescanLibrary);
                                    }
                                    if pill_action_button(ui, "+ Add Files", false) {
                                        action = Some(ViewAction::ImportFiles);
                                    }
                                    if pill_action_button(ui, "+ Add Folder", true) {
                                        action = Some(ViewAction::ImportFolder);
                                    }
                                },
                            );
                        });

                        ui.add_space(12.0);

                        Frame::new()
                            .fill(egui::Color32::from_white_alpha(8))
                            .stroke(Stroke::new(1.0_f32, egui::Color32::from_white_alpha(14)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                if watched_folders.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(
                                            "No watched folders yet. Click + Add Folder to index your music.",
                                        )
                                        .size(theme::TEXT_META)
                                        .color(theme::INK_FAINT),
                                    );
                                    ui.add_space(4.0);
                                } else {
                                    for (idx, folder) in watched_folders.iter().enumerate() {
                                        if idx > 0 {
                                            ui.add_space(4.0);
                                            let sep_rect = ui.allocate_space(egui::vec2(
                                                ui.available_width(),
                                                1.0,
                                            )).1;
                                            ui.painter().line_segment(
                                                [sep_rect.left_center(), sep_rect.right_center()],
                                                Stroke::new(
                                                    1.0_f32,
                                                    egui::Color32::from_white_alpha(12),
                                                ),
                                            );
                                            ui.add_space(4.0);
                                        }
                                        ui.horizontal(|ui| {
                                            draw_folder_icon(ui);
                                            ui.add_space(6.0);
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(folder)
                                                        .size(theme::TEXT_META)
                                                        .color(theme::INK_SOFT),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if subtle_text_button(ui, "Remove") {
                                                        action = Some(
                                                            ViewAction::RemoveWatchedFolder(
                                                                folder.clone(),
                                                            ),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    }
                                }
                            });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            if subtle_text_button(ui, "Prune Missing") {
                                action = Some(ViewAction::PruneMissingTracks);
                            }
                            if subtle_text_button(ui, "Clear Cache") {
                                action = Some(ViewAction::ClearCoverCache);
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // Card 3: Keyboard Shortcuts & About
                    settings_card(ui, col_w, "Keyboard Shortcuts & About", |ui| {
                        let shortcuts = [
                            ("Play / Pause", "Space"),
                            ("Next / Previous Track", "N / P"),
                            ("Seek -5s / +5s", "← / →"),
                            ("Toggle Full-Screen Lyrics", "L"),
                            ("Toggle Up Next Popover", "Q"),
                            ("Close Up Next or Lyrics", "Esc"),
                        ];
                        for (idx, (desc, key)) in shortcuts.iter().enumerate() {
                            if idx > 0 {
                                row_divider(ui);
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(*desc)
                                        .size(theme::TEXT_BODY)
                                        .color(theme::INK_DIM),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        keycap_badge(ui, key);
                                    },
                                );
                            });
                        }

                        ui.add_space(14.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("FlacBox · Pure-Rust Bit-Perfect Audio Player")
                                    .size(theme::TEXT_META)
                                    .color(theme::INK_FAINT),
                            );
                        });
                    });

                    // 84px trailing bottom padding so the floating pill never overlaps the last card
                    ui.add_space(84.0);
                });
            });
        });

    action
}

fn settings_card(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(theme::SETTINGS_CARD)
        .stroke(Stroke::new(1.0_f32, theme::LINE))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width((width - 40.0).max(280.0));
            ui.label(
                RichText::new(title)
                    .size(theme::TEXT_SECTION)
                    .strong()
                    .color(theme::INK),
            );
            ui.add_space(14.0);
            add_contents(ui);
        });
}

fn row_divider(ui: &mut egui::Ui) {
    ui.add_space(10.0);
    let rect = ui
        .allocate_space(egui::vec2(ui.available_width(), 1.0))
        .1;
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, egui::Color32::from_white_alpha(12)),
    );
    ui.add_space(10.0);
}

fn toggle_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    subtitle: &str,
    on: bool,
    dimmed: bool,
) -> bool {
    let mut toggled = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(title)
                    .size(theme::TEXT_BODY)
                    .color(if dimmed {
                        theme::INK_FAINT
                    } else {
                        theme::INK
                    }),
            );
            ui.label(
                RichText::new(subtitle)
                    .size(theme::TEXT_META)
                    .color(if dimmed {
                        theme::INK_FAINT.gamma_multiply(0.75)
                    } else {
                        theme::INK_FAINT
                    }),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            toggled = macos_toggle_switch(ui, id_salt, on, dimmed);
        });
    });
    toggled
}

fn macos_toggle_switch(ui: &mut egui::Ui, id_salt: &str, on: bool, dimmed: bool) -> bool {
    let desired_size = egui::vec2(38.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired_size, Sense::click());
    let how_on = ui
        .ctx()
        .animate_bool(ui.make_persistent_id(id_salt), on);

    let active_col = egui::Color32::from_rgb(0x30, 0xD1, 0x58);
    let off_col = egui::Color32::from_white_alpha(34);
    let mut track_col = egui::Color32::from_rgb(
        egui::lerp(off_col.r() as f32..=active_col.r() as f32, how_on) as u8,
        egui::lerp(off_col.g() as f32..=active_col.g() as f32, how_on) as u8,
        egui::lerp(off_col.b() as f32..=active_col.b() as f32, how_on) as u8,
    );
    if dimmed {
        track_col = track_col.gamma_multiply(0.45);
    }

    let radius = rect.height() * 0.5;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(11), track_col);

    let knob_r = radius - 2.5;
    let knob_x = egui::lerp(
        (rect.min.x + radius)..=(rect.max.x - radius),
        how_on,
    );
    let knob_col = if dimmed {
        egui::Color32::from_white_alpha(180)
    } else {
        egui::Color32::WHITE
    };
    ui.painter()
        .circle_filled(egui::Pos2::new(knob_x, rect.center().y), knob_r, knob_col);

    resp.clicked()
}

fn segmented_backend_pill(
    ui: &mut egui::Ui,
    current: OutputMode,
    segments: &[(&str, OutputMode, bool)],
) -> Option<(OutputMode, bool)> {
    let mut clicked = None;
    Frame::new()
        .fill(egui::Color32::from_white_alpha(10))
        .stroke(Stroke::new(1.0_f32, egui::Color32::from_white_alpha(18)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let count = segments.len().max(1) as f32;
                let seg_w = ((ui.available_width() - 3.0 * (count - 1.0)) / count).max(80.0);
                for &(label, mode, bp) in segments {
                    let selected = current == mode;
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::vec2(seg_w, 30.0), Sense::click());
                    if selected {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(7),
                            theme::ACCENT_BRIGHT.gamma_multiply(0.24),
                        );
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(7),
                            Stroke::new(1.0_f32, theme::ACCENT_BRIGHT.gamma_multiply(0.55)),
                            egui::StrokeKind::Middle,
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(7),
                            egui::Color32::from_white_alpha(14),
                        );
                    }
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(theme::TEXT_META),
                        if selected {
                            theme::INK
                        } else {
                            theme::INK_DIM
                        },
                    );
                    if resp.clicked() && !selected {
                        clicked = Some((mode, bp));
                    }
                }
            });
        });
    clicked
}

fn telemetry_pill(ui: &mut egui::Ui, text: &str, bit_perfect: bool) {
    Frame::new()
        .fill(egui::Color32::from_white_alpha(10))
        .stroke(Stroke::new(1.0_f32, egui::Color32::from_white_alpha(20)))
        .corner_radius(CornerRadius::same(99))
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                let dot_col = if bit_perfect {
                    egui::Color32::from_rgb(0x30, 0xD1, 0x58)
                } else {
                    theme::INK_FAINT
                };
                ui.painter().circle_filled(dot_rect.center(), 3.5, dot_col);
                ui.label(
                    RichText::new(text)
                        .size(theme::TEXT_META)
                        .color(theme::INK_SOFT),
                );
            });
        });
}

fn pill_action_button(ui: &mut egui::Ui, label: &str, primary: bool) -> bool {
    let font = egui::FontId::proportional(theme::TEXT_META);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font.clone(),
        theme::INK,
    );
    let w = galley.size().x + 22.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let fill = if primary {
        if resp.hovered() {
            theme::ACCENT_BRIGHT
        } else {
            theme::ACCENT_BRIGHT.gamma_multiply(0.85)
        }
    } else if resp.hovered() {
        egui::Color32::from_white_alpha(28)
    } else {
        egui::Color32::from_white_alpha(16)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), fill);
    if !primary {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, egui::Color32::from_white_alpha(22)),
            egui::StrokeKind::Middle,
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        theme::INK,
    );
    resp.clicked()
}

fn subtle_text_button(ui: &mut egui::Ui, label: &str) -> bool {
    let resp = ui.add(
        egui::Label::new(
            RichText::new(label)
                .size(theme::TEXT_META)
                .color(theme::INK_FAINT),
        )
        .sense(Sense::click()),
    );
    if resp.hovered() {
        ui.painter().line_segment(
            [
                egui::Pos2::new(resp.rect.min.x, resp.rect.max.y - 1.0),
                egui::Pos2::new(resp.rect.max.x, resp.rect.max.y - 1.0),
            ],
            Stroke::new(1.0_f32, theme::INK_DIM),
        );
    }
    resp.clicked()
}

fn draw_folder_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(15.0, 13.0), Sense::hover());
    let col = theme::INK_DIM;
    let body = egui::Rect::from_min_max(
        egui::Pos2::new(rect.min.x + 1.0, rect.min.y + 3.0),
        egui::Pos2::new(rect.max.x - 1.0, rect.max.y - 1.0),
    );
    let tab = egui::Rect::from_min_max(
        egui::Pos2::new(rect.min.x + 1.0, rect.min.y + 1.0),
        egui::Pos2::new(rect.min.x + 7.0, rect.min.y + 4.0),
    );
    ui.painter()
        .rect_filled(tab, CornerRadius::same(1), col.gamma_multiply(0.8));
    ui.painter()
        .rect_stroke(body, CornerRadius::same(2), Stroke::new(1.2_f32, col), egui::StrokeKind::Middle);
}

fn keycap_badge(ui: &mut egui::Ui, key: &str) {
    let font = egui::FontId::monospace(theme::TEXT_MICRO);
    let galley = ui
        .painter()
        .layout_no_wrap(key.to_string(), font.clone(), theme::INK_SOFT);
    let w = (galley.size().x + 14.0).max(26.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 22.0), Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(6),
        egui::Color32::from_white_alpha(18),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, egui::Color32::from_white_alpha(30)),
        egui::StrokeKind::Middle,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        key,
        font,
        theme::INK_SOFT,
    );
}
