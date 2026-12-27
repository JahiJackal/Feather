use super::{paint_drop_indicator, RowStyle, SidebarDragKind, SidebarDragTracker};
use crate::hover_card::{check_character_hover_rect_with_hint, HoverActionHint};
use crate::icons::{paint_icon, IconKind};
use crate::media::{add_avatar_image, ImageCache};
use crate::theme::ThemePalette;
use egui::{Color32, Rect, RichText, Sense, Vec2};
use fchat_core::UnreadState;
use fchat_protocol::{Gender, Status, TypingStatus};
use fchat_storage::{ChannelGroup, GeneralSettings};

const AWAITING_BADGE_RADIUS: f32 = 8.0;

pub enum PmRowEvent {
    None,
    Select,
    Close,
    TogglePin,
    OpenProfile,
    MoveToGroup(String),
    RemoveFromGroup,
}

#[allow(clippy::too_many_arguments)]
pub fn render_pm_card(
    ui: &mut egui::Ui,
    conv_key: &str,
    partner: &str,
    display_name: &str,
    ch_opt: Option<&fchat_protocol::Character>,
    selected: bool,
    is_pinned: bool,
    unread: UnreadState,
    unread_count: usize,
    typing_status: TypingStatus,
    awaiting_reply: bool,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    groups: &[ChannelGroup],
    group_id: Option<String>,
    drag: &mut SidebarDragTracker,
) -> PmRowEvent {
    let mut event = PmRowEvent::None;
    let st = ch_opt.map(|c| c.status).unwrap_or(Status::Offline);

    // Scale card height dynamically with the user's configured font size so status text never clips
    let name_font_sz = (general.font_size * 0.94).max(11.5);
    let sub_font_sz = (general.font_size * 0.80).max(10.5);
    let text_block_h = ((name_font_sz + sub_font_sz) * 1.35 + 4.0).ceil();
    let row_h = (text_block_h + 12.0).max(46.0).ceil();
    let total_w = ui.available_width();
    let (row_rect, row_resp) =
        ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::click_and_drag());

    // Dedicated Close button rect on the right edge, interacted AFTER row_resp so clicks always register
    let close_sz = 24.0_f32;
    let close_rect = Rect::from_center_size(
        egui::pos2(row_rect.max.x - 16.0, row_rect.center().y),
        Vec2::splat(close_sz),
    );
    let close_resp = ui
        .interact(close_rect, row_resp.id.with("pm_close"), Sense::click())
        .on_hover_text("Close PM");

    let drag_kind = SidebarDragKind::Private(group_id.clone());
    let drop_hint = drag.track_row(
        drag_kind.clone(),
        conv_key,
        display_name,
        row_rect,
        &row_resp,
        close_resp.is_pointer_button_down_on(),
    );
    let is_being_dragged = drag.is_dragging_source(&drag_kind, conv_key);

    let row_hovered = !drag.is_dragging() && (row_resp.hovered() || close_resp.hovered());
    let style = RowStyle::conversation(palette, selected, unread, row_hovered);
    let painter = ui.painter();
    style.paint(
        painter,
        row_rect,
        6,
        is_being_dragged.then_some(palette.accent),
    );

    // Left avatar with corner status dot badge (scales gently with larger card heights)
    let pad_x = 7.0_f32;
    let mut text_left = row_rect.min.x + pad_x;
    if general.show_avatars {
        let av_sz = (row_h - 12.0).clamp(34.0, 44.0);
        let av_rect = Rect::from_center_size(
            egui::pos2(row_rect.min.x + pad_x + av_sz * 0.5, row_rect.center().y),
            Vec2::splat(av_sz),
        );
        if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), partner) {
            let mut av_ui = ui.new_child(egui::UiBuilder::new().max_rect(av_rect));
            add_avatar_image(&mut av_ui, &tex, sz, av_sz, 5.0, Sense::hover());
        } else {
            ui.painter().rect_filled(av_rect, 5.0, palette.body_bg);
        }
        let dot_center = egui::pos2(av_rect.max.x - 2.5, av_rect.max.y - 2.5);
        crate::status_icon::paint_status_indicator(
            ui.painter(),
            dot_center,
            3.4,
            st,
            palette.status_color(st),
            Some(style.fill),
            general.use_status_symbols,
        );
        if awaiting_reply {
            super::awaiting_reply::paint_awaiting_reply_badge(
                ui.painter(),
                egui::pos2(av_rect.min.x + 4.5, av_rect.min.y + 4.5),
                AWAITING_BADGE_RADIUS,
                palette.accent,
                style.fill,
            );
        }
        text_left = av_rect.max.x + 8.0;
    } else if awaiting_reply {
        // Without avatars, the badge takes a slot at the left edge of the card.
        super::awaiting_reply::paint_awaiting_reply_badge(
            ui.painter(),
            egui::pos2(text_left + AWAITING_BADGE_RADIUS, row_rect.center().y),
            AWAITING_BADGE_RADIUS,
            palette.accent,
            style.fill,
        );
        text_left += AWAITING_BADGE_RADIUS * 2.0 + 6.0;
    }

    // Middle text block: bold gender-colored name + unread badge on top, status/typing below
    let name_color = if selected || unread != UnreadState::None {
        style.text
    } else if let Some(cc) = images.effective_name_color_override(partner) {
        palette.character_name_color(
            Gender::None,
            Some(cc),
            general.colorblind_mode,
            general.show_custom_name_colors,
        )
    } else if let Some(ch) = ch_opt {
        palette.gender_color(ch.effective_gender(), general.colorblind_mode)
    } else {
        palette.text_primary
    };
    let meta_color = if selected {
        Color32::from_rgba_unmultiplied(255, 255, 255, 215)
    } else if unread != UnreadState::None {
        style.text
    } else if typing_status != TypingStatus::Clear {
        palette.accent_hover
    } else {
        palette.text_muted
    };

    let text_right = (close_rect.min.x - 4.0).max(text_left + 12.0);
    let text_top = (row_rect.center().y - text_block_h * 0.5).max(row_rect.min.y + 4.0);
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, text_top),
        egui::pos2(
            text_right,
            (text_top + text_block_h).min(row_rect.max.y - 3.0),
        ),
    );
    let pin_mark = if is_pinned { "📌 " } else { "" };
    let unread_suffix = if unread_count > 0 {
        format!(" ({unread_count})")
    } else {
        String::new()
    };
    let partner_vanished = general.is_vanished(partner);
    let effective_name_color = if !selected && unread == UnreadState::None && partner_vanished {
        palette.vanished_name_color()
    } else {
        name_color
    };
    let sub_str = match typing_status {
        TypingStatus::Typing => "✎ Typing...",
        TypingStatus::Paused => "… Entered text",
        TypingStatus::Clear => st.display_name(),
    };

    let mut text_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    text_ui.set_clip_rect(ui.clip_rect().intersect(text_rect));
    text_ui.spacing_mut().item_spacing.y = 2.0;
    crate::emoji::render::add_character_name_with_emojis(
        &mut text_ui,
        pin_mark,
        display_name,
        &unread_suffix,
        partner_vanished,
        general.character_prefix(partner),
        effective_name_color,
        name_font_sz,
        false,
        false,
        Sense::hover(),
    );
    text_ui.add(
        egui::Label::new(RichText::new(sub_str).size(sub_font_sz).color(meta_color))
            .truncate()
            .selectable(false),
    );

    // Right Close icon button
    let painter = ui.painter();
    if close_resp.hovered() && !drag.is_dragging() {
        painter.rect_filled(
            close_rect,
            4.0,
            Color32::from_rgba_unmultiplied(220, 50, 50, 55),
        );
    }
    let close_col = if close_resp.hovered() && !drag.is_dragging() {
        palette.danger
    } else if selected {
        Color32::from_rgba_unmultiplied(255, 255, 255, 190)
    } else if unread != UnreadState::None {
        style.text
    } else {
        palette.text_muted
    };
    paint_icon(
        painter,
        close_rect.center(),
        12.0,
        IconKind::Close,
        close_col,
    );

    if is_being_dragged {
        painter.rect_filled(
            row_rect,
            6.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, if palette.dark { 105 } else { 45 }),
        );
    }
    if let Some(insert_after) = drop_hint {
        paint_drop_indicator(painter, row_rect, insert_after, palette.accent_hover);
    }

    if !drag.is_dragging() {
        let hover_rect =
            Rect::from_min_max(row_rect.min, egui::pos2(close_rect.min.x, row_rect.max.y));
        check_character_hover_rect_with_hint(
            ui,
            row_hovered && !close_resp.hovered(),
            hover_rect,
            partner,
            HoverActionHint::Conversation,
        );
    }

    // Dispatch events (Close button strictly takes precedence over row click; suppress click during drag)
    if !drag.is_dragging() {
        if close_resp.clicked() || row_resp.middle_clicked() {
            event = PmRowEvent::Close;
        } else if row_resp.clicked() {
            event = PmRowEvent::Select;
        }
    }

    row_resp.context_menu(|ui| {
        if ui
            .button(if is_pinned { "Unpin PM" } else { "Pin PM" })
            .clicked()
        {
            event = PmRowEvent::TogglePin;
            ui.close_menu();
        }
        if ui.button("View Profile").clicked() {
            event = PmRowEvent::OpenProfile;
            ui.close_menu();
        }
        for g in groups {
            if group_id.as_deref() == Some(g.id.as_str()) {
                continue;
            }
            if ui.button(format!("Move to folder '{}'", g.name)).clicked() {
                event = PmRowEvent::MoveToGroup(g.id.clone());
                ui.close_menu();
            }
        }
        if group_id.is_some() && ui.button("Remove from folder").clicked() {
            event = PmRowEvent::RemoveFromGroup;
            ui.close_menu();
        }
        if ui.button("Close PM").clicked() {
            event = PmRowEvent::Close;
            ui.close_menu();
        }
    });

    ui.add_space(3.0);
    event
}
