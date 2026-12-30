use super::{channel, widgets, Field, Live, Prompt, SKY};
use crate::{
    chat::MUTED,
    live::status::{short_status, status_color},
};
use egui::{Context, Pos2, Rect, ScrollArea, Ui};
use fchat_core::ChatSession;
use fchat_protocol::{ChannelRank, Status};
use fchat_storage::GeneralSettings;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Drawer {
    pub(super) fraction: f32,
    pub(super) query: String,
    open: bool,
    start: Option<Pos2>,
    dragging: bool,
    names: Vec<String>,
    refreshed: Option<Instant>,
}

impl Drawer {
    pub(super) fn open(&mut self, ctx: &Context) {
        self.open = true;
        ctx.request_repaint();
    }

    pub(super) fn close(&mut self, ctx: &Context) {
        self.open = false;
        self.start = None;
        self.dragging = false;
        self.query.clear();
        ctx.request_repaint();
    }

    pub(super) fn visible(&self) -> bool {
        self.open || self.fraction > 0. || self.dragging
    }

    pub(super) fn update(&mut self, ui: &Ui, area: Rect, width: f32) {
        let (pressed, down, pos, dt) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.interact_pos(),
                i.stable_dt,
            )
        });
        if pressed {
            self.start = pos.filter(|p| area.contains(*p));
            self.dragging = false;
        }
        if let (Some(start), Some(pos)) = (self.start, pos) {
            let delta = pos - start;
            let travel = if self.open { delta.x } else { -delta.x };
            if !self.dragging && delta.length() >= 10. {
                // Lock the axis once so reading a long chat or list never pulls it sideways.
                if travel > delta.y.abs() * 1.4 {
                    self.dragging = true;
                } else {
                    self.start = None;
                }
            }
            if self.dragging {
                let distance = (travel / width.max(1.)).clamp(0., 1.);
                self.fraction = if self.open { 1. - distance } else { distance };
                if !down && travel >= (0.25 * width).min(72.) {
                    if self.open {
                        self.close(ui.ctx());
                    } else {
                        self.open(ui.ctx());
                    }
                }
            }
        }
        if !down {
            self.start = None;
            self.dragging = false;
        }
        if !self.dragging {
            let target = if self.open { 1. } else { 0. };
            if self.fraction != target {
                let step = (dt * 6.).clamp(0.02, 1.);
                self.fraction = if self.open {
                    (self.fraction + step).min(1.)
                } else {
                    (self.fraction - step).max(0.)
                };
                ui.ctx().request_repaint();
            }
        }
    }
}

impl Live {
    pub(super) fn members(
        &mut self,
        ui: &mut Ui,
        chat: &ChatSession,
        settings: &GeneralSettings,
    ) -> Option<Field> {
        let drawer = &mut self.tools.drawer;
        let room = channel(chat);
        if widgets::title(ui, "Members", &chat.active_conversation().name, "Close") {
            drawer.close(ui.ctx());
            return None;
        }
        let Some(room) = room else {
            ui.colored_label(MUTED, "Waiting for channel membership…");
            return None;
        };
        let field = Prompt::Members {
            key: self.tools.key.clone(),
            query: drawer.query.clone(),
        }
        .place(ui);
        // The desktop ordering also depends on roles and relationships. Refresh
        // periodically for changes that leave the member count unchanged.
        if drawer.names.len() != room.members.len()
            || drawer
                .refreshed
                .is_none_or(|time| time.elapsed() >= Duration::from_secs(1))
        {
            drawer.names = room.sorted_member_names(&chat.characters_read());
            drawer.refreshed = Some(Instant::now());
        }
        let query = drawer.query.trim().to_lowercase();
        let names: Vec<_> = drawer
            .names
            .iter()
            .filter(|name| {
                !settings.is_vanished(name)
                    && (query.is_empty() || name.to_lowercase().contains(&query))
            })
            .collect();
        ui.colored_label(
            MUTED,
            match names.len() {
                0 if !query.is_empty() => "No matching members".into(),
                1 => "1 member".into(),
                count => format!("{count} members"),
            },
        );
        let mut profile = None;
        ScrollArea::vertical()
            .min_scrolled_height(1.)
            .id_salt(("member-list", &query))
            .show_rows(ui, widgets::ROW, names.len(), |ui, range| {
                for name in &names[range] {
                    let (status, role) = chat
                        .with_character(name, |c| {
                            let role = if c.is_chat_op {
                                "Chat op"
                            } else if c.is_friend {
                                "Friend"
                            } else if c.is_bookmarked {
                                "Bookmark"
                            } else {
                                ""
                            };
                            (c.status, role)
                        })
                        .unwrap_or((Status::Offline, ""));
                    let detail = if role.is_empty() {
                        short_status(status).to_owned()
                    } else {
                        format!("{} · {role}", short_status(status))
                    };
                    let rank = match room.members.get(name.as_str()).map(|member| member.rank) {
                        Some(ChannelRank::Owner) => "Owner",
                        Some(ChannelRank::Op) => "Op",
                        _ => "",
                    };
                    let initial = name
                        .chars()
                        .next()
                        .unwrap_or('?')
                        .to_uppercase()
                        .to_string();
                    if widgets::row(
                        ui,
                        Some((&mut self.media, status)),
                        &initial,
                        name,
                        &detail,
                        rank,
                        if rank.is_empty() {
                            status_color(status)
                        } else {
                            SKY
                        },
                    ) {
                        profile = Some((*name).clone());
                    }
                }
            });
        if let Some(name) = profile {
            self.open_profile(chat, &name, ui.ctx());
            return None;
        }
        (drawer.open && !drawer.dragging && drawer.fraction == 1.).then_some(field)
    }
}
