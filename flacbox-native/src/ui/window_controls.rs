use egui::{Color32, Pos2, Sense, Stroke, ViewportCommand};

use super::theme;

pub fn render_window_controls(ui: &mut egui::Ui, ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // Minimize
        if traffic_button(ui, theme::WIN_MIN, "Minimize", |painter, center, hovered| {
            if hovered {
                painter.line_segment(
                    [
                        Pos2::new(center.x - 3.0, center.y),
                        Pos2::new(center.x + 3.0, center.y),
                    ],
                    Stroke::new(1.2_f32, Color32::from_black_alpha(180)),
                );
            }
        }) {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }

        // Maximize / Restore
        if traffic_button(
            ui,
            theme::WIN_MAX,
            if is_maximized { "Restore" } else { "Maximize" },
            |painter, center, hovered| {
                if hovered {
                    let r = egui::Rect::from_center_size(center, egui::vec2(5.5, 5.5));
                    painter.rect_stroke(
                        r,
                        1.0,
                        Stroke::new(1.1_f32, Color32::from_black_alpha(180)),
                        egui::StrokeKind::Middle,
                    );
                }
            },
        ) {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
        }

        // Close
        if traffic_button(ui, theme::WIN_CLOSE, "Close", |painter, center, hovered| {
            if hovered {
                let s = 2.6;
                let stroke = Stroke::new(1.2_f32, Color32::from_black_alpha(180));
                painter.line_segment(
                    [Pos2::new(center.x - s, center.y - s), Pos2::new(center.x + s, center.y + s)],
                    stroke,
                );
                painter.line_segment(
                    [Pos2::new(center.x + s, center.y - s), Pos2::new(center.x - s, center.y + s)],
                    stroke,
                );
            }
        }) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    });
}

fn traffic_button(
    ui: &mut egui::Ui,
    color: Color32,
    tooltip: &str,
    draw_glyph: impl FnOnce(&egui::Painter, Pos2, bool),
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let fill = if hovered {
        color.gamma_multiply(1.1)
    } else {
        color
    };
    painter.circle_filled(rect.center(), 6.0, fill);
    draw_glyph(painter, rect.center(), hovered);
    response.on_hover_text(tooltip).clicked()
}

