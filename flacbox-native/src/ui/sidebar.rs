use egui::{CornerRadius, Margin, RichText, Sense, Stroke};

use super::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavView {
    Recent,
    Albums,
    Artists,
    Songs,
    Settings,
    SearchResults,
}

pub enum SidebarAction {
    Navigate(NavView),
}

pub fn render_sidebar(
    ui: &mut egui::Ui,
    active_view: NavView,
    search: &mut String,
    focus_search: bool,
) -> (Option<SidebarAction>, bool) {
    let mut action = None;
    let mut search_focused = false;
    let alpha = ui.opacity().clamp(0.0, 1.0);
    let c = |color: egui::Color32| color.gamma_multiply(alpha);

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (badge_rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
        ui.painter()
            .rect_filled(badge_rect, 6.0, c(theme::ACCENT_BRIGHT));
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "♫",
            egui::FontId::proportional(13.0),
            c(theme::INK),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("FlacBox")
                .size(theme::TEXT_APP)
                .strong()
                .color(c(theme::INK)),
        );
    });

    ui.add_space(12.0);
    egui::Frame::new()
        .fill(c(egui::Color32::from_white_alpha(15)))
        .stroke(Stroke::new(1.0_f32, c(egui::Color32::from_white_alpha(18))))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // Crisp vector magnifying glass icon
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
                            action = Some(SidebarAction::Navigate(NavView::Recent));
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
                        action = Some(SidebarAction::Navigate(NavView::Recent));
                    }
                }
            });
        });

    ui.add_space(16.0);
    section_label(ui, "LIBRARY");
    for (label, icon, view) in [
        ("Recently Added", "◷", NavView::Recent),
        ("Albums", "⊞", NavView::Albums),
        ("Artists", "♪", NavView::Artists),
        ("Songs", "≡", NavView::Songs),
    ] {
        if nav_item(ui, label, icon, active_view == view) {
            action = Some(SidebarAction::Navigate(view));
        }
    }

    // Bottom-pinned Settings with subtle gear icon and 4px bottom margin
    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.add_space(4.0);
        if settings_nav_item(ui, active_view == NavView::Settings) {
            action = Some(SidebarAction::Navigate(NavView::Settings));
        }
    });

    (action, search_focused)
}

fn section_label(ui: &mut egui::Ui, title: &str) {
    let alpha = ui.opacity().clamp(0.0, 1.0);
    ui.label(
        RichText::new(title)
            .size(theme::TEXT_MICRO)
            .strong()
            .color(theme::INK_FAINT.gamma_multiply(alpha)),
    );
    ui.add_space(4.0);
}

fn nav_item(ui: &mut egui::Ui, label: &str, icon: &str, selected: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
    let alpha = ui.opacity().clamp(0.0, 1.0);
    let c = |color: egui::Color32| color.gamma_multiply(alpha);
    let fill = if selected {
        c(egui::Color32::from_rgba_unmultiplied(250, 45, 72, 41))
    } else if resp.hovered() {
        c(theme::GLASS)
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), fill);
    }
    let icon_col = c(if selected {
        egui::Color32::from_rgb(0xFA, 0x2D, 0x48)
    } else {
        theme::INK_DIM
    });
    ui.painter().text(
        egui::Pos2::new(rect.min.x + 18.0, rect.center().y),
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
    let text_pos = egui::Pos2::new(rect.min.x + 33.0, rect.center().y);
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
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn settings_nav_item(ui: &mut egui::Ui, selected: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
    let alpha = ui.opacity().clamp(0.0, 1.0);
    let c = |color: egui::Color32| color.gamma_multiply(alpha);
    let fill = if selected {
        c(egui::Color32::from_rgba_unmultiplied(250, 45, 72, 41))
    } else if resp.hovered() {
        c(theme::GLASS)
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), fill);
    }
    let icon_col = c(if selected {
        egui::Color32::from_rgb(0xFA, 0x2D, 0x48)
    } else {
        theme::INK_DIM
    });
    let gc = egui::Pos2::new(rect.min.x + 19.0, rect.center().y);
    let gear_stroke = Stroke::new(1.35_f32, icon_col);
    ui.painter().circle_stroke(gc, 2.8, gear_stroke);
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
        let dir = egui::vec2(angle.cos(), angle.sin());
        ui.painter()
            .line_segment([gc + dir * 4.0, gc + dir * 5.8], Stroke::new(1.5_f32, icon_col));
    }
    ui.painter().text(
        egui::Pos2::new(rect.min.x + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "Settings",
        egui::FontId::proportional(theme::TEXT_NAV),
        icon_col,
    );
    resp.clicked()
}
