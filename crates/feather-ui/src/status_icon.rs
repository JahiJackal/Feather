//! Crisp vector status indicators (colored circle dots or distinct per-status symbols)
//! for member lists, friend cards, avatar badges, headers, and Settings preview.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use fchat_protocol::Status;

/// Ordered list of all 8 F-Chat statuses for the Settings legend/preview.
pub const ALL_STATUSES: [Status; 8] = [
    Status::Online,
    Status::Looking,
    Status::Crown,
    Status::Idle,
    Status::Away,
    Status::Busy,
    Status::Dnd,
    Status::Offline,
];

/// Paint a status indicator centered at `center`.
///
/// - When `use_symbols` is `false`, paints the classic solid colored circle (with an optional
///   contrasting backing disc when `backing_bg` is `Some`, e.g. on avatar corners).
/// - When `use_symbols` is `true`, paints a distinct geometric vector symbol for each of the
///   8 F-Chat statuses (`Online` dot, `Looking` eye, `Crown` crown, `Idle` crescent moon,
///   `Away` clock, `Busy` gear, `Dnd` minus circle, `Offline` cross).
pub fn paint_status_indicator(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    status: Status,
    color: Color32,
    backing_bg: Option<Color32>,
    use_symbols: bool,
) {
    if !use_symbols {
        if let Some(bg) = backing_bg {
            painter.circle_filled(center, radius + 1.4, bg);
        }
        painter.circle_filled(center, radius, color);
        return;
    }

    let r = (radius * 1.28).max(4.8);
    if let Some(bg) = backing_bg {
        painter.circle_filled(center, r + 1.7, bg);
    }
    paint_status_symbol(painter, center, r, status, color);
}

/// Allocate a square `size × size` slot in `ui` and paint the status indicator inside it,
/// optically aligned with the vertical center of adjacent proportional text.
pub fn add_status_indicator(
    ui: &mut Ui,
    size: f32,
    status: Status,
    color: Color32,
    use_symbols: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = if use_symbols {
        (size * 0.36).max(3.8)
    } else {
        (size * 0.34).max(3.4)
    };
    // Roboto's ascender headroom places optical cap/x-height center ~1 px below the line box midpoint.
    let center = Pos2::new(rect.center().x, rect.center().y + 1.0);
    paint_status_indicator(ui.painter(), center, radius, status, color, None, use_symbols);
    resp
}

fn paint_status_symbol(
    painter: &Painter,
    c: Pos2,
    r: f32,
    status: Status,
    color: Color32,
) {
    let pt = |dx: f32, dy: f32| Pos2::new(c.x + dx * r, c.y + dy * r);
    match status {
        Status::Online => {
            painter.circle_filled(c, r * 0.82, color);
        }
        Status::Looking => {
            // Almond eye outline + bright center pupil
            let sw = (r * 0.28).clamp(1.25, 2.0);
            let stroke = Stroke::new(sw, color);
            let upper = vec![
                pt(-0.98, 0.0),
                pt(-0.52, -0.52),
                pt(0.0, -0.66),
                pt(0.52, -0.52),
                pt(0.98, 0.0),
            ];
            let lower = vec![
                pt(-0.98, 0.0),
                pt(-0.52, 0.52),
                pt(0.0, 0.66),
                pt(0.52, 0.52),
                pt(0.98, 0.0),
            ];
            painter.add(Shape::line(upper, stroke));
            painter.add(Shape::line(lower, stroke));
            painter.circle_filled(c, (r * 0.34).max(1.4), color);
        }
        Status::Crown => {
            // Three-peak crown built from convex triangles + base band
            let base = Rect::from_min_max(pt(-0.80, 0.28), pt(0.80, 0.72));
            painter.rect_filled(base, (r * 0.12).min(1.5), color);
            let left_peak = vec![pt(-0.80, 0.34), pt(-0.86, -0.46), pt(-0.22, 0.34)];
            let mid_peak = vec![pt(-0.42, 0.34), pt(0.0, -0.78), pt(0.42, 0.34)];
            let right_peak = vec![pt(0.22, 0.34), pt(0.86, -0.46), pt(0.80, 0.34)];
            painter.add(Shape::convex_polygon(left_peak, color, Stroke::NONE));
            painter.add(Shape::convex_polygon(mid_peak, color, Stroke::NONE));
            painter.add(Shape::convex_polygon(right_peak, color, Stroke::NONE));
        }
        Status::Idle => {
            // True transparent-notch crescent moon via triangle strip mesh
            paint_crescent(painter, c, r, color);
        }
        Status::Away => {
            // Clock ring + 12 o'clock and 4 o'clock hands
            let sw = (r * 0.28).clamp(1.25, 1.9);
            let stroke = Stroke::new(sw, color);
            painter.circle_stroke(c, r * 0.84, stroke);
            painter.line_segment([c, pt(0.0, -0.48)], stroke);
            painter.line_segment([c, pt(0.40, 0.22)], stroke);
        }
        Status::Busy => {
            // 6-tooth cog / gear
            let ring_sw = (r * 0.30).clamp(1.25, 1.9);
            let tooth_sw = (r * 0.36).clamp(1.4, 2.2);
            painter.circle_stroke(c, r * 0.52, Stroke::new(ring_sw, color));
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_3;
                let (s, cs) = a.sin_cos();
                let p0 = Pos2::new(c.x + cs * r * 0.54, c.y + s * r * 0.54);
                let p1 = Pos2::new(c.x + cs * r * 0.94, c.y + s * r * 0.94);
                painter.line_segment([p0, p1], Stroke::new(tooth_sw, color));
            }
        }
        Status::Dnd => {
            // Filled DND disc with crisp white horizontal bar
            painter.circle_filled(c, r * 0.88, color);
            let bar_sw = (r * 0.34).clamp(1.5, 2.4);
            painter.line_segment(
                [pt(-0.48, 0.0), pt(0.48, 0.0)],
                Stroke::new(bar_sw, Color32::WHITE),
            );
        }
        Status::Offline => {
            // Crisp diagonal X
            let sw = (r * 0.32).clamp(1.3, 2.0);
            let stroke = Stroke::new(sw, color);
            painter.line_segment([pt(-0.62, -0.62), pt(0.62, 0.62)], stroke);
            painter.line_segment([pt(0.62, -0.62), pt(-0.62, 0.62)], stroke);
        }
    }
}

fn paint_crescent(painter: &Painter, c: Pos2, r: f32, color: Color32) {
    let r_out = r * 0.90;
    let dx = r * 0.40;
    let dy = -r * 0.30;
    let c_in = Pos2::new(c.x + dx, c.y + dy);
    let r_in = r * 0.74;
    let d = (dx * dx + dy * dy).sqrt();
    let phi = dy.atan2(dx);
    let cos_a = ((r_out * r_out + d * d - r_in * r_in) / (2.0 * r_out * d)).clamp(-0.99, 0.99);
    let alpha = cos_a.acos();
    let out_start = phi + alpha;
    let out_end = phi + std::f32::consts::TAU - alpha;

    // Matching angles on the inner circle for the exact two intersection tips
    let tip0 = Pos2::new(c.x + out_start.cos() * r_out, c.y + out_start.sin() * r_out);
    let tip1 = Pos2::new(c.x + out_end.cos() * r_out, c.y + out_end.sin() * r_out);
    let in_start = (tip0.y - c_in.y).atan2(tip0.x - c_in.x);
    let mut in_end = (tip1.y - c_in.y).atan2(tip1.x - c_in.x);
    // Sweep inner arc across the concave side (away from the upper-right cutout center)
    if in_end < in_start {
        in_end += std::f32::consts::TAU;
    }
    if in_end - in_start > std::f32::consts::PI {
        in_end -= std::f32::consts::TAU;
    }

    const STEPS: usize = 12;
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let ao = out_start + (out_end - out_start) * t;
        let ai = in_start + (in_end - in_start) * t;
        let po = Pos2::new(c.x + ao.cos() * r_out, c.y + ao.sin() * r_out);
        let pi = Pos2::new(c_in.x + ai.cos() * r_in, c_in.y + ai.sin() * r_in);
        mesh.colored_vertex(po, color);
        mesh.colored_vertex(pi, color);
    }
    for i in 0..STEPS {
        let base = (i * 2) as u32;
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_statuses_paint_both_dot_and_symbol_modes_cleanly() {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 120.0)));
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for use_symbols in [false, true] {
                    for &st in &ALL_STATUSES {
                        add_status_indicator(ui, 14.0, st, Color32::GREEN, use_symbols);
                    }
                }
            });
        });
    }
}
