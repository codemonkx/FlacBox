use egui::{CornerRadius, Frame, Margin, RichText, Stroke};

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
            Frame::new()
                .inner_margin(Margin::symmetric(32, 24))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Settings")
                            .size(theme::TEXT_PAGE)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(18.0);

                    // Card 1: Audio & Bit-Perfect Playback
                    settings_card(ui, "Audio & Bit-Perfect Playback", |ui| {
                        let mut bp = bit_perfect;
                        if ui
                            .checkbox(
                                &mut bp,
                                "Bit-Perfect Mode (Bypass software mixing/volume & match hardware sample rate)",
                            )
                            .changed()
                        {
                            action = Some(ViewAction::SetBitPerfect {
                                enabled: bp,
                                mode: None,
                            });
                        }

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Output Backend:")
                                    .size(theme::TEXT_BODY)
                                    .color(theme::INK_DIM),
                            );
                            #[cfg(target_os = "linux")]
                            {
                                if ui
                                    .selectable_label(
                                        output_mode == OutputMode::Shared,
                                        "Shared (PipeWire/Pulse)",
                                    )
                                    .clicked()
                                {
                                    action = Some(ViewAction::SetBitPerfect {
                                        enabled: false,
                                        mode: Some(OutputMode::Shared),
                                    });
                                }
                                if ui
                                    .selectable_label(
                                        output_mode == OutputMode::PipeWireRateMatched,
                                        "PipeWire Rate-Matched",
                                    )
                                    .clicked()
                                {
                                    action = Some(ViewAction::SetBitPerfect {
                                        enabled: true,
                                        mode: Some(OutputMode::PipeWireRateMatched),
                                    });
                                }
                                if ui
                                    .selectable_label(
                                        output_mode == OutputMode::AlsaDirect,
                                        "ALSA Direct (hw:X,Y)",
                                    )
                                    .clicked()
                                {
                                    action = Some(ViewAction::SetBitPerfect {
                                        enabled: true,
                                        mode: Some(OutputMode::AlsaDirect),
                                    });
                                }
                            }
                            #[cfg(windows)]
                            {
                                if ui
                                    .selectable_label(
                                        output_mode == OutputMode::Shared,
                                        "Shared (WASAPI)",
                                    )
                                    .clicked()
                                {
                                    action = Some(ViewAction::SetBitPerfect {
                                        enabled: false,
                                        mode: Some(OutputMode::Shared),
                                    });
                                }
                                if ui
                                    .selectable_label(
                                        output_mode == OutputMode::WasapiExclusive,
                                        "WASAPI Exclusive",
                                    )
                                    .clicked()
                                {
                                    action = Some(ViewAction::SetBitPerfect {
                                        enabled: true,
                                        mode: Some(OutputMode::WasapiExclusive),
                                    });
                                }
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Output Device:")
                                    .size(theme::TEXT_BODY)
                                    .color(theme::INK_DIM),
                            );
                            let dev_label = selected_device.unwrap_or("System Default");
                            egui::ComboBox::from_id_salt("settings_output_device")
                                .selected_text(dev_label)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(selected_device.is_none(), "System Default")
                                        .clicked()
                                    {
                                        action = Some(ViewAction::SetOutputDevice(None));
                                    }
                                    for dev in devices {
                                        let is_sel = selected_device == Some(dev.as_str());
                                        if ui.selectable_label(is_sel, dev).clicked() {
                                            action = Some(ViewAction::SetOutputDevice(Some(
                                                dev.clone(),
                                            )));
                                        }
                                    }
                                });
                        });

                        ui.add_space(8.0);
                        let mut rg = use_album_gain;
                        if ui
                            .checkbox(
                                &mut rg,
                                "Prefer Album ReplayGain (bypassed automatically in Bit-Perfect mode)",
                            )
                            .changed()
                        {
                            action = Some(ViewAction::SetReplayGainAlbum(rg));
                        }

                        ui.add_space(10.0);
                        let telemetry = format!(
                            "Active Stream: {} Hz / {}-bit • Underruns: {} • Gain: {}",
                            snap.sample_rate.unwrap_or(0),
                            snap.bit_depth.unwrap_or(0),
                            snap.underruns,
                            if snap.bit_perfect {
                                "1.00 (Unity)"
                            } else {
                                "Mixer/ReplayGain"
                            }
                        );
                        ui.label(
                            RichText::new(telemetry)
                                .size(theme::TEXT_META)
                                .color(if snap.bit_perfect {
                                    theme::ACCENT_BRIGHT
                                } else {
                                    theme::INK_FAINT
                                }),
                        );
                    });

                    ui.add_space(16.0);

                    // Card 2: Library & Watched Folders
                    settings_card(ui, "Library & Watched Folders", |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{track_count} local tracks across {album_count} albums"
                            ))
                            .size(theme::TEXT_BODY)
                            .color(theme::INK_SOFT),
                        );
                        ui.add_space(10.0);

                        if watched_folders.is_empty() {
                            ui.label(
                                RichText::new("No watched folders yet. Add a folder to auto-sync.")
                                    .size(theme::TEXT_META)
                                    .color(theme::INK_FAINT),
                            );
                        } else {
                            for folder in watched_folders {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(folder)
                                            .size(theme::TEXT_META)
                                            .color(theme::INK_DIM),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("Remove").clicked() {
                                                action = Some(ViewAction::RemoveWatchedFolder(
                                                    folder.clone(),
                                                ));
                                            }
                                        },
                                    );
                                });
                            }
                        }

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button("Add Folder").clicked() {
                                action = Some(ViewAction::ImportFolder);
                            }
                            if ui.button("Rescan Library").clicked() {
                                action = Some(ViewAction::RescanLibrary);
                            }
                            if ui.button("Prune Missing Tracks").clicked() {
                                action = Some(ViewAction::PruneMissingTracks);
                            }
                            if ui.button("Clear Cover Cache").clicked() {
                                action = Some(ViewAction::ClearCoverCache);
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // Card 3: Keyboard Shortcuts & About
                    settings_card(ui, "Keyboard Shortcuts & About", |ui| {
                        for (key, desc) in [
                            ("Space", "Play / Pause"),
                            ("N / P", "Next / Previous Track"),
                            ("Left / Right", "Seek -5s / +5s"),
                            ("L", "Toggle Full-Screen Lyrics"),
                            ("Q", "Toggle Up Next Popover"),
                            ("Escape", "Close Up Next or Lyrics"),
                        ] {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(120.0, 20.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(key)
                                                .size(theme::TEXT_META)
                                                .strong()
                                                .color(theme::INK),
                                        );
                                    },
                                );
                                ui.label(
                                    RichText::new(desc)
                                        .size(theme::TEXT_META)
                                        .color(theme::INK_DIM),
                                );
                            });
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "FlacBox Pure-Rust (eframe + wgpu + symphonia + rtrb) v0.1.0",
                            )
                            .size(theme::TEXT_META)
                            .color(theme::INK_FAINT),
                        );
                    });
                });
        });

    action
}

fn settings_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(theme::SETTINGS_CARD)
        .stroke(Stroke::new(1.0_f32, theme::LINE))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 8.0).max(320.0));
            ui.label(
                RichText::new(title)
                    .size(theme::TEXT_SECTION)
                    .strong()
                    .color(theme::INK),
            );
            ui.add_space(12.0);
            add_contents(ui);
        });
}

