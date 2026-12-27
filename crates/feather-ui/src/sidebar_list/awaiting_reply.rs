//! "Awaiting your reply" marker for private conversation cards.

use egui::{Color32, Painter, Pos2, Shape, Stroke};

/// Paint a round accent badge with a reply arrow (↩) centered on `center`.
/// `backing` draws a ring in the row fill so the badge stays legible over avatars.
pub fn paint_awaiting_reply_badge(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    fill: Color32,
    backing: Color32,
) {
    // Thick ring in the row color separates the badge from the avatar, plus a soft drop shadow.
    painter.circle_filled(center + egui::vec2(0.0, 1.0), radius + 2.6, shadow_color());
    painter.circle_filled(center, radius + 2.2, backing);
    painter.circle_filled(center, radius, fill);
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.0_f32, Color32::from_white_alpha(70)),
    );
    paint_reply_arrow(painter, center, radius * 1.6, Color32::WHITE);
}

fn shadow_color() -> Color32 {
    Color32::from_black_alpha(70)
}

/// Lucide-style reply arrow inside a `size × size` box: a left-pointing head on a hooked tail.
fn paint_reply_arrow(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let origin = Pos2::new(center.x - size * 0.5, center.y - size * 0.5);
    let pt = |x: f32, y: f32| Pos2::new(origin.x + x * s, origin.y + y * s);
    let stroke = Stroke::new((size / 7.0).clamp(1.6, 2.8), color);

    // Arrowhead pointing left.
    painter.add(Shape::line(
        vec![pt(9.5, 5.5), pt(4.5, 10.5), pt(9.5, 15.5)],
        stroke,
    ));
    // Shaft curving down to the right (quarter arc ending at the bottom right).
    let mut tail = Vec::with_capacity(10);
    tail.push(pt(4.5, 10.5));
    tail.push(pt(13.0, 10.5));
    let c = pt(13.0, 18.5);
    let r = 8.0 * s;
    for step in 1..=8 {
        let deg = -90.0_f32 + step as f32 * (90.0 / 8.0);
        let rad = deg.to_radians();
        tail.push(Pos2::new(c.x + rad.cos() * r, c.y + rad.sin() * r));
    }
    painter.add(Shape::line(tail, stroke));
}
