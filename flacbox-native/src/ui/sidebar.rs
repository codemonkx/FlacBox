use egui::{CornerRadius, Margin, RichText, Sense, Stroke};

use super::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NavView {
    Recent,
    Albums,
    Artists,
    Songs,
    NowPlaying,
    Settings,
    SearchResults,
}

pub enum SidebarAction {
    Navigate(NavView),
    ImportFiles,
    ImportFolder,
}

pub fn render_sidebar(
    ui: &mut egui::Ui,
    active_view: NavView,
    search: &mut String,
    importing: bool,
) -> Option<SidebarAction> {
    let mut action = None;

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let (badge_rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::hover());
        ui.painter()
            .rect_filled(badge_rect, 6.0, theme::ACCENT_BRIGHT);
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "♫",
            egui::FontId::proportional(13.0),
            theme::INK,
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new("FlacBox")
                .size(theme::TEXT_APP)
                .strong()
                .color(theme::INK),
        );
    });

    ui.add_space(12.0);
    let search_resp = ui.add(
        egui::TextEdit::singleline(search)
            .hint_text("Search local library")
            .desired_width(f32::INFINITY)
            .margin(Margin::symmetric(10, 7)),
    );
    if search_resp.changed() && !search.trim().is_empty() {
        action = Some(SidebarAction::Navigate(NavView::SearchResults));
    }

    ui.add_space(16.0);
    section_label(ui, "LIBRARY");
    for (label, view) in [
        ("Recently Added", NavView::Recent),
        ("Albums", NavView::Albums),
        ("Artists", NavView::Artists),
        ("Songs", NavView::Songs),
    ] {
        if nav_item(ui, label, active_view == view) {
            action = Some(SidebarAction::Navigate(view));
        }
    }

    ui.add_space(14.0);
    section_label(ui, "PLAYER");
    for (label, view) in [
        ("Now Playing", NavView::NowPlaying),
        ("Settings", NavView::Settings),
    ] {
        if nav_item(ui, label, active_view == view) {
            action = Some(SidebarAction::Navigate(view));
        }
    }

    // Bottom-pinned Import Files & Import Folder
    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        if import_button(ui, "Import Folder", !importing) {
            action = Some(SidebarAction::ImportFolder);
        }
        if import_button(
            ui,
            if importing { "Scanning…" } else { "Import Files" },
            !importing,
        ) {
            action = Some(SidebarAction::ImportFiles);
        }
    });

    action
}

fn section_label(ui: &mut egui::Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(theme::TEXT_MICRO)
            .strong()
            .color(theme::INK_FAINT),
    );
    ui.add_space(4.0);
}

fn nav_item(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 32.0), Sense::click());
    let fill = if selected {
        theme::ACCENT_BRIGHT.gamma_multiply(0.18)
    } else if resp.hovered() {
        theme::GLASS
    } else {
        egui::Color32::TRANSPARENT
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), fill);
    }
    if selected {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.0_f32, theme::ACCENT_BRIGHT.gamma_multiply(0.35)),
            egui::StrokeKind::Middle,
        );
    }
    ui.painter().text(
        egui::Pos2::new(rect.min.x + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(theme::TEXT_NAV),
        if selected { theme::INK } else { theme::INK_DIM },
    );
    resp.clicked()
}

fn import_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> bool {
    let w = ui.available_width();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 34.0), sense);
    let fill = if resp.hovered() && enabled {
        theme::GLASS_STRONG
    } else {
        theme::GLASS_SOFT
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, theme::LINE),
        egui::StrokeKind::Middle,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(theme::TEXT_BODY),
        if enabled { theme::INK_SOFT } else { theme::INK_FAINT },
    );
    enabled && resp.clicked()
}
