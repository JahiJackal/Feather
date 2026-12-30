use super::{paint_drop_indicator, RowStyle, SidebarDragKind, SidebarDragTracker};
use crate::icons::{paint_icon, IconKind};
use crate::theme::ThemePalette;
use egui::{Color32, Rect, Sense, Vec2};
use fchat_core::UnreadState;
use fchat_storage::ChannelGroup;

pub enum ChannelRowEvent {
    None,
    Select,
    Close,
    TogglePin,
    MoveToGroup(String),
    RemoveFromGroup,
}

#[allow(clippy::too_many_arguments)]
pub fn render_channel_row(
    ui: &mut egui::Ui,
    conv_key: &str,
    name: &str,
    selected: bool,
    is_pinned: bool,
    unread: UnreadState,
    unread_count: usize,
    ads_active: bool,
    palette: &ThemePalette,
    groups: &[ChannelGroup],
    group_id: Option<String>,
    drag: &mut SidebarDragTracker,
) -> ChannelRowEvent {
    let mut event = ChannelRowEvent::None;
    let compact = crate::theme::is_compact(ui.ctx());
    let font_size = ui.style().text_styles[&egui::TextStyle::Body].size * if compact { 0.90 } else { 0.94 };
    let row_h = if compact {
        (font_size * 1.30 + 4.0).max(21.0).ceil()
    } else {
        (font_size * 1.65 + 10.0).max(30.0).ceil()
    };
    let total_w = ui.available_width();
    let (row_rect, row_resp) =
        ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::click_and_drag());

    // Sub-rects: [Pin] [Flexible Name] [Close]
    let btn_w = if compact { 21.0_f32 } else { 26.0_f32 };
    let pin_rect = Rect::from_min_size(row_rect.min, Vec2::new(btn_w, row_h));
    let close_rect = Rect::from_min_size(
        egui::pos2(row_rect.max.x - btn_w, row_rect.min.y),
        Vec2::new(btn_w, row_h),
    );

    let pin_resp = ui
        .interact(pin_rect, row_resp.id.with("pin"), Sense::click())
        .on_hover_text(if is_pinned {
            "Unpin channel"
        } else {
            "Pin channel (auto-join)"
        });
    let close_resp = ui
        .interact(close_rect, row_resp.id.with("close"), Sense::click())
        .on_hover_text("Leave channel");

    let drag_kind = SidebarDragKind::Channel(group_id.clone());
    let sub_down = pin_resp.is_pointer_button_down_on() || close_resp.is_pointer_button_down_on();
    let drop_hint = drag.track_row(
        drag_kind.clone(),
        conv_key,
        name,
        row_rect,
        &row_resp,
        sub_down,
    );
    let is_being_dragged = drag.is_dragging_source(&drag_kind, conv_key);

    let row_hovered =
        !drag.is_dragging() && (row_resp.hovered() || pin_resp.hovered() || close_resp.hovered());
    let style = RowStyle::conversation(palette, selected, unread, row_hovered);
    let painter = ui.painter();
    style.paint(
        painter,
        row_rect,
        4,
        is_being_dragged.then_some(palette.accent),
    );

    // Left Pin button
    if pin_resp.hovered() && !drag.is_dragging() {
        painter.rect_filled(
            pin_rect.shrink(3.0),
            4.0,
            Color32::from_rgba_unmultiplied(255, 255, 255, 24),
        );
    }
    let pin_col = if is_pinned {
        if selected {
            style.text
        } else if unread != UnreadState::None {
            style.stroke.color
        } else {
            Color32::from_rgb(0xf2, 0xcd, 0x00)
        }
    } else if pin_resp.hovered() && !drag.is_dragging() {
        style.text
    } else if selected || unread != UnreadState::None {
        style.text.gamma_multiply(0.65)
    } else {
        palette.text_muted
    };
    paint_icon(
        painter,
        pin_rect.center(),
        if compact { 11.0 } else { 13.0 },
        IconKind::Pin,
        pin_col,
    );

    // Right Close button
    if close_resp.hovered() && !drag.is_dragging() {
        painter.rect_filled(
            close_rect.shrink(3.0),
            4.0,
            Color32::from_rgba_unmultiplied(220, 50, 50, 55),
        );
    }
    let close_col = if close_resp.hovered() && !drag.is_dragging() {
        palette.danger
    } else if selected {
        Color32::from_rgba_unmultiplied(255, 255, 255, 180)
    } else if unread != UnreadState::None {
        style.text
    } else {
        palette.text_muted
    };
    paint_icon(
        painter,
        close_rect.center(),
        if compact { 10.5 } else { 12.0 },
        IconKind::Close,
        close_col,
    );

    // Middle Channel Name + Unread Badge + Active Ad Indicator (clipped cleanly between Pin and Close)
    let text_col = style.text;
    let mut label = name.to_string();
    if unread_count > 0 {
        label.push_str(&format!(" ({unread_count})"));
    }
    let text_left = pin_rect.max.x + 2.0;
    let text_right = close_rect.min.x - if ads_active { 12.0 } else { 4.0 };
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, row_rect.min.y),
        egui::pos2(text_right.max(text_left + 8.0), row_rect.max.y),
    );
    let galley = painter.layout_no_wrap(label, egui::FontId::proportional(font_size), text_col);
    let text_pos = egui::pos2(
        text_rect.min.x,
        text_rect.center().y - galley.size().y * 0.5,
    );
    painter
        .with_clip_rect(text_rect)
        .galley(text_pos, galley, text_col);

    if ads_active {
        painter.circle_filled(
            egui::pos2(close_rect.min.x - 6.0, row_rect.center().y),
            3.5,
            palette.success,
        );
    }

    if is_being_dragged {
        painter.rect_filled(
            row_rect,
            4.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, if palette.dark { 105 } else { 45 }),
        );
    }
    if let Some(insert_after) = drop_hint {
        paint_drop_indicator(painter, row_rect, insert_after, palette.accent_hover);
    }

    // Event dispatch (specific sub-buttons take priority over row click; suppress click during drag)
    if !drag.is_dragging() {
        if pin_resp.clicked() {
            event = ChannelRowEvent::TogglePin;
        } else if close_resp.clicked() || row_resp.middle_clicked() {
            event = ChannelRowEvent::Close;
        } else if row_resp.clicked() {
            event = ChannelRowEvent::Select;
        }
    }

    row_resp.context_menu(|ui| {
        if ui
            .button(if is_pinned {
                "Unpin Channel"
            } else {
                "Pin Channel (Auto-Join)"
            })
            .clicked()
        {
            event = ChannelRowEvent::TogglePin;
            ui.close_menu();
        }
        for g in groups {
            if group_id.as_deref() == Some(g.id.as_str()) {
                continue;
            }
            if ui.button(format!("Move to folder '{}'", g.name)).clicked() {
                event = ChannelRowEvent::MoveToGroup(g.id.clone());
                ui.close_menu();
            }
        }
        if group_id.is_some() && ui.button("Remove from folder").clicked() {
            event = ChannelRowEvent::RemoveFromGroup;
            ui.close_menu();
        }
        if ui.button("Leave Channel").clicked() {
            event = ChannelRowEvent::Close;
            ui.close_menu();
        }
    });

    ui.add_space(if compact { 1.0 } else { 3.0 });
    event
}
