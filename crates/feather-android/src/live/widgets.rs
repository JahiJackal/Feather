//! Shared touch targets for the chat list and both directories.
use crate::{
    chat::{MUTED, NAVY, PANEL},
    rich::{bold, SKY, TEXT},
};
use egui::{vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, Ui};

pub(crate) const MINT: Color32 = Color32::from_rgb(115, 224, 192);
pub(super) const ROW: f32 = 60.0;

pub(crate) fn line(ui: &Ui, rect: Rect, text: &str, font: FontId, color: Color32) {
    let mut job =
        egui::text::LayoutJob::simple_singleline(text.replace(['\n', '\r'], " "), font, color);
    job.wrap.max_width = rect.width().max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(
        rect.left_center() - vec2(0.0, galley.size().y / 2.0),
        galley,
        color,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn row(
    ui: &mut Ui,
    portrait: Option<(&mut crate::media::Media, fchat_protocol::Status)>,
    symbol: &str,
    name: &str,
    detail: &str,
    action: &str,
    color: Color32,
) -> bool {
    row_response(ui, portrait, symbol, name, detail, action, false, color).clicked()
}

fn draw_pin_icon(ui: &Ui, center: egui::Pos2, color: Color32) {
    let p = ui.painter();
    let s = Stroke::new(1.7_f32, color);
    // Angled pushpin (top-right head -> bottom-left needle)
    p.line_segment([center + vec2(1.0, -6.5), center + vec2(6.5, -1.0)], s);
    p.line_segment([center + vec2(2.5, -5.0), center + vec2(-2.0, -0.5)], s);
    p.line_segment([center + vec2(5.0, -2.5), center + vec2(0.5, 2.0)], s);
    p.line_segment([center + vec2(-4.0, -2.0), center + vec2(2.0, 4.0)], s);
    p.line_segment([center + vec2(-1.0, 1.0), center + vec2(-6.0, 6.0)], s);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn row_response(
    ui: &mut Ui,
    mut portrait: Option<(&mut crate::media::Media, fchat_protocol::Status)>,
    symbol: &str,
    name: &str,
    detail: &str,
    action: &str,
    pinned: bool,
    color: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let p = ui.painter();
    if response.is_pointer_button_down_on() {
        p.rect_filled(rect, 12, PANEL);
    }
    let center = rect.left_center() + vec2(22.0, 0.0);
    let avatar = Rect::from_center_size(center, vec2(40.0, 40.0));
    if !portrait
        .as_mut()
        .is_some_and(|(cache, _)| cache.paint(ui, name, avatar, 20))
    {
        p.circle_filled(center, 20.0, color.gamma_multiply(0.17));
        p.text(center, Align2::CENTER_CENTER, symbol, bold(18.0), color);
    }
    if let Some((_, status)) = portrait {
        super::avatar::dot(ui, avatar, status);
    }
    let mut right_limit = if action.is_empty() {
        rect.right() - 8.0
    } else {
        let end = rect.right_center() - vec2(6.0, 0.0);
        let badge = p.text(end, Align2::RIGHT_CENTER, action, bold(14.0), color);
        badge.left() - 10.0
    };
    if pinned {
        let pin_center = egui::pos2(right_limit - 8.0, rect.center().y);
        draw_pin_icon(ui, pin_center, SKY);
        right_limit = pin_center.x - 14.0;
    }
    let width = (right_limit - rect.left() - 54.0).max(1.0);
    let start = rect.left_top() + vec2(54.0, 7.0);
    line(
        ui,
        Rect::from_min_size(start, vec2(width, 23.0)),
        name,
        bold(16.0),
        TEXT,
    );
    line(
        ui,
        Rect::from_min_size(start + vec2(0.0, 24.0), vec2(width, 19.0)),
        detail,
        FontId::proportional(14.0),
        MUTED,
    );
    p.line_segment(
        [rect.left_bottom() + vec2(54.0, 0.0), rect.right_bottom()],
        Stroke::new(1.0_f32, PANEL),
    );
    response
}

pub(super) fn tab(ui: &mut Ui, label: &str, active: bool) -> bool {
    let fill = if active { SKY } else { PANEL };
    let text = RichText::new(label)
        .font(bold(14.0))
        .color(if active { NAVY } else { TEXT });
    ui.add_sized(
        [ui.available_width(), 44.0],
        egui::Button::new(text)
            .fill(fill)
            .corner_radius(12)
            .truncate(),
    )
    .clicked()
}

/// Compact pill button sized to its label (safe inside horizontal / wrapped rows).
pub(super) fn pill(ui: &mut Ui, label: &str, active: bool) -> bool {
    let fill = if active { SKY } else { PANEL };
    let text = RichText::new(label)
        .font(bold(13.5))
        .color(if active { NAVY } else { TEXT });
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .corner_radius(10)
            .min_size(vec2(0.0, 34.0)),
    )
    .clicked()
}

pub(crate) fn title(ui: &mut Ui, name: &str, sub: &str, action: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
    let mut left = rect;
    left.max.x -= 100.0;
    left.max.y -= 23.0;
    line(ui, left, name, bold(23.0), TEXT);
    line(
        ui,
        left.translate(vec2(0.0, 25.0)),
        sub,
        FontId::proportional(14.0),
        MUTED,
    );
    let button = egui::Button::new(RichText::new(action).font(bold(15.0)).color(SKY))
        .corner_radius(12)
        .fill(PANEL);
    let area = Align2::RIGHT_CENTER.anchor_size(rect.right_center(), vec2(94.0, 46.0));
    ui.put(area, button).clicked()
}

pub(super) fn nav(ui: &mut Ui, index: usize, label: &str, selected: bool, unread: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(rect, 16, PANEL);
    }
    let color = if selected { SKY } else { MUTED };
    let center = rect.center() - vec2(0.0, 9.0);
    let stroke = Stroke::new(1.8_f32, color);
    let segment = |a, b| {
        p.line_segment([center + a, center + b], stroke);
    };
    match index {
        0 => {
            p.rect_stroke(
                Rect::from_center_size(center, vec2(21.0, 15.0)),
                5,
                stroke,
                egui::StrokeKind::Inside,
            );
            segment(vec2(-5.0, 6.0), vec2(-7.0, 10.0));
            segment(vec2(-5.0, 0.0), vec2(5.0, 0.0));
        }
        1 => {
            p.circle_stroke(center - vec2(0.0, 5.0), 4.5, stroke);
            p.add(egui::Shape::line(
                vec![
                    center + vec2(-9.0, 9.0),
                    center + vec2(-7.0, 4.0),
                    center + vec2(0.0, 2.0),
                    center + vec2(7.0, 4.0),
                    center + vec2(9.0, 9.0),
                ],
                stroke,
            ));
        }
        _ => {
            // Sliders icon for Settings
            for (y, knob_x) in [(-5.5, -3.0), (0.0, 4.0), (5.5, -1.5)] {
                segment(vec2(-9.5, y), vec2(9.5, y));
                p.circle_filled(center + vec2(knob_x, y), 2.5, color);
            }
        }
    }
    if unread {
        p.circle_filled(center + vec2(16.0, -7.0), 4.0, MINT);
    }
    p.text(
        rect.center() + vec2(0.0, 13.0),
        Align2::CENTER_CENTER,
        label,
        bold(13.0),
        color,
    );
    resp.clicked()
}
