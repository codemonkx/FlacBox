use egui::{Color32, Pos2, Rect, Sense};

/// Apple-Music-style pill bar slider with hover height expansion (6px -> 10px) and zero thumb ball.
/// Returns `Some(new_value)` when the user clicks or drags on the bar.
pub fn pill_slider(
    ui: &mut egui::Ui,
    id_salt: &str,
    width: f32,
    value: f32,
    enabled: bool,
) -> Option<f32> {
    let value = value.clamp(0.0, 1.0);
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (hit_rect, resp) = ui.allocate_exact_size(egui::vec2(width.max(24.0), 16.0), sense);

    let hovered = enabled && (resp.hovered() || resp.dragged());
    let anim_t = ui.ctx().animate_bool_with_time(ui.id().with(id_salt), hovered, 0.14);
    let bar_h = 6.0 + 4.0 * anim_t;

    let track_rect = Rect::from_center_size(
        hit_rect.center(),
        egui::vec2(hit_rect.width(), bar_h),
    );
    let rounding = bar_h * 0.5;
    let bg = Color32::from_rgba_unmultiplied(255, 255, 255, if enabled { 38 } else { 20 });
    ui.painter().rect_filled(track_rect, rounding, bg);

    if value > 0.002 {
        let fill_w = (track_rect.width() * value).max(bar_h);
        let fill_rect = Rect::from_min_size(
            track_rect.min,
            egui::vec2(fill_w.min(track_rect.width()), bar_h),
        );
        let fill_color = if enabled {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 110)
        };
        ui.painter().rect_filled(fill_rect, rounding, fill_color);
    }

    if enabled && (resp.clicked() || resp.dragged()) {
        if let Some(Pos2 { x, .. }) = resp.interact_pointer_pos() {
            let next = ((x - track_rect.min.x) / track_rect.width().max(1.0)).clamp(0.0, 1.0);
            return Some(next);
        }
    }
    None
}

