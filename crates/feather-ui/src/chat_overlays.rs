//! Floating chat feed overlays (scroll-to-bottom button) and date/timestamp formatting helpers.

use crate::theme::ThemePalette;
use chrono::{DateTime, Datelike, Local, NaiveDate};
use egui::{Color32, Rect, Sense, Stroke, Vec2};

/// Render a floating "Scroll to bottom" button in the bottom-right corner of the chat viewport
/// whenever the user is scrolled up away from the newest message.
/// Returns `true` if the user clicked the button.
pub fn render_scroll_to_bottom_button(
    ctx: &egui::Context,
    own_character: &str,
    conv_key: &str,
    chat_rect: Rect,
    dist_from_bottom: f32,
    modal_open: bool,
    palette: &ThemePalette,
) -> bool {
    let show = !modal_open && dist_from_bottom > 40.0;
    let fade_id = egui::Id::new(("scroll_bottom_btn_fade", own_character, conv_key));
    let fade = ctx.animate_bool_with_time(fade_id, show, 0.16);
    if fade <= 0.01 {
        return false;
    }

    let mut clicked = false;
    let btn_w = 36.0_f32;
    let btn_h = 36.0_f32;
    let slide_y = (1.0 - fade) * 8.0;
    // Inset 20px from the right edge so it never collides with the vertical scrollbar
    let anchor = egui::pos2(
        chat_rect.max.x - btn_w - 20.0,
        chat_rect.max.y - btn_h - 10.0 + slide_y,
    );

    egui::Area::new(egui::Id::new((
        "scroll_bottom_btn_area",
        own_character,
        conv_key,
    )))
    .order(egui::Order::Foreground)
    .fixed_pos(anchor)
    .show(ctx, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click());
        let hov = resp.hovered();
        let down = resp.is_pointer_button_down_on();

        let base_col = if down {
            palette.accent
        } else if hov {
            palette.accent_hover
        } else {
            palette.panel_bg
        };
        let fill = Color32::from_rgba_unmultiplied(
            base_col.r(),
            base_col.g(),
            base_col.b(),
            (238.0 * fade) as u8,
        );
        let border_col = Color32::from_rgba_unmultiplied(
            palette.accent.r(),
            palette.accent.g(),
            palette.accent.b(),
            (if hov { 240.0 } else { 170.0 } * fade) as u8,
        );
        let icon_col = if hov || down {
            Color32::from_rgba_unmultiplied(255, 255, 255, (250.0 * fade) as u8)
        } else {
            Color32::from_rgba_unmultiplied(
                palette.text_primary.r(),
                palette.text_primary.g(),
                palette.text_primary.b(),
                (245.0 * fade) as u8,
            )
        };

        let painter = ui.painter();
        let shadow_rect = rect.translate(Vec2::new(0.0, 2.0));
        painter.circle_filled(
            shadow_rect.center(),
            btn_w * 0.5,
            Color32::from_black_alpha((90.0 * fade) as u8),
        );
        painter.circle(
            rect.center(),
            btn_w * 0.5,
            fill,
            Stroke::new(1.2_f32, border_col),
        );

        // Crisp downward arrow chevron + stem
        let c = rect.center();
        let stroke = Stroke::new(2.0_f32, icon_col);
        painter.line_segment(
            [egui::pos2(c.x, c.y - 6.0), egui::pos2(c.x, c.y + 5.0)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(c.x - 5.0, c.y + 0.5), egui::pos2(c.x, c.y + 5.5)],
            stroke,
        );
        painter.line_segment(
            [egui::pos2(c.x + 5.0, c.y + 0.5), egui::pos2(c.x, c.y + 5.5)],
            stroke,
        );

        let resp = resp.on_hover_text("Scroll to bottom");
        if resp.clicked() {
            clicked = true;
        }
    });

    clicked
}

/// Format a chat message timestamp in local time, automatically prepending the date whenever
/// the message is not from `today`.
pub fn format_message_timestamp(
    local_dt: DateTime<Local>,
    today: NaiveDate,
    use_12_hour_time: bool,
    show_seconds: bool,
) -> String {
    let time_fmt = match (use_12_hour_time, show_seconds) {
        (true, true) => "%I:%M:%S %p",
        (true, false) => "%I:%M %p",
        (false, true) => "%H:%M:%S",
        (false, false) => "%H:%M",
    };
    let msg_date = local_dt.date_naive();
    if msg_date == today {
        local_dt.format(time_fmt).to_string()
    } else if msg_date.year() == today.year() {
        format!("{} {}", local_dt.format("%b %-d,"), local_dt.format(time_fmt))
    } else {
        format!(
            "{} {}",
            local_dt.format("%b %-d, %Y"),
            local_dt.format(time_fmt)
        )
    }
}

/// Format a human-friendly label for a chat date divider line.
pub fn format_date_divider_label(date: NaiveDate, today: NaiveDate) -> String {
    if date == today {
        format!("Today — {}", date.format("%b %-d, %Y"))
    } else if today.pred_opt() == Some(date) {
        format!("Yesterday — {}", date.format("%b %-d, %Y"))
    } else {
        date.format("%B %-d, %Y").to_string()
    }
}

/// Render a full-width horizontal date divider line with a centered date pill in a chat feed.
pub fn render_date_divider(
    ui: &mut egui::Ui,
    date: NaiveDate,
    today: NaiveDate,
    palette: &ThemePalette,
) {
    let compact = crate::theme::is_compact(ui.ctx());
    let label = format_date_divider_label(date, today);
    let avail_w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(avail_w, if compact { 18.0 } else { 26.0 }),
        Sense::empty(),
    );
    let painter = ui.painter();

    let font = egui::FontId::proportional(if compact { 10.5 } else { 11.5 });
    let galley = painter.layout_no_wrap(label, font, palette.text_muted);
    let pill_w = galley.size().x + if compact { 12.0 } else { 20.0 };
    let pill_h = (galley.size().y + if compact { 3.0 } else { 6.0 })
        .max(if compact { 15.0 } else { 20.0 });
    let pill_rect = Rect::from_center_size(rect.center(), Vec2::new(pill_w, pill_h));

    let line_y = rect.center().y;
    let line_stroke = Stroke::new(1.0_f32, palette.border);
    if pill_rect.min.x > rect.min.x + 8.0 {
        painter.line_segment(
            [
                egui::pos2(rect.min.x + 4.0, line_y),
                egui::pos2(pill_rect.min.x - 8.0, line_y),
            ],
            line_stroke,
        );
    }
    if rect.max.x > pill_rect.max.x + 8.0 {
        painter.line_segment(
            [
                egui::pos2(pill_rect.max.x + 8.0, line_y),
                egui::pos2(rect.max.x - 4.0, line_y),
            ],
            line_stroke,
        );
    }

    painter.rect(
        pill_rect,
        pill_h * 0.5,
        palette.panel_bg,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        egui::pos2(
            pill_rect.center().x - galley.size().x * 0.5,
            pill_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        palette.text_muted,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn test_date_divider_and_timestamp_formatting() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 19).unwrap();
        let yesterday = NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
        let older = NaiveDate::from_ymd_opt(2025, 11, 5).unwrap();

        assert_eq!(
            format_date_divider_label(today, today),
            "Today — Dec 19, 2026"
        );
        assert_eq!(
            format_date_divider_label(yesterday, today),
            "Yesterday — Dec 18, 2026"
        );
        assert_eq!(
            format_date_divider_label(older, today),
            "November 5, 2025"
        );

        let dt_today = Local
            .with_ymd_and_hms(2026, 12, 19, 14, 30, 0)
            .single()
            .unwrap();
        let dt_yest = Local
            .with_ymd_and_hms(2026, 12, 18, 9, 5, 0)
            .single()
            .unwrap();
        let dt_old = Local
            .with_ymd_and_hms(2025, 11, 5, 21, 15, 0)
            .single()
            .unwrap();

        assert_eq!(
            format_message_timestamp(dt_today, today, false, false),
            "14:30"
        );
        assert_eq!(
            format_message_timestamp(dt_yest, today, false, false),
            "Dec 18, 09:05"
        );
        assert_eq!(
            format_message_timestamp(dt_old, today, false, false),
            "Nov 5, 2025 21:15"
        );
    }
}
