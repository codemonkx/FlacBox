use egui::{CornerRadius, Margin, RichText, Sense, Stroke};

use super::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavView {
    Albums,
    Recent,
    Artists,
    Songs,
    Favorites,
    HiRes,
    Settings,
    SearchResults,
}

pub enum SidebarAction {
    Navigate(NavView),
    ShuffleLibrary,
}

#[allow(clippy::too_many_arguments)]
pub fn render_sidebar(
    ui: &mut egui::Ui,
    active_view: NavView,
    search: &mut String,
    focus_search: bool,
    album_count: usize,
    track_count: usize,
    artist_count: usize,
    hires_count: usize,
    fav_count: usize,
) -> (Option<SidebarAction>, bool) {
    let mut action = None;
    let mut search_focused = false;
    let alpha = ui.opacity().clamp(0.0, 1.0);
    let c = |color: egui::Color32| color.gamma_multiply(alpha);

    // 1. Header: #FA2D48 icon badge + FlacBox title + Bit-Perfect Lossless status
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (badge_rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), Sense::hover());
        ui.painter()
            .rect_filled(badge_rect, 8.0, c(egui::Color32::from_rgb(0xFA, 0x2D, 0x48)));
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "♫",
            egui::FontId::proportional(14.5),
            c(egui::Color32::WHITE),
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new("FlacBox")
                    .size(16.0)
                    .strong()
                    .color(c(egui::Color32::WHITE)),
            );
            ui.label(
                RichText::new("Bit-Perfect Lossless")
                    .size(10.0)
                    .color(c(egui::Color32::from_white_alpha(115))),
            );
        });
    });

    // 2. Frosted Search Pill (10px radius, rgba(255,255,255,0.06))
    ui.add_space(14.0);
    egui::Frame::new()
        .fill(c(egui::Color32::from_white_alpha(15)))
        .stroke(Stroke::new(1.0_f32, c(egui::Color32::from_white_alpha(20))))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0;
                let (mag_rect, _) =
                    ui.allocate_exact_size(egui::vec2(14.0, 14.0), Sense::hover());
                let mc = mag_rect.center() - egui::vec2(1.0, 1.0);
                let icon_col = c(egui::Color32::from_white_alpha(135));
                ui.painter().circle_stroke(mc, 4.2, Stroke::new(1.4_f32, icon_col));
                ui.painter().line_segment(
                    [mc + egui::vec2(3.0, 3.0), mc + egui::vec2(6.2, 6.2)],
                    Stroke::new(1.5_f32, icon_col),
                );

                let text_w = (ui.available_width() - 20.0).max(40.0);
                let search_resp = ui.add_sized(
                    egui::vec2(text_w, 16.0),
                    egui::TextEdit::singleline(search)
                        .id(egui::Id::new("sidebar_search_input"))
                        .frame(false)
                        .hint_text("Search"),
                );
                if focus_search {
                    search_resp.request_focus();
                }
                search_focused = search_resp.has_focus() || focus_search;
                if search_resp.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    if !search.is_empty() {
                        search.clear();
                        if active_view == NavView::SearchResults {
                            action = Some(SidebarAction::Navigate(NavView::Albums));
                        }
                    } else {
                        search_resp.surrender_focus();
                    }
                }
                if search_resp.changed() && !search.trim().is_empty() {
                    action = Some(SidebarAction::Navigate(NavView::SearchResults));
                }

                if search.is_empty() {
                    let (hint_rect, _) =
                        ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
                    ui.painter().rect_filled(
                        hint_rect,
                        CornerRadius::same(4),
                        c(egui::Color32::from_white_alpha(16)),
                    );
                    ui.painter().rect_stroke(
                        hint_rect,
                        CornerRadius::same(4),
                        Stroke::new(1.0_f32, c(egui::Color32::from_white_alpha(24))),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        hint_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "/",
                        egui::FontId::monospace(10.0),
                        c(egui::Color32::from_white_alpha(125)),
                    );
                } else {
                    let (clr_rect, clr_resp) =
                        ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());
                    let cc = clr_rect.center();
                    ui.painter().circle_filled(
                        cc,
                        7.0,
                        c(egui::Color32::from_white_alpha(if clr_resp.hovered() { 48 } else { 26 })),
                    );
                    let xs = Stroke::new(1.3_f32, c(egui::Color32::from_white_alpha(200)));
                    ui.painter().line_segment(
                        [cc + egui::vec2(-2.6, -2.6), cc + egui::vec2(2.6, 2.6)],
                        xs,
                    );
                    ui.painter().line_segment(
                        [cc + egui::vec2(-2.6, 2.6), cc + egui::vec2(2.6, -2.6)],
                        xs,
                    );
                    if clr_resp.clicked() {
                        search.clear();
                        action = Some(SidebarAction::Navigate(NavView::Albums));
                    }
                }
            });
        });

    // 3. LIBRARY Section (Albums first)
    ui.add_space(16.0);
    section_label(ui, "LIBRARY");
    ui.spacing_mut().item_spacing.y = 3.0;
    for (label, icon, view, count) in [
        ("Albums", "⊞", NavView::Albums, Some(album_count)),
        ("Recently Added", "◷", NavView::Recent, Some(album_count)),
        ("Artists", "♪", NavView::Artists, Some(artist_count)),
        ("Songs", "≡", NavView::Songs, Some(track_count)),
    ] {
        if nav_item(ui, label, icon, count, active_view == view) {
            action = Some(SidebarAction::Navigate(view));
        }
    }

    // 4. Subtle Hairline Divider + COLLECTIONS / QUICK ACCESS Section
    ui.add_space(10.0);
    sidebar_divider(ui, alpha);
    ui.add_space(10.0);
    section_label(ui, "COLLECTIONS");
    if nav_item(
        ui,
        "Favorites",
        "♥",
        Some(fav_count),
        active_view == NavView::Favorites,
    ) {
        action = Some(SidebarAction::Navigate(NavView::Favorites));
    }
    if nav_item(
        ui,
        "Hi-Res 24-Bit",
        "✦",
        Some(hires_count),
        active_view == NavView::HiRes,
    ) {
        action = Some(SidebarAction::Navigate(NavView::HiRes));
    }
    if nav_item(ui, "Shuffle Library", "⇄", None, false) {
        action = Some(SidebarAction::ShuffleLibrary);
    }

    // 5. Bottom Footer: hairline divider + full-width rounded Settings pill
    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.add_space(2.0);
        if settings_nav_item(ui, active_view == NavView::Settings) {
            action = Some(SidebarAction::Navigate(NavView::Settings));
        }
        ui.add_space(8.0);
        sidebar_divider(ui, alpha);
    });

    (action, search_focused)
}

fn sidebar_divider(ui: &mut egui::Ui, alpha: f32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            egui::Pos2::new(rect.min.x + 4.0, rect.center().y),
            egui::Pos2::new(rect.max.x - 4.0, rect.center().y),
        ],
        Stroke::new(
            1.0_f32,
            egui::Color32::from_white_alpha((18.0 * alpha).round() as u8),
        ),
    );
}

fn section_label(ui: &mut egui::Ui, title: &str) {
    let alpha = ui.opacity().clamp(0.0, 1.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(title)
                .size(10.5)
                .strong()
                .color(egui::Color32::from_white_alpha((95.0 * alpha).round() as u8)),
        );
    });
    ui.add_space(4.0);
}

fn nav_item(
    ui: &mut egui::Ui,
    label: &str,
    icon: &str,
    count: Option<usize>,
    selected: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 33.0), Sense::click());
    let alpha = ui.opacity().clamp(0.0, 1.0);
    let c = |color: egui::Color32| color.gamma_multiply(alpha);

    let fill = if selected {
        c(egui::Color32::from_rgba_unmultiplied(250, 45, 72, 51))
    } else if resp.hovered() {
        c(egui::Color32::from_white_alpha(13))
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), fill);
    }

    if selected {
        let bar = egui::Rect::from_center_size(
            egui::Pos2::new(rect.min.x + 2.5, rect.center().y),
            egui::vec2(3.0, 16.0),
        );
        ui.painter().rect_filled(
            bar,
            CornerRadius::same(2),
            c(egui::Color32::from_rgb(0xFA, 0x2D, 0x48)),
        );
    }

    let icon_col = c(if selected {
        egui::Color32::from_rgb(0xFA, 0x2D, 0x48)
    } else {
        theme::INK_DIM
    });
    ui.painter().text(
        egui::Pos2::new(rect.min.x + 20.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(13.0),
        icon_col,
    );

    let text_col = c(if selected {
        egui::Color32::WHITE
    } else {
        theme::INK_DIM
    });
    let text_pos = egui::Pos2::new(rect.min.x + 35.0, rect.center().y);
    if selected {
        let galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(theme::TEXT_NAV),
            text_col,
        );
        let pos = egui::Pos2::new(text_pos.x, text_pos.y - galley.size().y * 0.5);
        ui.painter().galley(pos, galley.clone(), text_col);
        ui.painter().galley(pos + egui::vec2(0.35, 0.0), galley, text_col);
    } else {
        ui.painter().text(
            text_pos,
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(theme::TEXT_NAV),
            text_col,
        );
    }

    if let Some(n) = count {
        ui.painter().text(
            egui::Pos2::new(rect.max.x - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            n.to_string(),
            egui::FontId::monospace(10.5),
            c(egui::Color32::from_white_alpha(if selected { 145 } else { 85 })),
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn settings_nav_item(ui: &mut egui::Ui, selected: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 34.0), Sense::click());
    let alpha = ui.opacity().clamp(0.0, 1.0);
    let c = |color: egui::Color32| color.gamma_multiply(alpha);
    let fill = if selected {
        c(egui::Color32::from_rgba_unmultiplied(250, 45, 72, 51))
    } else if resp.hovered() {
        c(egui::Color32::from_white_alpha(13))
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), fill);
    }
    if selected {
        let bar = egui::Rect::from_center_size(
            egui::Pos2::new(rect.min.x + 2.5, rect.center().y),
            egui::vec2(3.0, 16.0),
        );
        ui.painter().rect_filled(
            bar,
            CornerRadius::same(2),
            c(egui::Color32::from_rgb(0xFA, 0x2D, 0x48)),
        );
    }
    let icon_col = c(if selected {
        egui::Color32::from_rgb(0xFA, 0x2D, 0x48)
    } else {
        theme::INK_DIM
    });
    let gc = egui::Pos2::new(rect.min.x + 20.0, rect.center().y);
    let gear_stroke = Stroke::new(1.35_f32, icon_col);
    ui.painter().circle_stroke(gc, 2.8, gear_stroke);
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
        let dir = egui::vec2(angle.cos(), angle.sin());
        ui.painter()
            .line_segment([gc + dir * 4.0, gc + dir * 5.8], Stroke::new(1.5_f32, icon_col));
    }
    ui.painter().text(
        egui::Pos2::new(rect.min.x + 35.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Settings",
        egui::FontId::proportional(theme::TEXT_NAV),
        c(if selected {
            egui::Color32::WHITE
        } else {
            theme::INK_DIM
        }),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}
