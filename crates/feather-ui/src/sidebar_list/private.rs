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

    let compact = general.is_compact_ui();
    // Measure actual font row heights so status text descenders never clip at any font size.
    let name_font_sz = (general.font_size * if compact { 0.90 } else { 0.94 }).max(11.0);
    let sub_font_sz = (general.font_size * if compact { 0.76 } else { 0.80 }).max(10.0);
    let line_gap = if compact { 0.0 } else { 2.0 };
    let text_block_h = (ui.fonts(|f| {
        f.row_height(&egui::FontId::new(
            name_font_sz,
            crate::fonts::bold_font_family(),
        )) + f.row_height(&egui::FontId::proportional(sub_font_sz))
    }) + line_gap)
        .ceil();
    let pad_v = if compact { 2.5 } else { 6.0 };
    let row_h = (text_block_h + pad_v * 2.0)
        .max(if compact { 34.0 } else { 46.0 })
        .ceil();
    let total_w = ui.available_width();
    let (row_rect, row_resp) =
        ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::click_and_drag());

    // Dedicated Close button rect on the right edge, interacted AFTER row_resp so clicks always register
    let close_sz = if compact { 20.0_f32 } else { 24.0_f32 };
    let close_rect = Rect::from_center_size(
        egui::pos2(
            row_rect.max.x - if compact { 12.0 } else { 16.0 },
            row_rect.center().y,
        ),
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
        if compact { 4 } else { 6 },
        is_being_dragged.then_some(palette.accent),
    );

    // Left avatar with corner status dot badge (scales gently with larger card heights)
    let pad_x = if compact { 4.0_f32 } else { 7.0_f32 };
    let mut text_left = row_rect.min.x + pad_x;
    if general.show_avatars {
        let av_sz = if compact {
            (row_h - 6.0).clamp(24.0, 32.0)
        } else {
            (row_h - 12.0).clamp(34.0, 44.0)
        };
        let av_rad = if compact { 3.5 } else { 5.0 };
        let av_rect = Rect::from_center_size(
            egui::pos2(row_rect.min.x + pad_x + av_sz * 0.5, row_rect.center().y),
            Vec2::splat(av_sz),
        );
        if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), partner) {
            let mut av_ui = ui.new_child(egui::UiBuilder::new().max_rect(av_rect));
            add_avatar_image(&mut av_ui, &tex, sz, av_sz, av_rad, Sense::hover());
        } else {
            ui.painter().rect_filled(av_rect, av_rad, palette.body_bg);
        }
        let dot_center = egui::pos2(av_rect.max.x - 2.5, av_rect.max.y - 2.5);
        crate::status_icon::paint_status_indicator(
            ui.painter(),
            dot_center,
            if compact { 2.8 } else { 3.4 },
            st,
            palette.status_color(st),
            Some(style.fill),
            general.use_status_symbols,
        );
        if awaiting_reply {
            super::awaiting_reply::paint_awaiting_reply_badge(
                ui.painter(),
                egui::pos2(av_rect.min.x + 4.5, av_rect.min.y + 4.5),
                if compact { 6.5 } else { AWAITING_BADGE_RADIUS },
                palette.accent,
                style.fill,
            );
        }
        text_left = av_rect.max.x + if compact { 5.0 } else { 8.0 };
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

    let text_right = (close_rect.min.x - 3.0).max(text_left + 12.0);
    let text_top = (row_rect.center().y - text_block_h * 0.5).max(row_rect.min.y + 1.0);
    let text_rect = Rect::from_min_max(
        egui::pos2(text_left, text_top),
        egui::pos2(text_right, (text_top + text_block_h).min(row_rect.max.y - 1.0)),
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
    text_ui.spacing_mut().item_spacing.y = line_gap;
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

    ui.add_space(if compact { 1.0 } else { 3.0 });
    event
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_storage::{ThemeKind, UiDensity};

    #[test]
    fn pm_card_status_text_never_clips_at_bottom_in_compact_or_basic() {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut images =
            ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.path().into());
        let mut ch = fchat_protocol::Character::new("Alice");
        ch.status = Status::Looking;

        for density in [UiDensity::Basic, UiDensity::Compact] {
            for font_size in [11.0, 14.0, 16.0, 20.0] {
                palette.apply_to_egui_with_density(&ctx, font_size, density);
                let mut general = GeneralSettings::default();
                general.ui_density = density;
                general.font_size = font_size;

                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            Vec2::new(240., 200.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            ui.set_width(210.0);
                            let mut drag = SidebarDragTracker::begin(ctx);
                            render_pm_card(
                                ui,
                                "pm:alice",
                                "Alice",
                                "Alice",
                                Some(&ch),
                                false,
                                false,
                                UnreadState::None,
                                0,
                                TypingStatus::Typing,
                                false,
                                &general,
                                &palette,
                                &mut images,
                                &[],
                                None,
                                &mut drag,
                            );
                        });
                    },
                );

                let (text_rect, clip) = out
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text().contains("Typing") => {
                            Some((Rect::from_min_size(t.pos, t.galley.size()), s.clip_rect))
                        }
                        _ => None,
                    })
                    .expect("missing status text shape");
                assert!(
                    text_rect.bottom() <= clip.bottom() + 0.01,
                    "{density:?} {font_size}pt status text bottom {} clipped by {}",
                    text_rect.bottom(),
                    clip.bottom()
                );
            }
        }
    }
}
