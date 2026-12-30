use super::{
    conv_menu,
    reorder::{paint_lifted_highlight, HoldOutcome},
    status::{short_status, status_color},
    widgets, Live, Screen,
};
use crate::{
    chat::{MUTED, NAVY, PANEL},
    client::button,
    input::{Field, Prompt},
    rich::{bold, SKY, TEXT},
};
use egui::{pos2, vec2, Align2, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use fchat_core::{ChatSession, ConversationKind, UnreadState, CONSOLE_KEY};

impl Live {
    pub(super) fn navigation(&mut self, ui: &mut Ui, chat: &ChatSession) {
        // In landscape the keyboard can leave just enough room for the search row.
        if ui.available_height() < 215.0 {
            return;
        }
        let mut area = ui.available_rect_before_wrap();
        area.min.y = area.max.y - 56.0;
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt("navigation"));
        bar.columns(3, |cols| {
            for (i, (target, label)) in [
                (Screen::Chats, "Chats"),
                (Screen::Friends, "Friends"),
                (Screen::Settings, "Settings"),
            ]
            .into_iter()
            .enumerate()
            {
                let active = target == self.screen;
                if widgets::nav(
                    &mut cols[i],
                    i,
                    label,
                    active,
                    i == 0 && chat.has_any_unread(),
                ) && !active
                {
                    self.new_pm = false;
                    self.conv_menu = None;
                    self.nav_stack.clear();
                    self.screen = target;
                    self.pending = None;
                    self.notice.clear();
                }
            }
        });
        let mut content = ui.available_rect_before_wrap();
        content.max.y = area.min.y - 8.0;
        ui.set_max_height(content.height().max(1.0));
        ui.shrink_clip_rect(content);
    }

    pub(super) fn chats(&mut self, ui: &mut Ui, chat: &mut ChatSession) -> Option<Field> {
        let mut prompt = None;
        let compact = ui.available_height() < 230.0;
        if !self.new_pm || ui.available_height() >= 190.0 {
            let own = chat.own_character.clone();
            let own_status = chat.own_status;
            let console_unread = chat.console.unread != UnreadState::None;

            // Single top bar: [+]   [Avatar + Own Character (slide to switch)]   [>_ Console]
            let bar_h = if compact { 44.0 } else { 54.0 };
            let btn_side = if compact { 38.0 } else { 44.0 };
            let (_, bar) = ui.allocate_space(vec2(ui.available_width(), bar_h));
            let left_rect = Rect::from_center_size(
                pos2(bar.left() + btn_side * 0.5, bar.center().y),
                vec2(btn_side, btn_side),
            );
            let right_rect = Rect::from_center_size(
                pos2(bar.right() - btn_side * 0.5, bar.center().y),
                vec2(btn_side, btn_side),
            );
            if add_character_button(ui, left_rect) {
                self.add_character_requested = true;
                return None;
            }
            if console_button(ui, right_rect, console_unread) {
                self.select(chat, CONSOLE_KEY);
                return None;
            }

            let side_pad = btn_side + 10.0;
            let center_rect = Rect::from_min_max(
                pos2(bar.left() + side_pad, bar.top()),
                pos2(
                    (bar.right() - side_pad).max(bar.left() + side_pad + 1.0),
                    bar.bottom(),
                ),
            );
            let center_resp = ui.interact(
                center_rect,
                ui.id().with("chats-char-bar"),
                Sense::click(),
            );
            let (pressed, released, pos) = ui.input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_released(),
                    i.pointer.interact_pos(),
                )
            });
            if pressed {
                self.bar_swipe_start = pos.filter(|p| center_rect.contains(*p));
            }
            let mut swiped = false;
            if released {
                if let (Some(start), Some(end)) = (self.bar_swipe_start.take(), pos) {
                    let delta = end - start;
                    if delta.x.abs() >= 40.0 && delta.x.abs() > delta.y.abs() * 1.2 {
                        self.switch_character = if delta.x < 0.0 { 1 } else { -1 };
                        swiped = true;
                    }
                }
            }

            let multi = self.character_count > 1;
            let center_y = if multi {
                bar.center().y - 4.0
            } else {
                bar.center().y
            };
            let avatar_side = if compact { 28.0 } else { 34.0 };
            let avatar_gap = 8.0;
            let mut name_job =
                egui::text::LayoutJob::simple_singleline(own.clone(), bold(18.0), TEXT);
            name_job.wrap.max_width = (center_rect.width() - avatar_side - avatar_gap).max(1.0);
            name_job.wrap.max_rows = 1;
            name_job.wrap.break_anywhere = true;
            let galley = ui.fonts(|f| f.layout_job(name_job));
            let group_w = avatar_side + avatar_gap + galley.size().x;
            let start_x = (center_rect.center().x - group_w * 0.5).max(center_rect.left());
            let avatar_rect = Rect::from_center_size(
                pos2(start_x + avatar_side * 0.5, center_y),
                vec2(avatar_side, avatar_side),
            );
            let round = (avatar_side * 0.5).round() as u8;
            if !self.media.paint(ui, &own, avatar_rect, round) {
                ui.painter()
                    .circle_filled(avatar_rect.center(), avatar_side * 0.5, PANEL);
                ui.painter().text(
                    avatar_rect.center(),
                    Align2::CENTER_CENTER,
                    own.chars().next().unwrap_or('?'),
                    bold(15.0),
                    SKY,
                );
            }
            let dot_pos = avatar_rect.right_bottom() - vec2(4.0, 4.0);
            ui.painter().circle_filled(dot_pos, 5.5, NAVY);
            ui.painter()
                .circle_filled(dot_pos, 4.0, status_color(own_status));
            ui.painter().galley(
                pos2(
                    avatar_rect.right() + avatar_gap,
                    center_y - galley.size().y * 0.5,
                ),
                galley,
                TEXT,
            );
            if multi {
                let count = self.character_count.min(8);
                let span = (count as f32 - 1.0) * 10.0;
                let base_x = center_rect.center().x - span * 0.5;
                let dot_y = bar.bottom() - 5.0;
                for i in 0..count {
                    let active = i == self.character_index;
                    ui.painter().circle_filled(
                        pos2(base_x + i as f32 * 10.0, dot_y),
                        if active { 3.2 } else { 2.2 },
                        if active {
                            SKY
                        } else {
                            MUTED.gamma_multiply(0.4)
                        },
                    );
                }
            }
            if center_resp.clicked() && !swiped && self.switch_character == 0 {
                self.open_profile(chat, &own, ui.ctx());
                return None;
            }

            // Compact tappable status bar (hidden in tight landscape so rows stay visible)
            if !compact {
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let p = ui.painter();
                    p.rect_filled(rect, 12, PANEL);
                    p.circle_filled(
                        rect.left_center() + vec2(16.0, 0.0),
                        5.0,
                        status_color(chat.own_status),
                    );
                    let badge = p.text(
                        rect.right_center() - vec2(12.0, 0.0),
                        Align2::RIGHT_CENTER,
                        "Status",
                        bold(13.0),
                        SKY,
                    );
                    let msg = fchat_bbcode::strip_bbcode_for_notification(&chat.own_status_msg);
                    let summary = if msg.is_empty() {
                        format!("{}  ·  Set status message…", short_status(chat.own_status))
                    } else {
                        format!("{}  ·  {msg}", short_status(chat.own_status))
                    };
                    let text_rect = Rect::from_min_max(
                        rect.left_top() + vec2(28.0, 0.0),
                        pos2((badge.left() - 8.0).max(rect.left() + 30.0), rect.bottom()),
                    );
                    widgets::line(
                        ui,
                        text_rect,
                        &summary,
                        FontId::proportional(14.0),
                        if msg.is_empty() { MUTED } else { TEXT },
                    );
                }
                if resp.clicked() {
                    self.open_status(chat);
                    return None;
                }
            }
            if !self.notice.is_empty() {
                ui.colored_label(SKY, &self.notice);
            }
        }
        ui.columns(2, |cols| {
            if button(&mut cols[0], "Channels") {
                self.push_nav(chat);
                self.screen = Screen::Channels;
                self.new_pm = false;
            }
            if button(&mut cols[1], if self.new_pm { "Cancel" } else { "New PM" }) {
                self.new_pm = !self.new_pm;
            }
        });
        if self.new_pm {
            prompt = Some(Prompt::Private.place(ui));
        }
        let mut selected = None;
        let mut open_menu = None;
        self.hold.begin_frame();
        let drag_scroll = !self.hold.is_scroll_locked();
        let list_out = ScrollArea::vertical()
            .id_salt("conversations")
            .drag_to_scroll(drag_scroll)
            .min_scrolled_height(1.0)
            .show(ui, |ui| {
                for (label, is_private, items) in [
                    ("Messages", true, &chat.private_convs),
                    ("Channels", false, &chat.channel_convs),
                ] {
                    if items.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(label).font(bold(15.0)).color(MUTED));
                    for conv in items {
                        let target_id = if is_private {
                            conv.partner.as_deref().unwrap_or(&conv.name)
                        } else {
                            conv.channel_id.as_deref().unwrap_or(&conv.key)
                        };
                        let pinned = conv_menu::is_pinned(chat, is_private, target_id);
                        let action = if conv.unread_count > 0 {
                            format!("{} new", conv.unread_count)
                        } else {
                            String::new()
                        };
                        let symbol = if conv.kind == ConversationKind::Channel {
                            "#".into()
                        } else {
                            conv.name.chars().next().unwrap_or('?').to_string()
                        };
                        let detail = if !conv.entered_chat.is_empty() {
                            "Unsent draft".into()
                        } else if let Some(m) = conv.visible_messages().back() {
                            fchat_bbcode::strip_bbcode_for_notification(&m.text)
                        } else if conv.kind == ConversationKind::Channel {
                            "Joined channel".into()
                        } else {
                            "Private conversation".into()
                        };
                        let resp = widgets::row_response(
                            ui,
                            is_private.then_some(&mut self.media),
                            &symbol,
                            &conv.name,
                            &detail,
                            &action,
                            pinned,
                            if conv.unread_count > 0 {
                                widgets::MINT
                            } else {
                                SKY
                            },
                        );
                        if self.hold.active_key() == Some(conv.key.as_str()) {
                            paint_lifted_highlight(ui, resp.rect, self.hold.is_dragging());
                        }
                        self.hold.record_row(is_private, &conv.key, resp.rect);
                        let menu_info = conv_menu::ConvMenu {
                            key: conv.key.clone(),
                            name: conv.name.clone(),
                            target_id: target_id.to_owned(),
                            is_private,
                        };
                        if let Some(menu) = self.hold.observe(ui, &resp, menu_info) {
                            open_menu = Some(menu);
                        } else if resp.clicked()
                            && !self.hold.suppress_click
                            && self.conv_menu.is_none()
                        {
                            selected = Some(conv.key.clone());
                        }
                    }
                }
                if chat.channel_convs.is_empty() && chat.private_convs.is_empty() {
                    ui.add_space(12.0);
                    ui.colored_label(
                        MUTED,
                        "Join a channel or choose someone in Friends to start a chat.",
                    );
                }
            });
        let mut scroll_out = list_out;
        let vp = scroll_out.inner_rect;
        // Gently auto-scroll near top/bottom edges while dragging a conversation.
        if self.hold.is_dragging() {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                let edge = 44.0;
                if pos.y < vp.top() + edge && scroll_out.state.offset.y > 0.0 {
                    scroll_out.state.offset.y = (scroll_out.state.offset.y - 8.0).max(0.0);
                    scroll_out.state.store(ui.ctx(), scroll_out.id);
                    ui.ctx().request_repaint();
                } else if pos.y > vp.bottom() - edge {
                    let max_y = (scroll_out.content_size.y - vp.height()).max(0.0);
                    if scroll_out.state.offset.y < max_y {
                        scroll_out.state.offset.y = (scroll_out.state.offset.y + 8.0).min(max_y);
                        scroll_out.state.store(ui.ctx(), scroll_out.id);
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        match self.hold.finish_frame(ui, vp) {
            HoldOutcome::None => {}
            HoldOutcome::OpenMenu(menu) => open_menu = Some(menu),
            HoldOutcome::Reorder {
                is_private,
                from_key,
                to_key,
                insert_after,
            } => {
                if is_private {
                    chat.reorder_private_conversation(&from_key, &to_key, insert_after);
                } else {
                    chat.reorder_channel_conversation(&from_key, &to_key, insert_after);
                }
                ui.ctx().request_repaint();
            }
        }
        if let Some(menu) = open_menu {
            self.conv_menu = Some(menu);
            ui.ctx().request_repaint();
            return None;
        }
        if let Some(key) = selected {
            self.select(chat, &key);
        }
        prompt
    }
}

fn add_character_button(ui: &mut Ui, rect: Rect) -> bool {
    let resp = ui.interact(rect, ui.id().with("chats-add-char"), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let c = rect.center();
    let s = Stroke::new(2.2_f32, SKY);
    p.line_segment([c + vec2(-6.5, 0.0), c + vec2(6.5, 0.0)], s);
    p.line_segment([c + vec2(0.0, -6.5), c + vec2(0.0, 6.5)], s);
    resp.clicked()
}

fn console_button(ui: &mut Ui, rect: Rect, unread: bool) -> bool {
    let resp = ui.interact(rect, ui.id().with("chats-console"), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let c = rect.center();
    let s = Stroke::new(2.0_f32, SKY);
    // `>_` prompt glyph
    p.line_segment([c + vec2(-7.0, -5.0), c + vec2(-1.5, 0.0)], s);
    p.line_segment([c + vec2(-1.5, 0.0), c + vec2(-7.0, 5.0)], s);
    p.line_segment([c + vec2(1.0, 5.0), c + vec2(7.5, 5.0)], s);
    if unread {
        p.circle_filled(rect.right_top() + vec2(-8.0, 8.0), 4.0, widgets::MINT);
    }
    resp.clicked()
}
