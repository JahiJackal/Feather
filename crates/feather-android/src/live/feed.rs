use super::{status::status_color, widgets, Live, NavEntry};
use crate::{
    chat::{Message, MessageAction, MUTED, NAVY, PANEL},
    input::{Field, Prompt},
    rich::{bold, SKY, TEXT},
};
use chrono::Local;
use egui::{pos2, vec2, Align2, FontId, Rect, RichText, ScrollArea, Sense, Stroke, Ui};
use fchat_core::{ChatSession, ConnectionStatus, ConversationKind, CONSOLE_KEY};
use fchat_protocol::{Status, TypingStatus};
use fchat_storage::LogMessageType;

fn back_arrow_button(ui: &mut Ui, rect: Rect) -> bool {
    let resp = ui.interact(rect, ui.id().with("feed-back"), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let c = rect.center();
    let stroke = Stroke::new(2.2_f32, SKY);
    p.line_segment([c + vec2(7.0, 0.0), c + vec2(-6.0, 0.0)], stroke);
    p.line_segment([c + vec2(-6.0, 0.0), c + vec2(0.5, -6.5)], stroke);
    p.line_segment([c + vec2(-6.0, 0.0), c + vec2(0.5, 6.5)], stroke);
    resp.clicked()
}

fn close_x_button(ui: &mut Ui, rect: Rect) -> bool {
    let resp = ui.interact(rect, ui.id().with("feed-close"), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let c = rect.center();
    let stroke = Stroke::new(2.2_f32, MUTED);
    p.line_segment([c + vec2(-6.0, -6.0), c + vec2(6.0, 6.0)], stroke);
    p.line_segment([c + vec2(6.0, -6.0), c + vec2(-6.0, 6.0)], stroke);
    resp.clicked()
}

impl Live {
    pub(super) fn feed(&mut self, ui: &mut Ui, chat: &mut ChatSession) -> Option<Field> {
        let key = chat.active_conversation().key.clone();
        let console = key == CONSOLE_KEY;
        let is_private = chat.active_conversation().kind == ConversationKind::Private;
        let partner = chat.active_conversation().partner.clone();
        let conv_name = chat.active_conversation().name.clone();
        let partner_status = partner
            .as_deref()
            .and_then(|name| chat.with_character(name, |c| c.status))
            .unwrap_or(Status::Offline);
        let mut go_back = false;
        let mut leave = false;
        let mut open_partner_profile = false;
        let compact = ui.available_height() < 200.0;
        let bar_h = if compact { 44.0 } else { 52.0 };

        // Single top bar: [←]  [Avatar + Name]  [×]
        let (_, bar_rect) = ui.allocate_space(vec2(ui.available_width(), bar_h));
        let btn_side = if compact { 38.0 } else { 44.0 };
        let left_rect = Rect::from_center_size(
            pos2(bar_rect.left() + btn_side * 0.5, bar_rect.center().y),
            vec2(btn_side, btn_side),
        );
        if back_arrow_button(ui, left_rect) {
            go_back = true;
        }
        if !console {
            let right_rect = Rect::from_center_size(
                pos2(bar_rect.right() - btn_side * 0.5, bar_rect.center().y),
                vec2(btn_side, btn_side),
            );
            if close_x_button(ui, right_rect) {
                leave = true;
            }
        }
        let side_pad = btn_side + 10.0;
        let center_rect = Rect::from_min_max(
            pos2(bar_rect.left() + side_pad, bar_rect.top()),
            pos2(
                (bar_rect.right() - side_pad).max(bar_rect.left() + side_pad + 1.0),
                bar_rect.bottom(),
            ),
        );
        let avatar_side = if compact { 28.0 } else { 34.0 };
        let avatar_gap = 8.0;
        let name_max_w = (center_rect.width() - avatar_side - avatar_gap).max(1.0);
        let mut name_job = egui::text::LayoutJob::simple_singleline(
            conv_name.clone(),
            bold(if compact { 16.0 } else { 18.0 }),
            TEXT,
        );
        name_job.wrap.max_width = name_max_w;
        name_job.wrap.max_rows = 1;
        name_job.wrap.break_anywhere = true;
        let galley = ui.fonts(|f| f.layout_job(name_job));
        let group_w = avatar_side + avatar_gap + galley.size().x;
        let start_x = (center_rect.center().x - group_w * 0.5).max(center_rect.left());
        let hit_rect = Rect::from_min_max(
            pos2(start_x - 4.0, bar_rect.top()),
            pos2(
                (start_x + group_w + 4.0).min(center_rect.right()),
                bar_rect.bottom(),
            ),
        );
        let center_resp = ui.interact(
            hit_rect,
            ui.id().with("feed-profile"),
            if is_private {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let avatar_rect = Rect::from_center_size(
            pos2(start_x + avatar_side * 0.5, bar_rect.center().y),
            vec2(avatar_side, avatar_side),
        );
        let round = (avatar_side * 0.5).round() as u8;
        if is_private {
            let p_name = partner.as_deref().unwrap_or(&conv_name);
            if !self.media.paint(ui, p_name, avatar_rect, round) {
                ui.painter()
                    .circle_filled(avatar_rect.center(), avatar_side * 0.5, PANEL);
                ui.painter().text(
                    avatar_rect.center(),
                    Align2::CENTER_CENTER,
                    p_name.chars().next().unwrap_or('?'),
                    bold(15.0),
                    SKY,
                );
            }
            let dot_pos = avatar_rect.right_bottom() - vec2(4.0, 4.0);
            ui.painter().circle_filled(dot_pos, 5.5, NAVY);
            ui.painter()
                .circle_filled(dot_pos, 4.0, status_color(partner_status));
        } else {
            let symbol = if console { ">" } else { "#" };
            let color = if console { MUTED } else { SKY };
            ui.painter().circle_filled(
                avatar_rect.center(),
                avatar_side * 0.5,
                color.gamma_multiply(0.17),
            );
            ui.painter().text(
                avatar_rect.center(),
                Align2::CENTER_CENTER,
                symbol,
                bold(16.0),
                color,
            );
        }
        let text_pos = pos2(
            avatar_rect.right() + avatar_gap,
            bar_rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, TEXT);
        ui.painter().line_segment(
            [bar_rect.left_bottom(), bar_rect.right_bottom()],
            Stroke::new(1.0_f32, PANEL),
        );
        if is_private && center_resp.clicked() {
            open_partner_profile = true;
        }

        if go_back {
            self.notice.clear();
            let ctx = ui.ctx().clone();
            self.go_back(chat, &ctx);
            return None;
        }
        if leave {
            chat.close_conversation(&key);
            self.nav_stack
                .retain(|e| !matches!(e, NavEntry::Feed(k) if k == &key));
            let ctx = ui.ctx().clone();
            self.go_back(chat, &ctx);
            return None;
        }
        if open_partner_profile {
            if let Some(name) = partner {
                self.open_profile(chat, &name, ui.ctx());
                return None;
            }
        }

        let conv = chat.active_conversation();
        let typing = if conv.kind == ConversationKind::Private {
            conv.typing_status
        } else {
            TypingStatus::Clear
        };
        if !compact {
            if let Some(info) = conv.error_text.as_ref().or(conv.info_text.as_ref()) {
                ui.colored_label(SKY, info);
            }
            if !self.notice.is_empty() {
                ui.colored_label(MUTED, &self.notice);
            }
        }
        let mut prompt = None;
        let mut pending_action = MessageAction::None;
        let mut load_older = false;
        let messages = conv.visible_messages();
        if self.cache.len() > messages.len() + 32 {
            self.cache
                .retain(|id, _| messages.iter().any(|m| m.id == *id));
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            if !console && !conv.is_sending_ads && chat.status == ConnectionStatus::Connected {
                let mut editor = Prompt::Message {
                    key: key.clone(),
                    draft: conv.entered_chat.clone(),
                }
                .place(ui);
                crate::eicons::suggest(ui, &mut self.media, &chat.char_settings, &mut editor);
                prompt = Some(editor);
                match typing {
                    TypingStatus::Typing => {
                        ui.label(
                            RichText::new(format!("{conv_name} is typing…"))
                                .font(FontId::proportional(13.0))
                                .color(widgets::MINT),
                        );
                    }
                    TypingStatus::Paused => {
                        ui.label(
                            RichText::new(format!("{conv_name} has entered text"))
                                .font(FontId::proportional(13.0))
                                .color(MUTED),
                        );
                    }
                    TypingStatus::Clear => {}
                }
            } else if conv.is_sending_ads {
                ui.colored_label(MUTED, "Ads only · Read-only in this preview");
            }
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                let mut out = ScrollArea::vertical()
                    .min_scrolled_height(1.)
                    .id_salt(("feed", &key))
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if messages.is_empty() {
                            ui.colored_label(MUTED, "No messages yet.");
                        }
                        for m in messages {
                            let action = self
                                .cache
                                .entry(m.id)
                                .or_insert_with(|| {
                                    let name = if m.sender.is_empty() {
                                        "System"
                                    } else {
                                        &m.sender
                                    };
                                    let label = match m.msg_type {
                                        LogMessageType::Ad => format!("{name}   ·   Ad"),
                                        LogMessageType::Action => format!("* {name}"),
                                        LogMessageType::Warn => format!("{name}   ·   Warning"),
                                        _ => name.to_owned(),
                                    };
                                    let time =
                                        m.time.with_timezone(&Local).format("%H:%M").to_string();
                                    Message::live(
                                        &m.sender,
                                        &label,
                                        &m.text,
                                        time,
                                        m.msg_type,
                                        m.is_highlight,
                                        m.is_own,
                                    )
                                })
                                .show(ui, Some((&mut self.media, &m.sender)));
                            if action != MessageAction::None {
                                pending_action = action;
                            }
                        }
                        if std::mem::take(&mut self.scroll) {
                            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                        }
                    });
                // Keep reading position anchored after prepending an older history page.
                if let Some((saved_key, old_h, old_y)) = self.preserve_scroll.take() {
                    if saved_key == key {
                        let delta = (out.content_size.y - old_h).max(0.0);
                        if delta > 0.0 {
                            out.state.offset.y = old_y + delta;
                            out.state.store(ui.ctx(), out.id);
                            ui.ctx().request_repaint();
                        }
                    }
                } else if self.scroll_settle > 0 {
                    self.scroll_settle -= 1;
                } else if !console {
                    let scrollable = out.content_size.y > out.inner_rect.height() + 8.0;
                    let pulling_down = ui
                        .input(|i| i.pointer.any_down() && i.pointer.delta().y > 4.0)
                        && out.state.offset.y <= 1.0;
                    if (scrollable && out.state.offset.y <= 48.0) || pulling_down {
                        load_older = true;
                        self.preserve_scroll =
                            Some((key.clone(), out.content_size.y, out.state.offset.y));
                    }
                }
            });
        });
        if load_older {
            if chat.load_older_messages() {
                ui.ctx().request_repaint();
            } else {
                self.preserve_scroll = None;
            }
        }
        match pending_action {
            MessageAction::None => {}
            MessageAction::Link(link) => self.handle_link(chat, link, ui.ctx()),
            MessageAction::Profile(name) => self.open_profile(chat, &name, ui.ctx()),
            MessageAction::CopyText(text) | MessageAction::CopyBbcode(text) => {
                (self.bg.copy_text)(&text);
                self.notice = "Copied.".into();
            }
        }
        prompt
    }
}
