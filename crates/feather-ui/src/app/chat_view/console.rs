use crate::icons::{paint_icon, IconKind};
use crate::theme::ThemePalette;
use egui::{Color32, Sense, Stroke, Vec2};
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
    let font_sz = (general.font_size * 0.96).max(12.0);
    let row_h = (font_sz * 1.65 + 12.0).max(34.0).ceil();
    let total_w = ui.available_width();
    let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::click());
    let hovered = resp.hovered();

    let unread_fill = if palette.dark {
        if hovered {
            Color32::from_rgb(0x6e, 0x1b, 0x22)
        } else {
            Color32::from_rgb(0x54, 0x14, 0x1a)
        }
    } else if hovered {
        Color32::from_rgb(0xf4, 0xc2, 0xc7)
    } else {
        Color32::from_rgb(0xf8, 0xd4, 0xd8)
    };

    let fill = if selected {
        palette.accent
    } else {
        match unread {
            UnreadState::Mention => palette.warning,
            UnreadState::Unread => unread_fill,
            UnreadState::None => {
                if hovered {
                    Color32::from_rgba_unmultiplied(
                        palette.panel_bg.r().saturating_add(14),
                        palette.panel_bg.g().saturating_add(14),
                        palette.panel_bg.b().saturating_add(18),
                        255,
                    )
                } else {
                    palette.panel_bg
                }
            }
        }
    };
    let border_col = if selected || hovered {
        palette.accent_hover
    } else if unread == UnreadState::Unread {
        palette.danger
    } else {
        palette.border
    };

    let painter = ui.painter();
    painter.rect(
        row_rect,
        6.0,
        fill,
        Stroke::new(1.0_f32, border_col),
        egui::StrokeKind::Inside,
    );

    let fg = if selected {
        Color32::WHITE
    } else if unread == UnreadState::Mention {
        Color32::BLACK
    } else {
        palette.text_primary
    };

    let icon_center = egui::pos2(row_rect.min.x + 17.0, row_rect.center().y);
    paint_icon(painter, icon_center, 15.5, IconKind::Home, fg);

    let galley = painter.layout_no_wrap(
        "Console".to_string(),
        egui::FontId::proportional(font_sz),
        fg,
    );
    let text_pos = egui::pos2(
        row_rect.min.x + 31.0,
        row_rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, fg);

    if unread_count > 0 {
        let badge_g = painter.layout_no_wrap(
            unread_count.to_string(),
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );
        let pill_w = (badge_g.size().x + 10.0).max(18.0);
        let pill_h = (badge_g.size().y + 4.0).max(16.0);
        let pill_rect = egui::Rect::from_center_size(
            egui::pos2(row_rect.max.x - 10.0 - pill_w * 0.5, row_rect.center().y),
            Vec2::new(pill_w, pill_h),
        );
        let pill_fill = if selected {
            Color32::from_rgba_unmultiplied(255, 255, 255, 50)
        } else {
            palette.danger
        };
        painter.rect_filled(pill_rect, pill_h * 0.5, pill_fill);
        painter.galley(
            egui::pos2(
                pill_rect.center().x - badge_g.size().x * 0.5,
                pill_rect.center().y - badge_g.size().y * 0.5,
            ),
            badge_g,
            Color32::WHITE,
        );
    }

    resp
}
