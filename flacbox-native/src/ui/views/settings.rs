use egui::{Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke};

use crate::audio::AudioSnapshot;
use crate::bitperfect::OutputMode;

use super::ViewAction;

const CARD_BG: Color32 = Color32::from_rgb(28, 28, 33);
const CARD_BORDER: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18); // ~0.07 white
const PILL_SURFACE: Color32 = Color32::from_rgb(0x24, 0x24, 0x2A);
const BTN_SURFACE: Color32 = Color32::from_rgb(0x26, 0x26, 0x2C);
const BTN_SURFACE_HOVER: Color32 = Color32::from_rgb(0x31, 0x31, 0x39);
const TOGGLE_CRIMSON: Color32 = Color32::from_rgb(0xFA, 0x2D, 0x48);
const TOGGLE_OFF_BG: Color32 = Color32::from_rgb(0x38, 0x38, 0x3D);
const STATUS_GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
const DESTRUCTIVE_RED: Color32 = Color32::from_rgb(0xFF, 0x69, 0x61);
const TOP_ROW_H: f32 = 52.0;
const BOTTOM_BODY_H: f32 = 148.0;

#[derive(Clone, Copy)]
enum HeaderIcon {
    Waveform,
    Layers,
    Sparkle,
    Keyboard,
}

#[derive(Clone, Copy)]
enum BtnIcon {
    None,
    Trash,
    Refresh,
}

fn sub_text() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 115)
}
fn hairline_col() -> Color32 {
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
    let gap = 22.0_f32;
    let col_w = ((total_w - gap) * 0.5).floor();
    let content_h = 678.0_f32;
    let extra_top = ((avail_h - 32.0 - 88.0 - content_h) * 0.5).max(0.0);

    ui.add_space(32.0 + extra_top);
    ui.horizontal(|ui| {
        ui.add_space(side_pad);
        ui.vertical(|ui| {
            ui.set_width(total_w);

            // Full-width Title Bar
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
            ui.add_space(16.0);

            // Top Row: Audio & Playback (left) + Library & Metadata (right)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Top-Left Card: Audio & Playback
                bento_card(ui, col_w, |ui| {
                    inside_card_header(
                        ui,
                        HeaderIcon::Waveform,
                        "Audio & Playback",
                        "Configure how FlacBox plays your music",
                    );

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
                                bordered_selector(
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
                                bordered_selector(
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
                                            let is_sel = selected_device == Some(dev.as_str());
                                            if ui.selectable_label(is_sel, dev).clicked() {
                                                action = Some(ViewAction::SetOutputDevice(Some(
                                                    dev.clone(),
                                                )));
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

                    // Row 4: ReplayGain Normalization (dimmed alpha = 0.42 with Bypassed pill when Bit-Perfect ON)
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
                                    static_bordered_pill(ui, "Bypassed ⌄", true);
                                } else {
                                    bordered_selector(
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
                                                ui.ctx()
                                                    .data_mut(|d| d.insert_temp(rg_off_id, false));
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
                                                ui.ctx()
                                                    .data_mut(|d| d.insert_temp(rg_off_id, false));
                                                action =
                                                    Some(ViewAction::SetReplayGainAlbum(false));
                                            }
                                            if ui.selectable_label(rg_off, "Off").clicked() {
                                                rg_off = true;
                                                ui.ctx()
                                                    .data_mut(|d| d.insert_temp(rg_off_id, true));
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
                                        .color(Color32::from_rgba_unmultiplied(255, 255, 255, 145)),
                                );
                                let (dot_rect, _) =
                                    ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                                ui.painter()
                                    .circle_filled(dot_rect.center(), 3.5, STATUS_GREEN);
                            },
                        );
                    });
                });

                // Top-Right Card: Library & Metadata
                bento_card(ui, col_w, |ui| {
                    inside_card_header(
                        ui,
                        HeaderIcon::Layers,
                        "Library & Metadata",
                        "Organize and manage your music library",
                    );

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
                                if neutral_icon_btn(ui, "+ Add Files", BtnIcon::None) {
                                    action = Some(ViewAction::ImportFiles);
                                }
                                if crimson_solid_btn(ui, "+ Add Folder") {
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
                                    if destructive_icon_btn(ui, "Remove", BtnIcon::Trash) {
                                        action =
                                            Some(ViewAction::RemoveWatchedFolder(first.clone()));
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

                    // Row 3: Supported Audio Codecs (6 individual pill chips)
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
                                ui.spacing_mut().item_spacing.x = 5.0;
                                for codec in ["AAC", "MP3", "AIFF", "WAV", "ALAC", "FLAC"] {
                                    codec_chip(ui, codec);
                                }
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
                                if neutral_icon_btn(ui, "Rescan", BtnIcon::Refresh) {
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
                                if neutral_icon_btn(ui, "Rebuild", BtnIcon::Refresh) {
                                    action = Some(ViewAction::ClearCoverCache);
                                }
                                if destructive_icon_btn(ui, "Prune", BtnIcon::Trash) {
                                    action = Some(ViewAction::PruneMissingTracks);
                                }
                            },
                        );
                    });
                });
            });

            ui.add_space(gap);

            // Bottom Row: Appearance & Behavior (left) + Keyboard Shortcuts (right)
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Bottom-Left Card: Appearance & Behavior (with live 110x132 mini preview card)
                bento_card(ui, col_w, |ui| {
                    inside_card_header(
                        ui,
                        HeaderIcon::Sparkle,
                        "Appearance & Behavior",
                        "Make FlacBox look and behave the way you like",
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), BOTTOM_BODY_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            render_lyrics_mesh_preview(ui, dynamic_mesh, show_badges);

                            let rows_w = (ui.available_width()).max(160.0);
                            let row_h = (BOTTOM_BODY_H - 1.0) * 0.5;
                            ui.vertical(|ui| {
                                ui.set_width(rows_w);
                                ui.spacing_mut().item_spacing.y = 0.0;

                                bento_row(ui, row_h, |ui| {
                                    row_title_sub(
                                        ui,
                                        "Dynamic Mesh in Lyrics",
                                        "Ambient artwork glow in Lyrics view",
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
                                                ui.ctx().data_mut(|d| {
                                                    d.insert_temp(mesh_id, dynamic_mesh)
                                                });
                                            }
                                        },
                                    );
                                });

                                full_hairline_divider(ui);

                                bento_row(ui, row_h, |ui| {
                                    row_title_sub(
                                        ui,
                                        "Codec Badges in Lists",
                                        "Show HI-RES / LOSSLESS badges",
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
                                                ui.ctx().data_mut(|d| {
                                                    d.insert_temp(badges_id, show_badges)
                                                });
                                            }
                                        },
                                    );
                                });
                            });
                        },
                    );
                });

                // Bottom-Right Card: Keyboard Shortcuts (2x3 grid with 1px center divider & 24px gutter)
                bento_card(ui, col_w, |ui| {
                    inside_card_header(
                        ui,
                        HeaderIcon::Keyboard,
                        "Keyboard Shortcuts",
                        "Control FlacBox with ease",
                    );

                    let grid_rows = [
                        (("Space", "Play / Pause"), ("N / P", "Next / Previous")),
                        (("← / →", "Seek ±5s"), ("C", "Full-Screen Lyrics")),
                        (("Q", "Up Next Queue"), ("Esc", "Close Overlay")),
                    ];
                    let sc_row_h = ((BOTTOM_BODY_H - 2.0) / 3.0).floor();
                    let gutter = 24.0_f32;
                    let inner_w = ui.available_width();
                    let cell_w = ((inner_w - gutter - 1.0) * 0.5).max(110.0);

                    for (idx, (left_sc, right_sc)) in grid_rows.into_iter().enumerate() {
                        ui.allocate_ui_with_layout(
                            egui::vec2(inner_w, sc_row_h),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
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
                                    Stroke::new(1.0_f32, hairline_col()),
                                );
                                ui.add_space(gutter * 0.5);
                                shortcut_cell(ui, cell_w, right_sc.0, right_sc.1);
                            },
                        );
                        if idx + 1 < 3 {
                            full_hairline_divider(ui);
                        }
                    }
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

fn bento_card(ui: &mut egui::Ui, width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(CARD_BG)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        ))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width((width - 40.0).max(200.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            add_contents(ui);
        });
}

fn inside_card_header(ui: &mut egui::Ui, icon: HeaderIcon, title: &str, subtitle: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let (badge_rect, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::hover());
        ui.painter().rect_filled(
            badge_rect,
            CornerRadius::same(10),
            Color32::from_rgba_unmultiplied(250, 45, 72, 38),
        );
        paint_header_icon(ui.painter(), badge_rect.center(), icon);

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(15.5).strong().color(Color32::WHITE));
            ui.label(
                RichText::new(subtitle)
                    .size(12.0)
                    .color(Color32::from_rgba_unmultiplied(255, 255, 255, 122)),
            );
        });
    });
    ui.add_space(12.0);
    full_hairline_divider(ui);
}

fn paint_header_icon(painter: &egui::Painter, c: Pos2, icon: HeaderIcon) {
    let col = TOGGLE_CRIMSON;
    match icon {
        HeaderIcon::Waveform => {
            for (dx, half_h) in [
                (-6.0_f32, 3.0_f32),
                (-3.0, 6.5),
                (0.0, 8.5),
                (3.0, 5.5),
                (6.0, 3.5),
            ] {
                let r = Rect::from_center_size(
                    Pos2::new(c.x + dx, c.y),
                    egui::vec2(2.0, half_h * 2.0),
                );
                painter.rect_filled(r, 1.0, col);
            }
        }
        HeaderIcon::Layers => {
            let s = Stroke::new(1.5_f32, col);
            for (dy, w) in [(-4.5_f32, 7.5_f32), (0.0, 8.0), (4.5, 8.0)] {
                if dy < -1.0 {
                    painter.line_segment([Pos2::new(c.x - w, c.y), Pos2::new(c.x, c.y - 4.5)], s);
                    painter.line_segment([Pos2::new(c.x, c.y - 4.5), Pos2::new(c.x + w, c.y)], s);
                    painter.line_segment([Pos2::new(c.x - w, c.y), Pos2::new(c.x, c.y + 4.5)], s);
                    painter.line_segment([Pos2::new(c.x, c.y + 4.5), Pos2::new(c.x + w, c.y)], s);
                } else {
                    painter.line_segment(
                        [Pos2::new(c.x - w, c.y + dy - 1.5), Pos2::new(c.x, c.y + dy + 2.5)],
                        s,
                    );
                    painter.line_segment(
                        [Pos2::new(c.x, c.y + dy + 2.5), Pos2::new(c.x + w, c.y + dy - 1.5)],
                        s,
                    );
                }
            }
        }
        HeaderIcon::Sparkle => {
            let s = Stroke::new(1.6_f32, col);
            painter.line_segment([Pos2::new(c.x, c.y - 7.5), Pos2::new(c.x, c.y + 7.5)], s);
            painter.line_segment([Pos2::new(c.x - 7.5, c.y), Pos2::new(c.x + 7.5, c.y)], s);
            painter.circle_filled(c, 2.4, col);
            painter.circle_filled(Pos2::new(c.x + 6.0, c.y - 6.0), 1.6, col);
        }
        HeaderIcon::Keyboard => {
            let r = Rect::from_center_size(c, egui::vec2(17.0, 12.0));
            painter.rect_stroke(
                r,
                CornerRadius::same(3),
                Stroke::new(1.5_f32, col),
                egui::StrokeKind::Inside,
            );
            for dx in [-4.5_f32, -1.5, 1.5, 4.5] {
                painter.circle_filled(Pos2::new(c.x + dx, c.y - 2.0), 0.9, col);
            }
            painter.line_segment(
                [Pos2::new(c.x - 4.5, c.y + 2.5), Pos2::new(c.x + 4.5, c.y + 2.5)],
                Stroke::new(1.5_f32, col),
            );
        }
    }
}

fn bento_row(ui: &mut egui::Ui, height: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    let w = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(w, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(w);
            add_contents(ui);
        },
    );
}

fn inset_divider(ui: &mut egui::Ui) {
    full_hairline_divider(ui);
}

fn full_hairline_divider(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            Pos2::new(rect.min.x, rect.center().y),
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
                    Color32::from_rgba_unmultiplied(255, 255, 255, 107)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 235)
                }),
        );
        ui.add(
            egui::Label::new(
                RichText::new(subtitle)
                    .size(11.5)
                    .color(if dimmed {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 107)
                    } else {
                        sub_text()
                    }),
            )
            .truncate(),
        );
    });
}

fn bordered_selector(
    ui: &mut egui::Ui,
    id_salt: &str,
    current_label: &str,
    dimmed: bool,
    add_items: impl FnOnce(&mut egui::Ui),
) {
    let text_col = if dimmed {
        Color32::from_rgba_unmultiplied(255, 255, 255, 107)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 215)
    };
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 30.0;
        let v = ui.visuals_mut();
        let border = Stroke::new(1.0_f32, Color32::from_white_alpha(23));
        v.widgets.inactive.weak_bg_fill = PILL_SURFACE;
        v.widgets.inactive.bg_fill = PILL_SURFACE;
        v.widgets.inactive.bg_stroke = border;
        v.widgets.inactive.corner_radius = CornerRadius::same(8);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_col);

        v.widgets.hovered.weak_bg_fill = BTN_SURFACE_HOVER;
        v.widgets.hovered.bg_fill = BTN_SURFACE_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(38));
        v.widgets.hovered.corner_radius = CornerRadius::same(8);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        v.widgets.active.weak_bg_fill = BTN_SURFACE_HOVER;
        v.widgets.active.bg_fill = BTN_SURFACE_HOVER;
        v.widgets.active.bg_stroke = border;
        v.widgets.active.corner_radius = CornerRadius::same(8);
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);

        egui::ComboBox::from_id_salt(id_salt)
            .selected_text(format!("{current_label} ⌄"))
            .show_ui(ui, add_items);
    });
}

fn static_bordered_pill(ui: &mut egui::Ui, label: &str, dimmed: bool) {
    let font = egui::FontId::proportional(12.0);
    let col = if dimmed {
        Color32::from_rgba_unmultiplied(255, 255, 255, 107)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 215)
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), col);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(galley.size().x + 22.0, 30.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(8), PILL_SURFACE);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, Color32::from_white_alpha(16)),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), egui::Align2::CENTER_CENTER, label, font, col);
}

fn codec_chip(ui: &mut egui::Ui, label: &str) {
    let font = egui::FontId::proportional(10.5);
    let col = Color32::from_rgba_unmultiplied(255, 255, 255, 185);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), col);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(galley.size().x + 14.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), PILL_SURFACE);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), egui::Align2::CENTER_CENTER, label, font, col);
}

fn render_lyrics_mesh_preview(ui: &mut egui::Ui, dynamic_mesh: bool, show_badges: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(110.0, 132.0), Sense::hover());
    let p = ui.painter();

    if dynamic_mesh {
        p.rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(24, 16, 20));
        p.circle_filled(
            Pos2::new(rect.min.x + 34.0, rect.min.y + 42.0),
            44.0,
            Color32::from_rgba_unmultiplied(250, 45, 72, 78),
        );
        p.circle_filled(
            Pos2::new(rect.max.x - 24.0, rect.max.y - 34.0),
            38.0,
            Color32::from_rgba_unmultiplied(255, 120, 72, 54),
        );
    } else {
        p.rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(22, 22, 26));
        p.rect_filled(
            Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.center().y)),
            CornerRadius::same(12),
            Color32::from_rgba_unmultiplied(255, 255, 255, 6),
        );
    }

    p.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
        egui::StrokeKind::Inside,
    );

    // Mini album cover inside preview
    let art = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 46.0), egui::vec2(52.0, 52.0));
    p.rect_filled(
        art,
        CornerRadius::same(8),
        if dynamic_mesh {
            Color32::from_rgb(48, 22, 30)
        } else {
            Color32::from_rgb(36, 36, 42)
        },
    );
    p.circle_filled(
        art.center(),
        14.0,
        if dynamic_mesh {
            TOGGLE_CRIMSON
        } else {
            Color32::from_white_alpha(64)
        },
    );
    p.circle_filled(art.center(), 6.0, Color32::from_rgb(20, 20, 24));

    if show_badges {
        let badge = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + 84.0), egui::vec2(46.0, 14.0));
        p.rect_filled(badge, 4.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
        p.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            "HI-RES",
            egui::FontId::proportional(8.0),
            Color32::from_white_alpha(220),
        );
    }

    // Miniature lyric lines
    for (dy, w, a) in [(104.0_f32, 64.0_f32, 210_u8), (114.0, 48.0, 110), (122.0, 56.0, 70)] {
        let line = Rect::from_center_size(Pos2::new(rect.center().x, rect.min.y + dy), egui::vec2(w, 4.0));
        p.rect_filled(line, 2.0, Color32::from_white_alpha(a));
    }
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

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn neutral_icon_btn(ui: &mut egui::Ui, label: &str, icon: BtnIcon) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let icon_pad = if matches!(icon, BtnIcon::None) { 0.0 } else { 15.0 };
    let w = galley.size().x + 20.0 + icon_pad;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::click());
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(8),
        if resp.hovered() {
            BTN_SURFACE_HOVER
        } else {
            BTN_SURFACE
        },
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
        egui::StrokeKind::Inside,
    );
    let text_col = Color32::from_rgba_unmultiplied(255, 255, 255, 230);
    if matches!(icon, BtnIcon::Refresh) {
        paint_refresh_icon(ui.painter(), Pos2::new(rect.min.x + 15.0, rect.center().y), text_col);
    }
    ui.painter().text(
        Pos2::new(rect.center().x + icon_pad * 0.45, rect.center().y),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        text_col,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn crimson_solid_btn(ui: &mut egui::Ui, label: &str) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let w = galley.size().x + 22.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgb(0xFF, 0x3D, 0x56)
    } else {
        TOGGLE_CRIMSON
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        Color32::WHITE,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn destructive_icon_btn(ui: &mut egui::Ui, label: &str, icon: BtnIcon) -> bool {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), DESTRUCTIVE_RED);
    let icon_pad = if matches!(icon, BtnIcon::None) { 0.0 } else { 15.0 };
    let w = galley.size().x + 20.0 + icon_pad;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 30.0), Sense::click());
    let fill = if resp.hovered() {
        Color32::from_rgba_unmultiplied(255, 69, 58, 56)
    } else {
        Color32::from_rgba_unmultiplied(255, 69, 58, 36)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 69, 58, 64)),
        egui::StrokeKind::Inside,
    );
    if matches!(icon, BtnIcon::Trash) {
        paint_trash_icon(
            ui.painter(),
            Pos2::new(rect.min.x + 15.0, rect.center().y),
            DESTRUCTIVE_RED,
        );
    }
    ui.painter().text(
        Pos2::new(rect.center().x + icon_pad * 0.45, rect.center().y),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        DESTRUCTIVE_RED,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn paint_trash_icon(painter: &egui::Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.25_f32, col);
    painter.line_segment([Pos2::new(c.x - 4.5, c.y - 3.5), Pos2::new(c.x + 4.5, c.y - 3.5)], s);
    painter.line_segment([Pos2::new(c.x - 1.8, c.y - 5.2), Pos2::new(c.x + 1.8, c.y - 5.2)], s);
    let body = Rect::from_min_max(Pos2::new(c.x - 3.2, c.y - 3.0), Pos2::new(c.x + 3.2, c.y + 4.8));
    painter.rect_stroke(body, CornerRadius::same(1), s, egui::StrokeKind::Inside);
}

fn paint_refresh_icon(painter: &egui::Painter, c: Pos2, col: Color32) {
    let s = Stroke::new(1.25_f32, col);
    let r = 4.2_f32;
    let mut pts = Vec::with_capacity(12);
    for i in 0..=10 {
        let a = -0.4 + (i as f32 / 10.0) * 4.8;
        pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    painter.add(egui::Shape::line(pts, s));
    painter.line_segment([Pos2::new(c.x + 3.2, c.y - 4.8), Pos2::new(c.x + 4.2, c.y - 1.8)], s);
    painter.line_segment([Pos2::new(c.x + 1.2, c.y - 2.2), Pos2::new(c.x + 4.2, c.y - 1.8)], s);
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
                let (badge_rect, _) =
                    ui.allocate_exact_size(egui::vec2(46.0, 22.0), Sense::hover());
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
