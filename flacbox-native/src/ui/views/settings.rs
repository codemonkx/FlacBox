use egui::{Color32, CornerRadius, Frame, Margin, Pos2, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;

use super::ViewAction;

const CARD_BG: Color32 = Color32::from_rgb(35, 35, 40);
const TOGGLE_CRIMSON: Color32 = Color32::from_rgb(0xFA, 0x2D, 0x48);
const TOGGLE_OFF_BG: Color32 = Color32::from_rgb(0x38, 0x38, 0x3D);
const STATUS_GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
const DESTRUCTIVE_RED: Color32 = Color32::from_rgb(0xFF, 0x69, 0x61);
const TOP_ROW_H: f32 = 58.0;
const BOTTOM_CARD_H: f32 = 138.0;

fn label_section() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 115)
}
fn sub_text() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 110)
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
    let avail_h = ui.available_height();
    let total_w = (avail_w - 96.0).clamp(640.0, 1320.0);
    let side_pad = ((avail_w - total_w) * 0.5).max(48.0);
    let gap = 24.0_f32;
    let col_w = ((total_w - gap) * 0.5).floor();
    let content_h = 564.0_f32;
    let extra_top = ((avail_h - 36.0 - 88.0 - content_h) * 0.5).max(0.0);

    ui.add_space(36.0 + extra_top);
    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.vertical(|ui| {
            ui.set_width(total_w);

            // Full-width Title Bar (clean borderless metadata text on right)
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Settings")
                        .size(28.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("FlacBox v0.1.0 · Pure-Rust ALSA Engine")
                            .size(12.5)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 107)),
                    );
                });
            });
            ui.add_space(20.0);

            // Top Row: AUDIO & PLAYBACK (left) + LIBRARY & METADATA (right)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Top-Left Card: AUDIO & PLAYBACK
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    quiet_section_label(ui, "AUDIO & PLAYBACK");
                    bento_card(ui, col_w, None, |ui| {
                        // Row 1: Output Backend
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Output Backend",
                                "Direct hardware path or system mixer",
                                false,
                            );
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
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Output Device",
                                "Target DAC or audio interface",
                                false,
                            );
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
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Bit-Perfect Exclusive Mode",
                                "Lock hardware sample rate & bypass resampling",
                                false,
                            );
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

                        // Row 4: ReplayGain Normalization (dimmed with Bypassed when Bit-Perfect is ON)
                        let rg_label = if bit_perfect {
                            "Bypassed"
                        } else if rg_off {
                            "Off"
                        } else if use_album_gain {
                            "Album Mode"
                        } else {
                            "Track Mode"
                        };
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "ReplayGain Normalization",
                                "Volume leveling; auto-bypassed in Bit-Perfect",
                                bit_perfect,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if bit_perfect {
                                        ui.label(
                                            RichText::new("Bypassed")
                                                .size(12.5)
                                                .color(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 97,
                                                )),
                                        );
                                    } else {
                                        clean_selector(
                                            ui,
                                            "settings_replaygain_mode",
                                            rg_label,
                                            false,
                                            |ui| {
                                                if ui
                                                    .selectable_label(
                                                        !rg_off && use_album_gain,
                                                        "Album Mode",
                                                    )
                                                    .clicked()
                                                {
                                                    rg_off = false;
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rg_off_id, false)
                                                    });
                                                    action =
                                                        Some(ViewAction::SetReplayGainAlbum(true));
                                                }
                                                if ui
                                                    .selectable_label(
                                                        !rg_off && !use_album_gain,
                                                        "Track Mode",
                                                    )
                                                    .clicked()
                                                {
                                                    rg_off = false;
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rg_off_id, false)
                                                    });
                                                    action =
                                                        Some(ViewAction::SetReplayGainAlbum(false));
                                                }
                                                if ui.selectable_label(rg_off, "Off").clicked() {
                                                    rg_off = true;
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rg_off_id, true)
                                                    });
                                                    action =
                                                        Some(ViewAction::SetReplayGainAlbum(false));
                                                }
                                            },
                                        );
                                    }
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 5: Active Hardware Stream
                        let khz = snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0;
                        let bd = snap.bit_depth.unwrap_or(16);
                        let stream_str =
                            format!("{:.1} kHz · {}-bit · {} Underruns", khz, bd, snap.underruns);
                        bento_row(ui, TOP_ROW_H, |ui| {
                            ui.label(
                                RichText::new("Active Hardware Stream")
                                    .size(13.0)
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 235)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    ui.label(
                                        RichText::new(stream_str)
                                            .size(12.5)
                                            .color(Color32::from_rgba_unmultiplied(
                                                255, 255, 255, 145,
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

                // Top-Right Card: LIBRARY & METADATA
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    quiet_section_label(ui, "LIBRARY & METADATA");
                    bento_card(ui, col_w, None, |ui| {
                        // Row 1: Local Music Collection
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Local Music Collection",
                                &format!("{track_count} tracks · {album_count} albums indexed"),
                                false,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if flat_pill_btn(ui, "+ Add Files") {
                                        action = Some(ViewAction::ImportFiles);
                                    }
                                    if crimson_tinted_pill_btn(ui, "+ Add Folder") {
                                        action = Some(ViewAction::ImportFolder);
                                    }
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 2: Watched Directory
                        bento_row(ui, TOP_ROW_H, |ui| {
                            if let Some(first) = watched_folders.first() {
                                let label_str = if watched_folders.len() > 1 {
                                    format!("{first} (+{})", watched_folders.len() - 1)
                                } else {
                                    first.clone()
                                };
                                row_title_sub(ui, "Watched Directory", &label_str, false);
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
                                row_title_sub(
                                    ui,
                                    "Watched Directory",
                                    "No watched folders configured",
                                    false,
                                );
                            }
                        });

                        inset_divider(ui);

                        // Row 3: Supported Audio Codecs
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Supported Audio Codecs",
                                "Native bit-accurate decoding",
                                false,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("FLAC · ALAC · WAV · AIFF · MP3 · AAC")
                                            .size(12.0)
                                            .color(Color32::from_rgba_unmultiplied(
                                                255, 255, 255, 130,
                                            )),
                                    );
                                },
                            );
                        });

                        inset_divider(ui);

                        // Row 4: Library Index
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Library Index",
                                "Scan folders for new or updated tracks",
                                false,
                            );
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

                        // Row 5: Database & Artwork Cache
                        bento_row(ui, TOP_ROW_H, |ui| {
                            row_title_sub(
                                ui,
                                "Database & Artwork Cache",
                                "Clean missing files or refresh covers",
                                false,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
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

            ui.add_space(gap);

            // Bottom Row: APPEARANCE & BEHAVIOR (left) + KEYBOARD SHORTCUTS (right)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Bottom-Left Card: APPEARANCE & BEHAVIOR
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    quiet_section_label(ui, "APPEARANCE & BEHAVIOR");
                    bento_card(ui, col_w, Some(BOTTOM_CARD_H), |ui| {
                        let row_h = (BOTTOM_CARD_H - 1.0) * 0.5;
                        bento_row(ui, row_h, |ui| {
                            row_title_sub(
                                ui,
                                "Dynamic Mesh Background in Lyrics",
                                "Ambient album-art color wash in full-screen Lyrics",
                                false,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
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
                        });

                        inset_divider(ui);

                        bento_row(ui, row_h, |ui| {
                            row_title_sub(
                                ui,
                                "Show Audio Codec Badges in Lists",
                                "Display Hi-Res / Bit-Depth badges on albums & tracks",
                                false,
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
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
                        });
                    });
                });

                // Bottom-Right Card: KEYBOARD SHORTCUTS (2x3 grid with 1px center divider & 24px gutter)
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    quiet_section_label(ui, "KEYBOARD SHORTCUTS");
                    bento_card(ui, col_w, Some(BOTTOM_CARD_H), |ui| {
                        let grid_rows = [
                            (("Space", "Play / Pause"), ("N / P", "Next / Previous")),
                            (("← / →", "Seek ±5s"), ("C", "Full-Screen Lyrics")),
                            (("Q", "Up Next Queue"), ("Esc", "Close Overlay")),
                        ];
                        let sc_row_h = ((BOTTOM_CARD_H - 2.0) / 3.0).floor();
                        let gutter = 24.0_f32;
                        let cell_w = ((col_w - 32.0 - gutter - 1.0) * 0.5).max(120.0);

                        for (idx, (left_sc, right_sc)) in grid_rows.into_iter().enumerate() {
                            bento_row(ui, sc_row_h, |ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                shortcut_cell(ui, cell_w, left_sc.0, left_sc.1);
                                ui.add_space(gutter * 0.5);
                                let (vdiv, _) = ui.allocate_exact_size(
                                    egui::vec2(1.0, sc_row_h),
                                    Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(vdiv.center().x, vdiv.min.y + 6.0),
                                        Pos2::new(vdiv.center().x, vdiv.max.y - 6.0),
                                    ],
                                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 15)),
                                );
                                ui.add_space(gutter * 0.5);
                                shortcut_cell(ui, cell_w, right_sc.0, right_sc.1);
                            });
                            if idx + 1 < 3 {
                                inset_divider(ui);
                            }
                        }
                    });
                });
            });

            ui.add_space(88.0);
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

fn bento_card(
    ui: &mut egui::Ui,
    width: f32,
    fixed_height: Option<f32>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(CARD_BG)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(width);
            if let Some(h) = fixed_height {
                ui.set_min_height(h);
            }
            ui.spacing_mut().item_spacing.y = 0.0;
            add_contents(ui);
        });
}

fn bento_row(ui: &mut egui::Ui, height: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(w, height),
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

fn row_title_sub(ui: &mut egui::Ui, title: &str, subtitle: &str, dimmed: bool) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            RichText::new(title)
                .size(13.0)
                .color(if dimmed {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 97)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 235)
                }),
        );
        ui.add(
            egui::Label::new(
                RichText::new(subtitle)
                    .size(11.5)
                    .color(if dimmed {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 97)
                    } else {
                        sub_text()
                    }),
            )
            .truncate(),
        );
    });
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
        Color32::from_rgba_unmultiplied(255, 255, 255, 175)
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
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 22.0), Sense::click());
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
    let w = galley.size().x + 20.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(8),
        if resp.hovered() {
            Color32::from_rgb(0x3A, 0x3A, 0x42)
        } else {
            Color32::from_rgb(0x2C, 0x2C, 0x32)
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

fn crimson_tinted_pill_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 22.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(0xFF, 0x3D, 0x56)
    } else {
        TOGGLE_CRIMSON
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        Color32::WHITE,
    );
    resp.clicked()
}

fn subtle_remove_link(ui: &mut egui::Ui) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap("Remove".to_string(), font.clone(), DESTRUCTIVE_RED);
    let w = galley.size().x + 20.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 28.0), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 69, 58, 56)
    } else {
        Color32::from_rgba_unmultiplied(255, 69, 58, 36)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Remove",
        font,
        DESTRUCTIVE_RED,
    );
    resp.clicked()
}

fn shortcut_cell(ui: &mut egui::Ui, width: f32, key: &str, desc: &str) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, 28.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(
                RichText::new(desc)
                    .size(12.5)
                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 185)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let font = egui::FontId::proportional(11.0);
                let galley = ui
                    .painter()
                    .layout_no_wrap(key.to_string(), font.clone(), Color32::WHITE);
                let badge_w = 46.0_f32;
                let (badge_rect, _) =
                    ui.allocate_exact_size(egui::vec2(badge_w, 22.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(6),
                    Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                );
                ui.painter().text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    key,
                    font,
                    Color32::WHITE,
                );
            });
        },
    );
}
