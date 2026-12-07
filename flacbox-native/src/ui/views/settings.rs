use egui::{Color32, CornerRadius, Frame, Margin, Pos2, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;
use crate::ui::theme;

use super::ViewAction;

const OUTER_CARD_BG: Color32 = Color32::from_rgb(0x23, 0x23, 0x28);
const INNER_LIST_BG: Color32 = Color32::from_rgb(0x19, 0x19, 0x1D);
const TOGGLE_CRIMSON: Color32 = Color32::from_rgb(0xFA, 0x2D, 0x48);
const TOGGLE_OFF_BG: Color32 = Color32::from_rgb(0x38, 0x38, 0x3D);
const STATUS_GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);

fn outer_stroke() -> Stroke {
    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 15))
}
fn inner_stroke() -> Stroke {
    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 10))
}
fn row_divider_color() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 14)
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
    let total_w = (avail_w - 48.0).clamp(640.0, 1060.0);
    let side_pad = ((avail_w - total_w) * 0.5).max(24.0);
    let col_gap = 16.0_f32;
    let half_w = ((total_w - col_gap) * 0.5).floor();

    ui.add_space(24.0);
    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.vertical(|ui| {
            ui.set_width(total_w);

            // Page Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Settings")
                        .size(24.0)
                        .strong()
                        .color(Color32::WHITE),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("FlacBox Pure-Rust · ALSA Direct Engine")
                            .size(12.5)
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 115)),
                    );
                });
            });
            ui.add_space(16.0);

            // Top Row: 50% / 50% Side-by-Side Cards
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = col_gap;

                // Left Card: Audio & Playback
                ui.vertical(|ui| {
                    ui.set_width(half_w);
                    outer_card(ui, "Audio & Playback", |ui| {
                        inner_list_box(ui, |ui| {
                            // Row 1: Output Backend
                            ui.horizontal(|ui| {
                                ui.set_height(28.0);
                                row_label(ui, "Output Backend", false);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let backend_label = backend_display_name(output_mode);
                                        clean_selector(
                                            ui,
                                            "settings_output_backend",
                                            backend_label,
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

                            list_divider(ui);

                            // Row 2: Output Device
                            ui.horizontal(|ui| {
                                ui.set_height(28.0);
                                row_label(ui, "Output Device", false);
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

                            list_divider(ui);

                            // Row 3: Bit-Perfect Exclusive Mode
                            if let Some(bp) = toggle_row(
                                ui,
                                "settings_bit_perfect_mode",
                                "Bit-Perfect Exclusive Mode",
                                Some("Bypasses mixer & locks hardware sample rate"),
                                bit_perfect,
                                false,
                            ) {
                                action = Some(ViewAction::SetBitPerfect {
                                    enabled: bp,
                                    mode: None,
                                });
                            }

                            list_divider(ui);

                            // Row 4: ReplayGain Normalization
                            let rg_label = if rg_off {
                                "Off"
                            } else if use_album_gain {
                                "Album Mode"
                            } else {
                                "Track Mode"
                            };
                            ui.horizontal(|ui| {
                                ui.set_height(if bit_perfect { 36.0 } else { 28.0 });
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    row_label(ui, "ReplayGain Normalization", bit_perfect);
                                    if bit_perfect {
                                        ui.label(
                                            RichText::new("Auto-bypassed in Bit-Perfect")
                                                .size(11.0)
                                                .color(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 95,
                                                )),
                                        );
                                    }
                                });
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
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rg_off_id, false);
                                                    });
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
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rg_off_id, false);
                                                    });
                                                    action =
                                                        Some(ViewAction::SetReplayGainAlbum(false));
                                                }
                                                if ui.selectable_label(rg_off, "Off").clicked() {
                                                    rg_off = true;
                                                    ui.ctx().data_mut(|d| {
                                                        d.insert_temp(rg_off_id, true);
                                                    });
                                                    action =
                                                        Some(ViewAction::SetReplayGainAlbum(false));
                                                }
                                            },
                                        );
                                    },
                                );
                            });

                            list_divider(ui);

                            // Row 5: Stream Status
                            let khz = snap.sample_rate.unwrap_or(44_100) as f32 / 1000.0;
                            let bd = snap.bit_depth.unwrap_or(16);
                            let stream_str =
                                format!("{:.1} kHz · {}-bit · {} Underruns", khz, bd, snap.underruns);
                            ui.horizontal(|ui| {
                                ui.set_height(24.0);
                                row_label(ui, "Stream Status", false);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.label(
                                            RichText::new(stream_str)
                                                .size(12.0)
                                                .color(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 160,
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
                });

                // Right Card: Library & Metadata
                ui.vertical(|ui| {
                    ui.set_width(half_w);
                    outer_card(ui, "Library & Metadata", |ui| {
                        inner_list_box(ui, |ui| {
                            // Row 1: Library Summary
                            ui.horizontal(|ui| {
                                ui.set_height(28.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{track_count} tracks · {album_count} albums"
                                    ))
                                    .size(13.0)
                                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if compact_pill_btn(ui, "Rescan") {
                                            action = Some(ViewAction::RescanLibrary);
                                        }
                                        if compact_pill_btn(ui, "+ Add Files") {
                                            action = Some(ViewAction::ImportFiles);
                                        }
                                        if compact_pill_btn(ui, "+ Add Folder") {
                                            action = Some(ViewAction::ImportFolder);
                                        }
                                    },
                                );
                            });

                            list_divider(ui);

                            // Row 2: Watched Folders inset list
                            if watched_folders.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.set_height(46.0);
                                    ui.label(
                                        RichText::new(
                                            "No watched folders yet. Click + Add Folder to sync.",
                                        )
                                        .size(12.0)
                                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 95)),
                                    );
                                });
                            } else if watched_folders.len() > 3 {
                                egui::ScrollArea::vertical()
                                    .id_salt("settings_folders_inset")
                                    .max_height(84.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        render_folder_rows(ui, watched_folders, &mut action);
                                    });
                            } else {
                                render_folder_rows(ui, watched_folders, &mut action);
                            }

                            list_divider(ui);

                            // Row 3: Supported Decoders
                            ui.horizontal(|ui| {
                                ui.set_height(26.0);
                                row_label(ui, "Supported Decoders", false);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new("FLAC · ALAC · WAV · AIFF · MP3 · AAC")
                                                .size(12.0)
                                                .color(Color32::from_rgba_unmultiplied(
                                                    255, 255, 255, 115,
                                                )),
                                        );
                                    },
                                );
                            });

                            list_divider(ui);

                            // Row 4: Clean Missing Files & Rebuild Cache
                            ui.horizontal(|ui| {
                                ui.set_height(28.0);
                                row_label(ui, "Clean Missing Files & Rebuild Cache", false);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        if compact_pill_btn(ui, "Rebuild") {
                                            action = Some(ViewAction::ClearCoverCache);
                                        }
                                        if compact_pill_btn(ui, "Prune") {
                                            action = Some(ViewAction::PruneMissingTracks);
                                        }
                                    },
                                );
                            });
                        });
                    });
                });
            });

            ui.add_space(16.0);

            // Bottom Full-Width Card: Interface & Shortcuts (2x2 grid of #19191D pill rows)
            outer_card(ui, "Interface & Shortcuts", |ui| {
                let grid_gap = 12.0_f32;
                let cell_w = ((ui.available_width() - grid_gap) * 0.5).max(240.0);

                // Row 1: Two toggle pill rows
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = grid_gap;
                    inner_pill_row(ui, cell_w, |ui| {
                        if let Some(v) = toggle_row(
                            ui,
                            "settings_toggle_mesh",
                            "Dynamic Mesh Background in Lyrics",
                            None,
                            dynamic_mesh,
                            false,
                        ) {
                            dynamic_mesh = v;
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(mesh_id, v);
                            });
                        }
                    });
                    inner_pill_row(ui, cell_w, |ui| {
                        if let Some(v) = toggle_row(
                            ui,
                            "settings_toggle_badges",
                            "Show Audio Codec Badges in Lists",
                            None,
                            show_badges,
                            false,
                        ) {
                            show_badges = v;
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(badges_id, v);
                            });
                        }
                    });
                });

                ui.add_space(grid_gap);

                // Row 2: Two inline keyboard shortcut pill rows
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = grid_gap;
                    inner_pill_row(ui, cell_w, |ui| {
                        inline_shortcuts_group(
                            ui,
                            &[
                                ("Space", "Play/Pause"),
                                ("N / P", "Next/Prev"),
                                ("← / →", "Seek"),
                            ],
                        );
                    });
                    inner_pill_row(ui, cell_w, |ui| {
                        inline_shortcuts_group(
                            ui,
                            &[("L", "Lyrics"), ("Q", "Queue"), ("Esc", "Close")],
                        );
                    });
                });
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

fn outer_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(OUTER_CARD_BG)
        .stroke(outer_stroke())
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(260.0));
            ui.label(
                RichText::new(title)
                    .size(15.0)
                    .strong()
                    .color(Color32::WHITE),
            );
            ui.add_space(12.0);
            add_contents(ui);
        });
}

fn inner_list_box(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(INNER_LIST_BG)
        .stroke(inner_stroke())
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(220.0));
            add_contents(ui);
        });
}

fn inner_pill_row(ui: &mut egui::Ui, width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(INNER_LIST_BG)
        .stroke(inner_stroke())
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width((width - 28.0).max(160.0));
            add_contents(ui);
        });
}

fn row_label(ui: &mut egui::Ui, text: &str, dimmed: bool) {
    ui.label(
        RichText::new(text)
            .size(theme::TEXT_BODY)
            .color(if dimmed {
                Color32::from_rgba_unmultiplied(255, 255, 255, 115)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 235)
            }),
    );
}

fn list_divider(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x, rect.center().y),
            Pos2::new(rect.max.x, rect.center().y),
        ],
        Stroke::new(1.0_f32, row_divider_color()),
    );
    ui.add_space(6.0);
}

fn clean_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    current_label: &str,
    dimmed: bool,
    add_items: impl FnOnce(&mut egui::Ui),
) {
    let text_col = if dimmed {
        Color32::from_rgba_unmultiplied(255, 255, 255, 90)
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

fn toggle_row(
    ui: &mut egui::Ui,
    id_salt: &str,
    title: &str,
    subtitle: Option<&str>,
    value: bool,
    dimmed: bool,
) -> Option<bool> {
    let mut toggled = None;
    ui.horizontal(|ui| {
        if let Some(sub) = subtitle {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                row_label(ui, title, dimmed);
                ui.label(
                    RichText::new(sub)
                        .size(11.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 105)),
                );
            });
        } else {
            ui.set_height(24.0);
            row_label(ui, title, dimmed);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crimson_toggle_pill(ui, id_salt, value, dimmed) {
                toggled = Some(!value);
            }
        });
    });
    toggled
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

fn compact_pill_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 16.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 22.0), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 255, 255, 34)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(255), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        Color32::from_rgba_unmultiplied(255, 255, 255, 230),
    );
    resp.clicked()
}

fn render_folder_rows(
    ui: &mut egui::Ui,
    watched_folders: &[String],
    action: &mut Option<ViewAction>,
) {
    let total = watched_folders.len();
    for (idx, folder) in watched_folders.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.set_height(24.0);
            paint_folder_icon(ui);
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(
                    RichText::new(folder)
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 195)),
                )
                .truncate(),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if subtle_remove_btn(ui) {
                    *action = Some(ViewAction::RemoveWatchedFolder(folder.clone()));
                }
            });
        });
        if idx + 1 < total {
            ui.add_space(2.0);
        }
    }
}

fn subtle_remove_btn(ui: &mut egui::Ui) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap("Remove".to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 12.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 20.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            Color32::from_white_alpha(20),
        );
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Remove",
        font,
        if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 115)
        },
    );
    resp.clicked()
}

fn paint_folder_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
    let c = rect.center();
    let col = Color32::from_rgba_unmultiplied(255, 255, 255, 130);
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

fn inline_shortcuts_group(ui: &mut egui::Ui, items: &[(&str, &str)]) {
    ui.horizontal(|ui| {
        ui.set_height(24.0);
        ui.spacing_mut().item_spacing.x = 14.0;
        for (key, desc) in items {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 18))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                    ))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(7, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(*key)
                                .size(11.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    });
                ui.label(
                    RichText::new(*desc)
                        .size(12.0)
                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 155)),
                );
            });
        }
    });
}
