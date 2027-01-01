use super::{widgets::*, *};
use crate::{
    chat::{MUTED, PANEL},
    rich::{bold, SKY, TEXT},
};
use egui::{pos2, vec2, Align2, Rect, RichText, ScrollArea, Stroke};
use fchat_protocol::Status;

#[derive(Clone, Copy, Default, PartialEq, Hash)]
pub(super) enum Group {
    #[default]
    Account,
    Character,
    Bookmarks,
}

fn matches(query: &str, text: &str) -> bool {
    query.is_empty() || text.to_lowercase().contains(query)
}

fn people<'a>(chat: &'a ChatSession, group: Group, query: &str) -> Vec<(&'a str, Status)> {
    let names = match group {
        Group::Account => &chat.friend_list,
        Group::Character => &chat.character_friend_list,
        Group::Bookmarks => &chat.bookmark_list,
    };
    let chars = chat.characters_read();
    let mut rows: Vec<_> = names
        .iter()
        .filter(|n| matches(query, n))
        .map(|name| {
            let status = chars
                .get(&name.to_lowercase())
                .map(|c| c.status)
                .unwrap_or_default();
            (name.as_str(), status)
        })
        .collect();
    drop(chars);
    rows.sort_by_cached_key(|(name, status)| (status.sort_rank(), name.to_lowercase()));
    rows
}

impl Live {
    pub(super) fn friends(&mut self, ui: &mut egui::Ui, chat: &mut ChatSession) -> Option<Field> {
        let names = people(chat, self.group, &self.people_query);
        let online = names.iter().filter(|(_, s)| *s != Status::Offline).count();
        let counts = format!("{online} online   ·   {} total", names.len());
        if ui.available_height() > 240. {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Friends").font(bold(20.)).color(TEXT));
                ui.colored_label(
                    MUTED,
                    if self.new_pm && !self.notice.is_empty() {
                        &self.notice
                    } else {
                        &counts
                    },
                );
            });
        }
        ui.columns(2, |cols| {
            if tab(
                &mut cols[0],
                if self.new_pm { "Cancel" } else { "New PM" },
                self.new_pm,
            ) {
                self.new_pm = !self.new_pm;
                self.notice.clear();
            }
            if tab(&mut cols[1], "Search online", false) {
                self.push_nav(chat);
                self.new_pm = false;
                self.screen = Screen::Search;
            }
        });
        if self.screen == Screen::Search {
            return None;
        }
        let prompt = Some(
            if self.new_pm {
                Prompt::Private
            } else {
                Prompt::People(self.people_query.clone())
            }
            .place(ui),
        );
        let group = self.group;
        ui.columns(3, |cols| {
            for (col, (label, value)) in cols.iter_mut().zip([
                ("Account", Group::Account),
                ("Character", Group::Character),
                ("Bookmarks", Group::Bookmarks),
            ]) {
                if tab(col, label, group == value) {
                    self.group = value;
                }
            }
        });
        if names.is_empty() {
            ui.colored_label(
                MUTED,
                if !self.people_query.is_empty() {
                    "No matches in this list."
                } else if chat.status != ConnectionStatus::Connected {
                    "Connecting…"
                } else {
                    "No names in this list."
                },
            );
        }
        let mut partner = None;
        ScrollArea::vertical()
            .id_salt(("people", group, &self.people_query))
            .min_scrolled_height(1.0)
            .show_rows(ui, ROW, names.len(), |ui, range| {
                for &(name, status) in &names[range] {
                    let color = match status {
                        Status::Offline => MUTED,
                        Status::Looking | Status::Online | Status::Crown => MINT,
                        _ => SKY,
                    };
                    let initial = name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .to_string();
                    if row(
                        ui,
                        Some((&mut self.media, status)),
                        &initial,
                        name,
                        status.display_name(),
                        "PM",
                        color,
                    ) {
                        partner = Some(name.to_owned());
                    }
                }
            });
        if let Some(name) = partner {
            let key = chat.ensure_private_conversation(&name);
            self.select(chat, &key);
        }
        prompt
    }

    pub(super) fn directory(&mut self, ui: &mut egui::Ui, chat: &mut ChatSession) -> Option<Field> {
        let connected = chat.status == ConnectionStatus::Connected;
        let sub = if self.pending.is_some() {
            "Joining…"
        } else if !self.notice.is_empty() {
            &self.notice
        } else if !connected {
            "Waiting for connection…"
        } else {
            ""
        };
        let (_, bar) = ui.allocate_space(vec2(ui.available_width(), 50.0));
        let back_rect =
            Rect::from_center_size(pos2(bar.left() + 22.0, bar.center().y), vec2(44.0, 44.0));
        let back_resp = ui.interact(back_rect, ui.id().with("dir-back"), egui::Sense::click());
        let p = ui.painter();
        p.rect_filled(back_rect, 12, PANEL);
        let c = back_rect.center();
        let s = Stroke::new(2.2_f32, SKY);
        p.line_segment([c + vec2(7.0, 0.0), c + vec2(-6.0, 0.0)], s);
        p.line_segment([c + vec2(-6.0, 0.0), c + vec2(0.5, -6.5)], s);
        p.line_segment([c + vec2(-6.0, 0.0), c + vec2(0.5, 6.5)], s);
        p.text(
            bar.center(),
            Align2::CENTER_CENTER,
            "Channels",
            bold(19.0),
            TEXT,
        );
        let refresh_rect =
            Rect::from_center_size(pos2(bar.right() - 42.0, bar.center().y), vec2(84.0, 44.0));
        let refresh = ui
            .put(
                refresh_rect,
                egui::Button::new(RichText::new("Refresh").font(bold(14.0)).color(SKY))
                    .corner_radius(12)
                    .fill(PANEL),
            )
            .clicked();
        if back_resp.clicked() {
            self.notice.clear();
            let ctx = ui.ctx().clone();
            self.go_back(chat, &ctx);
            return None;
        }
        if !sub.is_empty() {
            ui.colored_label(MUTED, sub);
        }
        if connected && (refresh || self.refreshed.elapsed() >= Duration::from_secs(60)) {
            chat.send_protocol(ClientCommand::Cha);
            chat.send_protocol(ClientCommand::Ors);
            self.refreshed = Instant::now();
        }
        let prompt = Some(Prompt::Filter(self.query.clone()).place(ui));
        let official: Vec<_> = chat
            .official_channels
            .iter()
            .filter(|c| matches(&self.query, &c.name))
            .collect();
        let rooms: Vec<_> = chat
            .open_rooms
            .iter()
            .filter(|c| matches(&self.query, &c.title) || matches(&self.query, &c.id))
            .collect();
        ui.columns(2, |cols| {
            if tab(
                &mut cols[0],
                &format!("Official ({})", official.len()),
                self.screen == Screen::Channels,
            ) {
                self.screen = Screen::Channels;
            }
            if tab(
                &mut cols[1],
                &format!("Open rooms ({})", rooms.len()),
                self.screen == Screen::Rooms,
            ) {
                self.screen = Screen::Rooms;
            }
        });
        let private = self.screen == Screen::Rooms;
        let count = if private { rooms.len() } else { official.len() };
        if count == 0 {
            ui.colored_label(
                MUTED,
                if self.query.is_empty() {
                    "Waiting for channels…"
                } else {
                    "No matches in this list."
                },
            );
        }
        let mut join = None;
        ScrollArea::vertical()
            .id_salt(("directory", private, &self.query))
            .min_scrolled_height(1.0)
            .show_rows(ui, ROW, count, |ui, range| {
                for i in range {
                    let (id, name, count, kind) = if private {
                        let c = rooms[i];
                        (&c.id, &c.title, c.characters, "Open room")
                    } else {
                        let c = official[i];
                        (
                            &c.name,
                            &c.name,
                            c.characters,
                            match c.mode {
                                fchat_protocol::ChannelMode::Ads => "Ads only",
                                fchat_protocol::ChannelMode::Chat => "Chat",
                                fchat_protocol::ChannelMode::Both => "Chat & ads",
                            },
                        )
                    };
                    let key = channel_conv_key(id);
                    let joined = chat.conversation(&key).is_some();
                    let action = if joined {
                        "Open"
                    } else if self.pending.as_ref().is_some_and(|p| p.0 == key) {
                        "Joining…"
                    } else {
                        "Join"
                    };
                    let detail = format!("{count} online   ·   {kind}");
                    if row(
                        ui,
                        None,
                        "#",
                        name,
                        &detail,
                        action,
                        if joined { MINT } else { SKY },
                    ) && (joined || (connected && self.pending.is_none()))
                    {
                        join = Some(id.clone());
                    }
                }
            });
        if let Some(id) = join {
            self.join(chat, id);
        }
        prompt
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn friends_follow_desktop_presence_and_source_lists() {
        let dir = tempfile::tempdir().unwrap();
        let live = Live::new(dir.path(), "acct".into(), String::new(), "Alice".into());
        let mut s = live.session.lock().unwrap();
        let chat = &mut s.chat;
        chat.friend_list = vec!["Ari".into(), "Zari".into()];
        chat.set_character_friend("Ari", true);
        chat.bookmark_list = vec!["Darien".into()];
        chat.with_character_mut("Zari", |c| c.status = Status::Online);
        assert_eq!(
            people(chat, Group::Account, "ari"),
            [("Zari", Status::Online), ("Ari", Status::Offline)]
        );
        assert_eq!(
            people(chat, Group::Character, ""),
            [("Ari", Status::Offline)]
        );
        assert_eq!(
            people(chat, Group::Bookmarks, "ari"),
            [("Darien", Status::Offline)]
        );
    }
}
