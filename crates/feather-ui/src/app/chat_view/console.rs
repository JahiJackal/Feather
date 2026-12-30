use crate::icons::{paint_icon, IconKind};
use crate::sidebar_list::{notification_badge, RowStyle};
use crate::theme::ThemePalette;
use egui::{Color32, Sense, Vec2};
use fchat_core::UnreadState;
use fchat_storage::GeneralSettings;

/// Sleek modern Console card matching the left sidebar's PM & Channel cards.
pub(super) fn render_console_card(
    ui: &mut egui::Ui,
    selected: bool,
    unread: UnreadState,
    unread_count: usize,
    general: &GeneralSettings,
    palette: &ThemePalette,
) -> egui::Response {
    let compact = general.is_compact_ui();
    let font_sz = (general.font_size * if compact { 0.92 } else { 0.96 }).max(11.5);
    let row_h = if compact {
        (font_sz * 1.35 + 6.0).max(23.0).ceil()
    } else {
        (font_sz * 1.65 + 12.0).max(34.0).ceil()
    };
    let total_w = ui.available_width();
    let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::click());
    let style = RowStyle::conversation(palette, selected, unread, resp.hovered());
    let painter = ui.painter();
    style.paint(painter, row_rect, if compact { 4 } else { 6 }, None);
    let fg = style.text;

    let icon_center = egui::pos2(
        row_rect.min.x + if compact { 13.0 } else { 17.0 },
        row_rect.center().y,
    );
    paint_icon(
        painter,
        icon_center,
        if compact { 13.5 } else { 15.5 },
        IconKind::Home,
        fg,
    );

    let galley = painter.layout_no_wrap(
        "Console".to_string(),
        egui::FontId::proportional(font_sz),
        fg,
    );
    let text_pos = egui::pos2(
        row_rect.min.x + if compact { 24.0 } else { 31.0 },
        row_rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, fg);

    if unread_count > 0 {
        let (pill_fill, badge_fg) = if selected {
            (Color32::from_rgba_unmultiplied(255, 255, 255, 50), fg)
        } else {
            notification_badge(palette, unread == UnreadState::Mention)
        };
        let badge_g = painter.layout_no_wrap(
            unread_count.to_string(),
            egui::FontId::proportional(11.0),
            badge_fg,
        );
        let pill_w = (badge_g.size().x + 10.0).max(18.0);
        let pill_h = (badge_g.size().y + 4.0).max(16.0);
        let pill_rect = egui::Rect::from_center_size(
            egui::pos2(row_rect.max.x - 10.0 - pill_w * 0.5, row_rect.center().y),
            Vec2::new(pill_w, pill_h),
        );
        painter.rect_filled(pill_rect, pill_h * 0.5, pill_fill);
        painter.galley(
            egui::pos2(
                pill_rect.center().x - badge_g.size().x * 0.5,
                pill_rect.center().y - badge_g.size().y * 0.5,
            ),
            badge_g,
            badge_fg,
        );
    }

    resp
}
