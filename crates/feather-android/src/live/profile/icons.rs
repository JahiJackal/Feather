use crate::{
    chat::{MUTED, PANEL},
    live::widgets::MINT,
    rich::{AMBER, SKY},
};
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui};

pub(super) fn back_arrow(ui: &mut Ui, rect: Rect, salt: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(salt), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let c = rect.center();
    let s = Stroke::new(2.2_f32, SKY);
    p.line_segment([c + vec2(7.0, 0.0), c + vec2(-6.0, 0.0)], s);
    p.line_segment([c + vec2(-6.0, 0.0), c + vec2(0.5, -6.5)], s);
    p.line_segment([c + vec2(-6.0, 0.0), c + vec2(0.5, 6.5)], s);
    resp.clicked()
}

pub(super) fn close_x(ui: &mut Ui, rect: Rect, salt: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(salt), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let c = rect.center();
    let s = Stroke::new(2.2_f32, SKY);
    p.line_segment([c + vec2(-6.0, -6.0), c + vec2(6.0, 6.0)], s);
    p.line_segment([c + vec2(6.0, -6.0), c + vec2(-6.0, 6.0)], s);
    resp.clicked()
}

pub(super) fn chevron(ui: &mut Ui, rect: Rect, salt: &str, right: bool, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, ui.id().with(salt), sense);
    let p = ui.painter();
    let color = if enabled {
        SKY
    } else {
        MUTED.gamma_multiply(0.35)
    };
    let c = rect.center();
    let dx = if right { 4.5 } else { -4.5 };
    let s = Stroke::new(2.4_f32, color);
    p.line_segment([c + vec2(-dx, -7.0), c + vec2(dx, 0.0)], s);
    p.line_segment([c + vec2(dx, 0.0), c + vec2(-dx, 7.0)], s);
    enabled && resp.clicked()
}

pub(super) fn icon_tile(ui: &mut Ui, salt: &str, active: bool, enabled: bool) -> (Rect, bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, ui.id().with(salt), sense);
    let fill = if active {
        Color32::from_rgb(30, 67, 99)
    } else {
        PANEL
    };
    ui.painter().rect_filled(rect, 12, fill);
    (rect, enabled && resp.clicked())
}

pub(super) fn draw_message_icon(ui: &Ui, center: Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(2.0_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center - vec2(0.0, 1.0), vec2(20.0, 14.0)),
        4,
        s,
        egui::StrokeKind::Inside,
    );
    p.line_segment([center + vec2(-4.0, 5.5), center + vec2(-7.0, 9.5)], s);
    p.line_segment([center + vec2(-4.5, -1.0), center + vec2(4.5, -1.0)], s);
}

pub(super) fn draw_star_icon(ui: &Ui, center: Pos2, filled: bool, enabled: bool) {
    let color = if !enabled {
        MUTED.gamma_multiply(0.4)
    } else if filled {
        AMBER
    } else {
        SKY
    };
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let r = if i % 2 == 0 { 9.5 } else { 4.2 };
        pts.push(pos2(center.x + angle.cos() * r, center.y + angle.sin() * r));
    }
    let p = ui.painter();
    if filled {
        p.add(Shape::convex_polygon(pts.clone(), color, Stroke::NONE));
    }
    p.add(Shape::closed_line(pts, Stroke::new(1.8_f32, color)));
}

pub(super) fn draw_friend_icon(ui: &Ui, center: Pos2, is_friend: bool, enabled: bool) {
    let color = if !enabled {
        MUTED.gamma_multiply(0.4)
    } else if is_friend {
        MINT
    } else {
        SKY
    };
    let p = ui.painter();
    let s = Stroke::new(1.9_f32, color);
    let head = center + vec2(-3.0, -4.5);
    p.circle_stroke(head, 4.0, s);
    p.add(Shape::line(
        vec![
            center + vec2(-10.0, 8.0),
            center + vec2(-8.0, 3.0),
            center + vec2(-3.0, 1.5),
            center + vec2(2.0, 3.0),
            center + vec2(4.0, 8.0),
        ],
        s,
    ));
    if is_friend {
        p.line_segment([center + vec2(4.5, 0.5), center + vec2(7.0, 3.5)], s);
        p.line_segment([center + vec2(7.0, 3.5), center + vec2(11.0, -2.5)], s);
    } else {
        p.line_segment([center + vec2(7.5, -3.5), center + vec2(7.5, 3.5)], s);
        p.line_segment([center + vec2(4.0, 0.0), center + vec2(11.0, 0.0)], s);
    }
}

pub(super) fn draw_memo_icon(ui: &Ui, center: Pos2, has_memo: bool, enabled: bool) {
    let color = if !enabled {
        MUTED.gamma_multiply(0.4)
    } else if has_memo {
        AMBER
    } else {
        SKY
    };
    let p = ui.painter();
    let s = Stroke::new(1.9_f32, color);
    p.rect_stroke(
        Rect::from_center_size(center, vec2(16.0, 19.0)),
        3,
        s,
        egui::StrokeKind::Inside,
    );
    for dy in [-4.0, 0.0, 4.0] {
        let right = if dy > 2.0 { 2.0 } else { 4.5 };
        p.line_segment([center + vec2(-4.5, dy), center + vec2(right, dy)], s);
    }
}

pub(super) fn draw_browser_icon(ui: &Ui, center: Pos2) {
    let p = ui.painter();
    let s = Stroke::new(1.9_f32, SKY);
    // Open box on bottom-left
    p.add(Shape::line(
        vec![
            center + vec2(0.0, -7.5),
            center + vec2(-7.5, -7.5),
            center + vec2(-7.5, 7.5),
            center + vec2(7.5, 7.5),
            center + vec2(7.5, 0.0),
        ],
        s,
    ));
    // Diagonal arrow top-right
    p.line_segment([center + vec2(-1.0, 1.0), center + vec2(8.0, -8.0)], s);
    p.line_segment([center + vec2(2.5, -8.0), center + vec2(8.0, -8.0)], s);
    p.line_segment([center + vec2(8.0, -8.0), center + vec2(8.0, -2.5)], s);
}
