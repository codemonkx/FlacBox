use egui::{Color32, CornerRadius, Frame, Margin, Pos2, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;

use super::ViewAction;

const CARD_BG: Color32 = Color32::from_rgb(36, 36, 41);
const TOGGLE_CRIMSON: Color32 = Color32::from_rgb(0xFA, 0x2D, 0x48);
const TOGGLE_OFF_BG: Color32 = Color32::from_rgb(0x38, 0x38, 0x3D);
const STATUS_GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
const ROW_H: f32 = 46.0;

fn label_section() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 115)
}
fn hairline_col() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 14)
}
fn pill_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 20)
}
fn pill_bg_hover() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 36)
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

    let rg_off_id = ui.id().with("settings_rg_off");
    let mut rg_off = ui.ctx().data(|d| d.get_temp::<bool>(rg_off_id)).unwrap_or(false);

    let mesh_id = ui.id().with("settings_dynamic_mesh_lyrics");
    let mut dynamic_mesh = ui.ctx().data(|d| d.get_temp::<bool>(mesh_id)).unwrap_or(true);

    let badges_id = ui.id().with("settings_show_codec_badges");
    let mut show_badges = ui.ctx().data(|d| d.get_temp::<bool>(badges_id)).unwrap_or(true);

    let avail_w = ui.available_width();
    let total_w = (avail_w - 48.0).clamp(640.0, 960.0);
    let side_pad = ((avail_w - total_w) * 0.5).max(24.0);
    let col_gap = 20.0_f32;
    let col_w = ((total_w - col_gap) * 0.5).floor();

    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.vertical(|ui| {
            ui.set_width(total_w);

            // Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Settings")
                        .size(26.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("FlacBox v0.1.0 · Pure-Rust")
                            .size(12.5)
                            .color(label_section()),
                    );
                });
            });
            ui.add_space(22.0);

            // Equal-Height Top Grid (5 uniform 46px rows = 230px per card)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;

                // Left Column: AUDIO & PLAYBACK
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    quiet_section_label(ui, "AUDIO & PLAYBACK");
                    flat_card(ui, col_w, |ui| {
                        // Row 1: Output Backend
                        card_row(ui, |ui| {
                            row_title(ui, "Output Backend", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    clean_selector(
                                        ui,
                                        "settings_output_backend",
                                        backend_display_name(output_mode),
                                        false,
                                        |ui| {
                                            #[cfg(target_os = "linux")]
                                            let choices = [
                                                ("ALSA Direct (hw:X,Y)", true, OutputMode::AlsaDirect),
                                                (
                                                    "PipeWire Rate-Matched",
                                                    true,
                                                    OutputMode::PipeWireRateMatched,
                                                ),
                                                ("Shared (PipeWire/Pulse)", false, OutputMode::Shared),
                                            ];
                                            #[cfg(windows)]
                                            let choices = [
                                                ("WASAPI Exclusive", true, OutputMode::WasapiExclusive),
                                                ("Shared (WASAPI)", false, OutputMode::Shared),
                                            ];
                                            #[cfg(not(any(target_os = "linux", windows)))]
                                            let choices = [("Shared (System)", false, OutputMode::Shared)];

                                            for (label, bp_on, mode) in choices {
                                                if ui
                                                    .selectable_label(output_mode == mode, label)
                                                    .clicked()
                                                {
                                                    action = Some(ViewAction::SetBitPerfect {
                                                        enabled: bp_on,
                                                        mode: Some(mode),
                                                    });
                                                }
                                            }
                                        },
                                    );
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 2: Output Device
                        card_row(ui, |ui| {
                            row_title(ui, "Output Device", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let dev_label = selected_device.unwrap_or("System Default");
                                    clean_selector(
                                        ui,
                                        "settings_output_device",
                                        dev_label,
                                        false,
                                        |ui| {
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
                                                let is_sel =
                                                    selected_device == Some(dev.as_str());
                                                if ui.selectable_label(is_sel, dev).clicked() {
                                                    action = Some(ViewAction::SetOutputDevice(
                                                        Some(dev.clone()),
                                                    ));
                                                }
                                            }
                                        },
                                    );
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 3: Bit-Perfect Exclusive Mode
                        card_row(ui, |ui| {
                            row_title(ui, "Bit-Perfect Exclusive Mode", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if crimson_toggle_pill(
                                        ui,
                                        "settings_bit_perfect_mode",
                                        bit_perfect,
                                        false,
                                    ) {
                                        action = Some(ViewAction::SetBitPerfect {
                                            enabled: !bit_perfect,
                                            mode: None,
                                        });
                                    }
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 4: ReplayGain Normalization
                        let rg_label = if rg_off {
                            "Off"
                        } else if use_album_gain {
                            "Album Mode"
                        } else {
                            "Track Mode"
                        };
                        card_row(ui, |ui| {
                            row_title(ui, "ReplayGain Normalization", bit_perfect);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    clean_selector(
                                        ui,
                                        "settings_replaygain_mode",
                                        rg_label,
                                        bit_perfect,
                                        |ui| {
                                            if ui
                                                .selectable_label(
                                                    !rg_off && use_album_gain,
                                                    "Album Mode",
                                                )
                                                .clicked()
                                            {
                                                rg_off = false;
                                                ui.ctx().data_mut(|d| d.insert_temp(rg_off_id, false));
                                                action = Some(ViewAction::SetReplayGainAlbum(true));
                                            }
                                            if ui
                                                .selectable_label(
                                                    !rg_off && !use_album_gain,
                                                    "Track Mode",
                                                )
                                                .clicked()
                                            {
                                                rg_off = false;
                                                ui.ctx().data_mut(|d| d.insert_temp(rg_off_id, false));
                                                action = Some(ViewAction::SetReplayGainAlbum(false));
                                            }
                                            if ui.selectable_label(rg_off, "Off").clicked() {
                                                rg_off = true;
                                                ui.ctx().data_mut(|d| d.insert_temp(rg_off_id, true));
                                                action = Some(ViewAction::SetReplayGainAlbum(false));
                                            }
                                        },
                                    );
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 5: Hardware Stream
                        let khz = snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0;
                        let bd = snap.bit_depth.unwrap_or(16);
                        let stream_str =
                            format!("{:.1} kHz · {}-bit · {} Underruns", khz, bd, snap.underruns);
                        card_row(ui, |ui| {
                            row_title(ui, "Hardware Stream", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    ui.label(
                                        RichText::new(stream_str)
                                            .size(12.5)
                                            .color(Color32::from_rgba_unmultiplied(
                                                255, 255, 255, 140,
                                            )),
                                    );
                                    let (dot_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(8.0, 8.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        dot_rect.center(),
                                        3.5,
                                        STATUS_GREEN,
                                    );
                                },
                            );
                        });
                    });
                });

                // Right Column: LIBRARY & METADATA
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    quiet_section_label(ui, "LIBRARY & METADATA");
                    flat_card(ui, col_w, |ui| {
                        // Row 1: Local Library
                        card_row(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add_space(7.0);
                                row_title(ui, "Local Library", false);
                                ui.label(
                                    RichText::new(format!(
                                        "{track_count} tracks · {album_count} albums"
                                    ))
                                    .size(11.5)
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 115)),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if flat_pill_btn(ui, "+ Files") {
                                        action = Some(ViewAction::ImportFiles);
                                    }
                                    if flat_pill_btn(ui, "+ Folder") {
                                        action = Some(ViewAction::ImportFolder);
                                    }
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 2: Watched Folder
                        card_row(ui, |ui| {
                            if let Some(first) = watched_folders.first() {
                                let label_str = if watched_folders.len() > 1 {
                                    format!("{first} (+{})", watched_folders.len() - 1)
                                } else {
                                    first.clone()
                                };
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add_space(7.0);
                                    row_title(ui, "Watched Folder", false);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(label_str).size(11.5).color(
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 115),
                                            ),
                                        )
                                        .truncate(),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if subtle_remove_link(ui) {
                                            action = Some(ViewAction::RemoveWatchedFolder(
                                                first.clone(),
                                            ));
                                        }
                                    },
                                );
                            } else {
                                row_title(ui, "Watched Folder", false);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("None configured")
                                                .size(12.5)
                                                .color(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 95,
                                                )),
                                        );
                                    },
                                );
                            }
                        });

                        inset_divider(ui);

                        // Row 3: Supported Formats
                        card_row(ui, |ui| {
                            row_title(ui, "Supported Formats", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("FLAC · ALAC · WAV · AIFF · MP3 · AAC")
                                            .size(12.0)
                                            .color(Color32::from_rgba_unmultiplied(
                                                255, 255, 255, 128,
                                            )),
                                    );
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 4: Library Index
                        card_row(ui, |ui| {
                            row_title(ui, "Library Index", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if flat_pill_btn(ui, "Rescan") {
                                        action = Some(ViewAction::RescanLibrary);
                                    }
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 5: Cache & Missing Files
                        card_row(ui, |ui| {
                            row_title(ui, "Cache & Missing Files", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    if flat_pill_btn(ui, "Rebuild") {
                                        action = Some(ViewAction::ClearCoverCache);
                                    }
                                    if flat_pill_btn(ui, "Prune") {
                                        action = Some(ViewAction::PruneMissingTracks);
                                    }
                                },
                            );
                        });
                    });
                });
            });

            ui.add_space(20.0);

            // Bottom INTERFACE Card
            quiet_section_label(ui, "INTERFACE");
            flat_card(ui, total_w, |ui| {
                let cell_w = ((total_w - 1.0) * 0.5).floor();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    // Left preference cell
                    ui.allocate_ui_with_layout(
                        egui::vec2(cell_w, ROW_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add_space(16.0);
                            row_title(ui, "Dynamic Mesh Background in Lyrics", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(16.0);
                                    if crimson_toggle_pill(
                                        ui,
                                        "settings_toggle_mesh",
                                        dynamic_mesh,
                                        false,
                                    ) {
                                        dynamic_mesh = !dynamic_mesh;
                                        ui.ctx()
                                            .data_mut(|d| d.insert_temp(mesh_id, dynamic_mesh));
                                    }
                                },
                            );
                        },
                    );

                    // 1px vertical hairline divider
                    let (div_rect, _) =
                        ui.allocate_exact_size(egui::vec2(1.0, ROW_H), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(div_rect.center().x, div_rect.min.y + 10.0),
                            Pos2::new(div_rect.center().x, div_rect.max.y - 10.0),
                        ],
                        Stroke::new(1.0_f32, hairline_col()),
                    );

                    // Right preference cell
                    ui.allocate_ui_with_layout(
                        egui::vec2(cell_w, ROW_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add_space(16.0);
                            row_title(ui, "Show Audio Codec Badges in Lists", false);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(16.0);
                                    if crimson_toggle_pill(
                                        ui,
                                        "settings_toggle_badges",
                                        show_badges,
                                        false,
                                    ) {
                                        show_badges = !show_badges;
                                        ui.ctx()
                                            .data_mut(|d| d.insert_temp(badges_id, show_badges));
                                    }
                                },
                            );
                        },
                    );
                });
            });

            ui.add_space(18.0);

            // Quiet borderless single-row SHORTCUTS strip
            quiet_section_label(ui, "SHORTCUTS");
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.spacing_mut().item_spacing.x = 12.0;
                for (idx, (key, desc)) in [
                    ("Space", "Play/Pause"),
                    ("N / P", "Next/Prev"),
                    ("← / →", "Seek"),
                    ("C", "Lyrics"),
                    ("Q", "Up Next"),
                    ("Esc", "Close"),
                ]
                .into_iter()
                .enumerate()
                {
                    if idx > 0 {
                        ui.label(RichText::new("·").size(12.0).color(label_section()));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(key)
                                        .size(11.0)
                                        .strong()
                                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 185)),
                                );
                            });
                        ui.label(RichText::new(desc).size(11.5).color(label_section()));
                    });
                }
            });

            ui.add_space(84.0);
        });
    });

    action
}

fn backend_display_name(mode: OutputMode) -> &'static str {
    match mode {
        OutputMode::AlsaDirect => "ALSA Direct (hw:X,Y)",
        OutputMode::PipeWireRateMatched => "PipeWire Rate-Matched",
        OutputMode::Shared => "Shared (PipeWire/Pulse)",
        OutputMode::WasapiExclusive => "WASAPI Exclusive",
    }
}

fn quiet_section_label(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(text)
                .size(11.5)
                .strong()
                .color(label_section()),
        );
    });
    ui.add_space(6.0);
}

fn flat_card(ui: &mut egui::Ui, width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(CARD_BG)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            add_contents(ui);
        });
}

fn card_row(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(w, ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(16.0);
            ui.set_width((w - 32.0).max(160.0));
            add_contents(ui);
        },
    );
}

fn inset_divider(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x + 16.0, rect.center().y),
            Pos2::new(rect.max.x, rect.center().y),
        ],
        Stroke::new(1.0_f32, hairline_col()),
    );
}

fn row_title(ui: &mut egui::Ui, text: &str, dimmed: bool) {
    ui.label(
        RichText::new(text)
            .size(13.0)
            .color(if dimmed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 110)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 235)
            }),
    );
}

fn clean_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    current_label: &str,
    dimmed: bool,
    add_items: impl FnOnce(&mut egui::Ui),
) {
    let text_col = if dimmed {
        Color32::from_rgba_unmultiplied(255, 255, 255, 85)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 166)
    };
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_col);
        v.widgets.hovered.weak_bg_fill = Color32::from_white_alpha(12);
        v.widgets.hovered.bg_fill = Color32::from_white_alpha(12);
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        v.widgets.active.weak_bg_fill = Color32::from_white_alpha(18);
        v.widgets.active.bg_fill = Color32::from_white_alpha(18);
        v.widgets.active.bg_stroke = Stroke::NONE;
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(format!("{current_label} ⌄"))
            .show_ui(ui, add_items);
    });
}

fn crimson_toggle_pill(ui: &mut egui::Ui, id_salt: &str, on: bool, dimmed: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(38.0, 22.0), Sense::click());
    let anim_t = ui.ctx().animate_bool_responsive(ui.id().with(id_salt), on);

    let on_col = if dimmed {
        TOGGLE_CRIMSON.gamma_multiply(0.45)
    } else {
        TOGGLE_CRIMSON
    };
    let off_col = if dimmed {
        TOGGLE_OFF_BG.gamma_multiply(0.6)
    } else {
        TOGGLE_OFF_BG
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
    let knob_r = 9.0_f32;
    let x_min = rect.min.x + r;
    let x_max = rect.max.x - r;
    let knob_x = x_min + (x_max - x_min) * anim_t;
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, Color32::WHITE);

    resp.clicked()
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn flat_pill_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 18.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(255),
        if resp.hovered() {
            pill_bg_hover()
        } else {
            pill_bg()
        },
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        Color32::from_rgba_unmultiplied(255, 255, 255, 230),
    );
    resp.clicked()
}

fn subtle_remove_link(ui: &mut egui::Ui) -> bool {
    let font = egui::FontId::proportional(12.0);
    let galley = ui
        .painter()
        .layout_no_wrap("Remove".to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 10.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 22.0), Sense::click());
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Remove",
        font,
        if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 125)
        },
    );
    resp.clicked()
}
