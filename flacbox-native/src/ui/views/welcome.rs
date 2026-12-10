use egui::{CornerRadius, Frame, Margin, RichText, Sense, Stroke};

use crate::ui::theme;

use super::ViewAction;

pub fn render_welcome(ui: &mut egui::Ui) -> Option<ViewAction> {
    let mut action = None;

    egui::ScrollArea::vertical()
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);

            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(128.0, 128.0), Sense::hover());
            ui.painter().rect_filled(
                icon_rect,
                CornerRadius::same(24),
                theme::ACCENT_BRIGHT.gamma_multiply(0.16),
            );
            ui.painter().text(
                icon_rect.center(),
                egui::Align2::CENTER_CENTER,
                "♫",
                egui::FontId::proportional(54.0),
                theme::ACCENT_BRIGHT,
            );

            ui.add_space(20.0);
            ui.label(
                RichText::new("Welcome to FlacBox")
                    .size(theme::TEXT_HERO)
                    .strong()
                    .color(theme::INK),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "A local listening player for your music. No streaming, no accounts — just your files.",
                )
                .size(theme::TEXT_BODY)
                .color(theme::INK_DIM),
            );

            ui.add_space(24.0);
            Frame::new()
                .fill(theme::GLASS_SOFT)
                .stroke(Stroke::new(1.0_f32, theme::LINE))
                .corner_radius(theme::card_rounding())
                .inner_margin(Margin::same(20))
                .show(ui, |ui| {
                    ui.set_max_width(580.0);
                    ui.label(
                        RichText::new("Supported Formats")
                            .size(theme::TEXT_SECTION)
                            .strong()
                            .color(theme::INK),
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        for fmt in ["FLAC", "WAV", "MP3", "M4A", "AAC", "OGG", "OPUS", "ALAC", "AIFF"] {
                            Frame::new()
                                .fill(theme::BADGE)
                                .stroke(Stroke::new(1.0_f32, theme::LINE))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::symmetric(12, 5))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(fmt)
                                                .size(theme::TEXT_META)
                                                .strong()
                                                .color(theme::INK_SOFT),
                                        )
                                        .wrap_mode(egui::TextWrapMode::Extend),
                                    );
                                });
                        }
                    });
                });

            ui.add_space(24.0);
            let btn_spacing = 12.0_f32;
            let row_w = 200.0 + btn_spacing + 140.0;
            ui.allocate_ui_with_layout(
                egui::vec2(row_w, 42.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = btn_spacing;
                    let btn_folder = egui::Button::new(
                        RichText::new("Import Music Folder")
                            .size(theme::TEXT_NAV)
                            .strong()
                            .color(theme::INK),
                    )
                    .min_size(egui::vec2(200.0, 42.0))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add(btn_folder).clicked() {
                        action = Some(ViewAction::ImportFolder);
                    }

                    let btn_files = egui::Button::new(
                        RichText::new("Import Files")
                            .size(theme::TEXT_NAV)
                            .color(theme::INK_SOFT),
                    )
                    .min_size(egui::vec2(140.0, 42.0))
                    .corner_radius(CornerRadius::same(10));
                    if ui.add(btn_files).clicked() {
                        action = Some(ViewAction::ImportFiles);
                    }
                },
            );

            ui.add_space(14.0);
            ui.label(
                RichText::new("Privacy-first • Local-only • Bit-Perfect Ready")
                    .size(theme::TEXT_META)
                    .color(theme::INK_FAINT),
            );
        });
    });

    action
}

