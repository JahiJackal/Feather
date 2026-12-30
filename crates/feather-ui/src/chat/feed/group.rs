use super::{
    cache, Bodies, ChatMessage, ChatSession, Color32, GeneralSettings, HashSet, ImageCache, Local,
    LogMessageType, ModalAction, Sense, Stroke, ThemePalette, Vec2,
};
use crate::bbcode_render::{render_dm_media_embeds, BBCodeRenderCtx};
use crate::hover_card::check_character_hover;
use crate::media::add_avatar_image;
use egui::RichText;
use fchat_protocol::{Character, Gender};
use fchat_storage::ChatLayoutMode;
use std::collections::HashMap;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_chat_message_group(
    ui: &mut egui::Ui,
    group: &[&ChatMessage],
    today: chrono::NaiveDate,
    allow_dm_embeds: bool,
    is_console: bool,
    bodies: &mut Bodies,
    chars: &HashMap<String, Character>,
    sess: &ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    expanded_ads: &mut HashSet<u64>,
    revealed_spoilers: &mut HashSet<String>,
    collapsed_embeds: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let Some(&first) = group.first() else {
        return;
    };

    let first_ts = crate::chat_overlays::format_message_timestamp(
        first.time.with_timezone(&Local),
        today,
        general.use_12_hour_time,
        general.show_seconds,
    );

    let bg = if first.msg_type == LogMessageType::Warn || first.msg_type == LogMessageType::Bcast {
        palette.warn_bg
    } else if first.is_highlight {
        palette.highlight_bg
    } else if first.msg_type == LogMessageType::Ad {
        palette.ad_bg
    } else if first.is_own {
        palette.own_msg_bg
    } else if is_console {
        palette.panel_bg
    } else {
        Color32::TRANSPARENT
    };
    let card_stroke = if is_console {
        Stroke::new(1.0_f32, palette.border)
    } else {
        Stroke::NONE
    };
    let compact_ui = general.is_compact_ui();
    let compact_breaks = general.effective_compact_chat_line_breaks();
    let card_margin = if is_console {
        if compact_ui {
            egui::Margin::symmetric(6, 2)
        } else {
            egui::Margin::symmetric(10, 6)
        }
    } else if compact_ui {
        egui::Margin::symmetric(5, 1)
    } else if compact_breaks {
        egui::Margin::symmetric(8, 2)
    } else {
        egui::Margin::symmetric(8, 4)
    };

    // Render in-conversation system/status events as unmistakable, themed status cards
    // (works in both Modern and Classic layouts; Console keeps its own compact log cards).
    if !is_console && first.msg_type == LogMessageType::Event {
        for msg in group {
            let ts = &first_ts;
            if let Some(act) = crate::chat::status_card::render_status_event_card(
                ui,
                msg.id,
                &msg.text,
                ts,
                chars,
                general,
                palette,
                images,
                bodies,
                revealed_spoilers,
                allow_dm_embeds,
                &sess.char_settings.favorite_eicons,
                actions,
            ) {
                actions.push(act.into());
            }
        }
        return;
    }

    let sender_vanished = !first.sender.is_empty() && general.is_vanished(&first.sender);
    let sender_display = crate::theme::format_character_display_name_with_prefix(
        &first.sender,
        sender_vanished,
        if first.sender.is_empty() {
            None
        } else {
            general.character_prefix(&first.sender)
        },
    );
    let sender_color = if sender_vanished {
        palette.vanished_name_color()
    } else if let Some(cc) = images.effective_name_color_override(&first.sender) {
        palette.character_name_color(
            Gender::None,
            Some(cc),
            general.colorblind_mode,
            general.show_custom_name_colors,
        )
    } else {
        chars
            .get(&first.sender.to_lowercase())
            .map(|c| palette.gender_color(c.effective_gender(), general.colorblind_mode))
            .unwrap_or(palette.text_primary)
    };

    egui::Frame::new()
        .fill(bg)
        .stroke(card_stroke)
        .inner_margin(card_margin)
        .corner_radius(if compact_ui { 3.5 } else { 5.0 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if compact_ui || (!is_console && compact_breaks) {
                ui.spacing_mut().item_spacing.y = 0.0;
            }

            match general.layout_mode {
                ChatLayoutMode::Classic => {
                    for msg in group {
                        let ts = &first_ts;
                        let body = bodies.get(msg, expanded_ads.contains(&msg.id));
                        let scope = format!("m:{}", msg.id);
                        let mut rctx = BBCodeRenderCtx {
                            palette,
                            colorblind: general.colorblind_mode,
                            show_gender_markers: general.show_gender_markers,
                            animated_eicons: general.animated_eicons,
                            base_font_size: if msg.msg_type == LogMessageType::Event {
                                general.font_size * 0.92
                            } else {
                                general.font_size
                            },
                            characters: chars,
                            images,
                            revealed_spoilers,
                            scope_id: &scope,
                            hover_preview_links: !allow_dm_embeds,
                            allow_visualiser_embeds: allow_dm_embeds
                                && msg.msg_type != LogMessageType::Event,
                            inlines: None,
                            underline_users: !is_console,
                            pinned_eicons: &general.pinned_eicons,
                            eicon_categories: &general.eicon_categories,
                            char_pinned_eicons: &sess.char_settings.favorite_eicons,
                        };
                        super::classic::render(
                            ui, ts, msg, &sender_display, sender_color, &body.text, &mut rctx, actions,
                        );
                        render_extras(
                            ui,
                            body,
                            msg,
                            &scope,
                            allow_dm_embeds,
                            palette,
                            images,
                            collapsed_embeds,
                            expanded_ads,
                            actions,
                        );
                    }
                }
                ChatLayoutMode::Modern => {
                    if first.msg_type == LogMessageType::Event {
                        let nodes = bodies.event(first.id, &first.text);
                        let scope = format!("m:{}", first.id);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("[{first_ts}]"))
                                    .small()
                                    .color(palette.text_muted),
                            );
                            let mut rctx = BBCodeRenderCtx {
                                palette,
                                colorblind: general.colorblind_mode,
                                show_gender_markers: general.show_gender_markers,
                                animated_eicons: general.animated_eicons,
                                base_font_size: general.font_size * 0.9,
                                characters: chars,
                                images,
                                revealed_spoilers,
                                scope_id: &scope,
                                hover_preview_links: !allow_dm_embeds,
                                allow_visualiser_embeds: false,
                                inlines: None,
                                underline_users: !is_console,
                                pinned_eicons: &general.pinned_eicons,
                                eicon_categories: &general.eicon_categories,
                                char_pinned_eicons: &sess.char_settings.favorite_eicons,
                            };
                            if let Some(act) = nodes.render(ui, &mut rctx) {
                                actions.push(act.into());
                            }
                        });
                    } else {
                        ui.horizontal_top(|ui| {
                            let avatar_sz = if compact_ui { 26.0 } else { 36.0 };
                            let avatar_rad = if compact_ui { 4.0 } else { 5.0 };
                            if general.show_avatars && !first.sender.is_empty() {
                                if let Some((tex, sz)) =
                                    images.get_or_load_avatar(ui.ctx(), &first.sender)
                                {
                                    let resp = add_avatar_image(
                                        ui,
                                        &tex,
                                        sz,
                                        avatar_sz,
                                        avatar_rad,
                                        Sense::click(),
                                    );
                                    check_character_hover(ui, &resp, &first.sender);
                                    if resp.clicked() {
                                        actions
                                            .push(ModalAction::OpenProfile(first.sender.clone()));
                                    } else if resp.secondary_clicked() {
                                        actions
                                            .push(ModalAction::OpenUserMenu(first.sender.clone()));
                                    }
                                } else {
                                    // Reserve exact box while loading so short messages never change height
                                    let (rect, resp) = ui
                                        .allocate_exact_size(Vec2::splat(avatar_sz), Sense::click());
                                    ui.painter()
                                        .rect_filled(rect, avatar_rad, palette.panel_bg);
                                    check_character_hover(ui, &resp, &first.sender);
                                    if resp.clicked() {
                                        actions
                                            .push(ModalAction::OpenProfile(first.sender.clone()));
                                    } else if resp.secondary_clicked() {
                                        actions
                                            .push(ModalAction::OpenUserMenu(first.sender.clone()));
                                    }
                                }
                            }

                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());

                                // Header rendered once for the whole fused card
                                if !first.sender.is_empty() {
                                    ui.horizontal(|ui| {
                                        let resp = crate::chat::widgets::clickable_character_name(
                                            ui,
                                            &sender_display,
                                            sender_color,
                                            general.font_size,
                                            false,
                                            false,
                                        );
                                        check_character_hover(ui, &resp, &first.sender);
                                        if resp.clicked() {
                                            actions.push(ModalAction::OpenProfile(
                                                first.sender.clone(),
                                            ));
                                        } else if resp.secondary_clicked() {
                                            actions.push(ModalAction::OpenUserMenu(
                                                first.sender.clone(),
                                            ));
                                        }
                                        let tag = match first.msg_type {
                                            LogMessageType::Ad => "AD",
                                            LogMessageType::Warn => "WARN",
                                            LogMessageType::Roll => "ROLL",
                                            LogMessageType::Bcast => "BROADCAST",
                                            LogMessageType::Action => "ACTION",
                                            _ => "",
                                        };
                                        if !tag.is_empty() {
                                            ui.label(
                                                RichText::new(format!("[{tag}]"))
                                                    .small()
                                                    .color(palette.warning),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(&first_ts)
                                                .small()
                                                .color(palette.text_muted),
                                        );
                                    });
                                }

                                // Every consecutive message from this sender fused into the same card
                                for (idx, msg) in group.iter().enumerate() {
                                    if idx > 0 {
                                        if !compact_breaks {
                                            ui.add_space(2.0);
                                        }
                                        let prev_ts_secs = group[idx - 1].time.timestamp();
                                        if (msg.time.timestamp() - prev_ts_secs).abs() >= 300 {
                                            let sub_ts =
                                                crate::chat_overlays::format_message_timestamp(
                                                    msg.time.with_timezone(&Local),
                                                    today,
                                                    general.use_12_hour_time,
                                                    general.show_seconds,
                                                );
                                            ui.label(
                                                RichText::new(sub_ts)
                                                    .small()
                                                    .color(palette.text_muted),
                                            );
                                        }
                                    }

                                    let body = bodies.get(msg, expanded_ads.contains(&msg.id));
                                    let scope = format!("m:{}", msg.id);
                                    let mut rctx = BBCodeRenderCtx {
                                        palette,
                                        colorblind: general.colorblind_mode,
                                        show_gender_markers: general.show_gender_markers,
                                        animated_eicons: general.animated_eicons,
                                        base_font_size: general.font_size,
                                        characters: chars,
                                        images,
                                        revealed_spoilers,
                                        scope_id: &scope,
                                        hover_preview_links: !allow_dm_embeds,
                                        allow_visualiser_embeds: allow_dm_embeds,
                                        inlines: None,
                                        underline_users: !is_console,
                                        pinned_eicons: &general.pinned_eicons,
                                        eicon_categories: &general.eicon_categories,
                                        char_pinned_eicons: &sess.char_settings.favorite_eicons,
                                    };
                                    let act = if msg.msg_type == LogMessageType::Action {
                                        crate::bbcode_render::render_action_bbcode(
                                            ui,
                                            &msg.sender,
                                            sender_color,
                                            &msg.text,
                                            &body.text,
                                            &mut rctx,
                                        )
                                    } else {
                                        body.text.render(ui, &mut rctx)
                                    };
                                    if let Some(act) = act {
                                        actions.push(act.into());
                                    }

                                    render_extras(
                                        ui,
                                        body,
                                        msg,
                                        &scope,
                                        allow_dm_embeds,
                                        palette,
                                        images,
                                        collapsed_embeds,
                                        expanded_ads,
                                        actions,
                                    );
                                }
                            });
                        });
                    }
                }
            }
        });
    if is_console {
        ui.add_space(if compact_ui { 1.0 } else { 3.0 });
    }
}

#[allow(clippy::too_many_arguments)]
fn render_extras(
    ui: &mut egui::Ui,
    body: &cache::Body,
    msg: &ChatMessage,
    scope: &str,
    allow_dm_embeds: bool,
    palette: &ThemePalette,
    images: &mut ImageCache,
    collapsed_embeds: &mut HashSet<String>,
    expanded_ads: &mut HashSet<u64>,
    actions: &mut Vec<ModalAction>,
) {
    if allow_dm_embeds && msg.msg_type != LogMessageType::Event {
        let urls = &body.urls;
        if !urls.is_empty() {
            if let Some(act) =
                render_dm_media_embeds(ui, urls, scope, palette, images, collapsed_embeds)
            {
                actions.push(act.into());
            }
        }
    }

    if body.collapsed {
        if ui.small_button("▼ Expand full ad").clicked() {
            expanded_ads.insert(msg.id);
        }
    } else if body.long_ad {
        if ui.small_button("▲ Collapse ad").clicked() {
            expanded_ads.remove(&msg.id);
        }
    }
}
