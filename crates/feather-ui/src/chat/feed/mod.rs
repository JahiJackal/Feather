//! Variable-height chat feed. Keep the existing scroll tracker informed even when
//! replacing a measured offscreen group with an equal-height spacer.
mod cache;
mod classic;
mod group;

use crate::media::ImageCache;
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
pub(crate) use cache::Bodies;
pub use cache::FeedCache;
use chrono::Local;
use egui::{Color32, ScrollArea, Sense, Stroke, Vec2};
use fchat_core::{ChatMessage, ChatSession, ConversationKind};
use fchat_storage::{GeneralSettings, LogMessageType};
use std::collections::HashSet;

pub(crate) fn media_allowed(
    sess: &ChatSession,
    general: &GeneralSettings,
    chars: &std::collections::HashMap<String, fchat_protocol::Character>,
) -> bool {
    let conv = sess.active_conversation();
    let is_dm = conv.kind == ConversationKind::Private;
    let is_console = conv.kind == ConversationKind::Console;
    let (partner_is_friend, partner_is_bookmarked) = if is_dm {
        conv.partner
            .as_deref()
            .map(|p| {
                let ch = chars.get(&p.to_lowercase());
                let is_friend =
                    sess.is_character_friend(p) || ch.map(|c| c.is_friend).unwrap_or(false);
                let is_bookmarked = ch.map(|c| c.is_bookmarked).unwrap_or(false);
                (is_friend, is_bookmarked)
            })
            .unwrap_or((false, false))
    } else {
        (false, false)
    };
    let default_embeds = general.media_embed_policy.allows_by_default(
        is_dm,
        is_console,
        partner_is_friend,
        partner_is_bookmarked,
    );
    sess.char_settings
        .conversation_settings
        .get(&conv.key)
        .map(|s| s.media_embeds)
        .unwrap_or(fchat_storage::TriState::Default)
        .resolve(default_embeds)
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    cache: &mut FeedCache,
    sess: &ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    feed_height: f32,
    query: &str,
    modal_open: bool,
    expanded_ads: &mut HashSet<u64>,
    revealed_spoilers: &mut HashSet<String>,
    collapsed_embeds: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) -> HistoryAction {
    let ctx = &ui.ctx().clone();
    let conv = sess.active_conversation();
    let conv_key = &conv.key;
    let conv_name = &conv.name;
    let conv_kind = conv.kind;
    let is_console = conv_kind == ConversationKind::Console;
    let messages = conv.visible_messages();
    let last_read_id = conv.last_read_id;
    cache.prepare(conv, general, query);
    let chars = sess.characters_read();
    let allow_dm_embeds = media_allowed(sess, general, &chars);

    crate::chat::scroll_anchor::track_conversation_switch(
        ctx,
        &sess.own_character,
        conv_key,
        conv_kind,
    );
    let force_scroll_bottom =
        crate::chat::scroll_anchor::has_scroll_to_bottom(ctx, &sess.own_character, conv_key);

    let scroll_reserve = ui.spacing().scroll.bar_width
        + ui.spacing().scroll.bar_inner_margin
        + ui.spacing().scroll.bar_outer_margin
        + 6.0;
    let feed_inner_w = (ui.available_width() - scroll_reserve).max(200.0);
    let viewport_top_y = ui.cursor().min.y;
    let mut anchor_tracker: Option<crate::chat::scroll_anchor::ScrollAnchorTracker> = None;

    let scroll_out = ScrollArea::vertical()
        .id_salt(format!("msg_scroll:{}:{conv_key}", sess.own_character))
        .max_height(feed_height)
        .stick_to_bottom(true)
        .drag_to_scroll(false)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            // Strictly lock inner feed width so BBCode/eicons never cause reflow jitter
            ui.set_min_width(feed_inner_w);
            ui.set_max_width(feed_inner_w);
            if general.is_compact_ui() {
                ui.spacing_mut().item_spacing.y = 0.0;
            } else if general.compact_chat_line_breaks {
                ui.spacing_mut().item_spacing.y = 1.0;
            }

            let content_origin_y = ui.min_rect().min.y;
            let mut tracker = crate::chat::scroll_anchor::ScrollAnchorTracker::begin(
                ctx,
                &sess.own_character,
                conv_key,
                content_origin_y,
                viewport_top_y,
            );

            let today = Local::now().date_naive();
            cache.set_geometry(
                feed_inner_w,
                ctx.pixels_per_point(),
                general,
                allow_dm_embeds,
                today,
            );
            let show_date_dividers = !is_console;
            let mut prev_date = None;
            let mut prev_sender: Option<&str> = None;
            let mut just_drew_last_read = false;
            let viewport_bot_y = viewport_top_y + feed_height;
            // On a cold conversation open at offset 0 that will snap to bottom, avoid giving
            // oldest top messages priority over the newest bottom messages.
            let priming_top = force_scroll_bottom
                && (viewport_top_y - content_origin_y) <= 0.5
                && cache.groups.len() > 16;
            let mut group = Vec::new();
            for (group_idx, row) in cache.groups.iter_mut().enumerate() {
                let indices = &cache.indices[row.indices.clone()];
                let first = &messages[indices[0]];
                let drew_date_divider = show_date_dividers && prev_date.unwrap_or(today) != row.day;
                if drew_date_divider {
                    crate::chat_overlays::render_date_divider(ui, row.day, today, palette);
                }
                prev_date = Some(row.day);
                let user = first.msg_type != LogMessageType::Event && !first.sender.is_empty();
                if general.show_user_message_dividers
                    && !is_console
                    && user
                    && !drew_date_divider
                    && !just_drew_last_read
                    && prev_sender.is_some_and(|s| !s.eq_ignore_ascii_case(&first.sender))
                {
                    sender_divider(ui, palette);
                }
                prev_sender = user.then_some(first.sender.as_str());
                just_drew_last_read = false;

                let group_top_y = ui.cursor().min.y;
                measured_row(
                    ui,
                    first.id,
                    &mut row.height,
                    viewport_top_y,
                    viewport_bot_y,
                    |ui| {
                        group.clear();
                        group.extend(indices.iter().map(|&i| &messages[i]));
                        let near = !priming_top
                            && group_top_y >= viewport_top_y - 400.
                            && group_top_y <= viewport_bot_y + 120.;
                        images
                            .set_fetch_priority(group_idx as u32 + if near { 100_000 } else { 0 });
                        group::render_chat_message_group(
                            ui,
                            &group,
                            today,
                            allow_dm_embeds,
                            is_console,
                            &mut cache.bodies,
                            &chars,
                            sess,
                            general,
                            palette,
                            images,
                            expanded_ads,
                            revealed_spoilers,
                            collapsed_embeds,
                            actions,
                        );
                    },
                );
                let group_bot_y = ui.cursor().min.y;
                tracker.observe_group(first.id, group_top_y, group_bot_y);
                if last_read_id == Some(messages[*indices.last().unwrap()].id) {
                    ui.add(egui::Separator::default().spacing(4.0));
                    just_drew_last_read = true;
                }
            }
            images.reset_fetch_priority();
            // Reserve bottom dead space below the newest message for breathing room
            // and the gradient typing indicator bar in DMs.
            ui.add_space(crate::chat::widgets::CHAT_BOTTOM_DEAD_SPACE);
            anchor_tracker = Some(tracker);
        });

    ui.separator();

    let max_scroll_y = (scroll_out.content_size.y - scroll_out.inner_rect.height()).max(0.0);
    let dist_from_bottom = (max_scroll_y - scroll_out.state.offset.y).max(0.0);
    let settled_at_bottom = if let Some(tracker) = anchor_tracker {
        tracker.finish(
            ctx,
            scroll_out.id,
            scroll_out.state,
            scroll_out.inner_rect.min.y,
            max_scroll_y,
            dist_from_bottom,
            force_scroll_bottom,
        )
    } else {
        false
    };
    if force_scroll_bottom {
        crate::chat::scroll_anchor::settle_scroll_to_bottom(
            ctx,
            &sess.own_character,
            conv_key,
            settled_at_bottom,
        );
    }
    if !ctx.will_discard() {
        if crate::chat_overlays::render_scroll_to_bottom_button(
            ctx,
            &sess.own_character,
            conv_key,
            scroll_out.inner_rect,
            dist_from_bottom,
            modal_open,
            palette,
        ) {
            crate::chat::scroll_anchor::request_scroll_to_bottom(
                ctx,
                &sess.own_character,
                conv_key,
                2,
            );
        }
        if conv_kind == ConversationKind::Private {
            crate::chat::widgets::render_typing_gradient_bar(
                ctx,
                scroll_out.id,
                conv_name,
                conv.typing_status,
                scroll_out.inner_rect,
                modal_open,
                palette,
            );
        }
    }
    if is_console || modal_open || ctx.will_discard() || !query.is_empty() {
        HistoryAction::None
    } else if !force_scroll_bottom
        && scroll_out.state.offset.y <= 160.0
        && (max_scroll_y <= 18.0 || dist_from_bottom > 18.0)
    {
        HistoryAction::Load
    } else if settled_at_bottom {
        HistoryAction::Release
    } else {
        HistoryAction::None
    }
}

pub enum HistoryAction {
    None,
    Load,
    Release,
}

fn sender_divider(ui: &mut egui::Ui, palette: &ThemePalette) {
    let h = if crate::theme::is_compact(ui.ctx()) {
        3.
    } else {
        6.
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    let y = rect.center().y;
    let line = Color32::from_rgba_unmultiplied(
        palette.border.r(),
        palette.border.g(),
        palette.border.b(),
        if palette.dark { 150 } else { 180 },
    );
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 8., y),
            egui::pos2(rect.right() - 8., y),
        ],
        Stroke::new(1.0_f32, line),
    );
}

fn measured_row(
    ui: &mut egui::Ui,
    id: u64,
    height: &mut Option<f32>,
    top: f32,
    bottom: f32,
    draw: impl FnOnce(&mut egui::Ui),
) {
    let y = ui.cursor().min.y;
    // Prime each group once, including the first frame after a width/font change.
    // Compare both edges: a long card can span the entire viewport.
    if let Some(h) = *height {
        if y + h < top - 160. || y > bottom + 160. {
            // allocate_space consumes one auto ID, just like push_id.
            ui.allocate_space(Vec2::new(0., h));
            return;
        }
    }
    *height = Some(ui.push_id(id, draw).response.rect.height());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_height_feed_skips_distant_groups_without_moving_anchors() {
        let ctx = egui::Context::default();
        let mut heights = vec![None; 500];
        let mut frame = |scroll: f32| {
            let mut rendered = Vec::new();
            let mut anchors = Vec::new();
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    rendered.clear();
                    anchors.clear();
                    for (i, h) in heights.iter_mut().enumerate() {
                        measured_row(ui, i as u64, h, scroll, scroll + 600., |ui| {
                            rendered.push(i);
                            let height = if i == 100 {
                                1400.
                            } else {
                                20. + (i % 7) as f32 * 2.25
                            };
                            ui.allocate_space(Vec2::new(300., height));
                        });
                        anchors.push(ui.cursor().min.y);
                    }
                });
            });
            (rendered, anchors)
        };
        let (initial, anchors) = frame(0.);
        assert_eq!(initial.len(), 500);
        for scroll in [0., anchors[99] + 400., anchors[240], anchors[499] - 600.] {
            let (visited, positions) = frame(scroll);
            assert_eq!(positions, anchors);
            assert!(visited.len() < 40);
            assert!(!visited.is_empty());
            if scroll == anchors[99] + 400. {
                assert!(visited.contains(&100));
            }
            eprintln!("scroll={scroll}: {} groups rendered", visited.len());
        }
    }
}

#[cfg(all(test, debug_assertions))]
mod integration_tests;

#[cfg(all(test, debug_assertions))]
mod history_tests;
