mod comparison;
mod icons;
mod refresh;
use refresh::track_pull_to_refresh;
mod kinks;
mod mappings;
pub(super) use mappings::Mappings;
mod state;
mod tabs;
pub(super) mod viewer;

pub(super) use state::ProfileState;

use self::{
    icons::{
        back_arrow, draw_browser_icon, draw_friend_icon, draw_memo_icon, draw_message_icon,
        draw_star_icon, icon_tile,
    },
    state::{Entry, ProfileTab},
    tabs::{render_details, render_images, render_kinks_area},
    viewer::ImageViewer,
};
use super::{widgets, Live, Screen};
use crate::{
    bbcode_doc::{parse_document, render_document, DocAction, DocRenderCtx},
    chat::{MUTED, PANEL},
    input::{Field, Prompt},
    rich::{bold, paint_body, Body, Link, CORAL, SKY, TEXT},
};
use egui::{pos2, vec2, Color32, Frame, Rect, RichText, ScrollArea, Stroke, Ui};
use fchat_core::ChatSession;
use fchat_protocol::profile_url;

const PULL_REFRESH_THRESHOLD: f32 = 64.0;

impl Live {
    pub(super) fn open_profile(&mut self, chat: &ChatSession, name: &str, ctx: &egui::Context) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.screen != Screen::Profile || !self.profile.current.eq_ignore_ascii_case(trimmed) {
            self.push_nav(chat);
        }
        self.profile.current = trimmed.to_owned();
        self.profile.tab = ProfileTab::About;
        self.profile.kink_level = 0;
        self.profile.ast_cache = None;
        self.profile.viewer = None;
        self.profile.editing_memo = false;
        self.profile.pull_offset = 0.0;
        self.profile.pull_start = None;
        self.profile.notice.clear();
        self.profile.fetch(trimmed, false, ctx.clone());
        self.screen = Screen::Profile;
    }

    pub(super) fn profile_screen(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &mut fchat_storage::GeneralSettings,
    ) -> Option<Field> {
        // Full-screen in-app Image Visualiser overlay
        if let Some(viewer) = &mut self.profile.viewer {
            let (closed, open_url) = viewer.show(ui, &mut self.media);
            if let Some(url) = open_url {
                (self.bg.open_url)(&url);
            }
            if closed {
                self.profile.viewer = None;
                ui.ctx().request_repaint();
            }
            return None;
        }

        let name = self.profile.current.clone();
        let key = name.to_lowercase();
        let (status_text, is_friend, is_bookmarked) = chat
            .with_character(&name, |c| {
                (
                    c.status_text.clone(),
                    c.is_friend || c.is_character_friend,
                    c.is_bookmarked,
                )
            })
            .unwrap_or_default();

        // Single top bar matching Chat: [←]  [Avatar + Name]
        let (_, bar) = ui.allocate_space(vec2(ui.available_width(), 52.0));
        let left_rect =
            Rect::from_center_size(pos2(bar.left() + 22.0, bar.center().y), vec2(44.0, 44.0));
        if back_arrow(ui, left_rect, "profile-back") {
            if self.profile.dismiss_overlay() {
                return None;
            }
            let ctx = ui.ctx().clone();
            self.go_back(chat, &ctx);
            return None;
        }
        let side_pad = 54.0;
        let center_rect = Rect::from_min_max(
            pos2(bar.left() + side_pad, bar.top()),
            pos2(
                (bar.right() - side_pad).max(bar.left() + side_pad + 1.0),
                bar.bottom(),
            ),
        );
        let avatar_side = 34.0;
        let avatar_gap = 8.0;
        let mut name_job = egui::text::LayoutJob::simple_singleline(name.clone(), bold(18.0), TEXT);
        name_job.wrap.max_width = (center_rect.width() - avatar_side - avatar_gap).max(1.0);
        name_job.wrap.max_rows = 1;
        name_job.wrap.break_anywhere = true;
        let galley = ui.fonts(|f| f.layout_job(name_job));
        let group_w = avatar_side + avatar_gap + galley.size().x;
        let start_x = (center_rect.center().x - group_w * 0.5).max(center_rect.left());
        let avatar_rect = Rect::from_center_size(
            pos2(start_x + avatar_side * 0.5, bar.center().y),
            vec2(avatar_side, avatar_side),
        );
        super::avatar::header(ui, &mut self.media, avatar_rect, chat, &name);
        ui.painter().galley(
            pos2(
                avatar_rect.right() + avatar_gap,
                bar.center().y - galley.size().y * 0.5,
            ),
            galley,
            TEXT,
        );
        ui.painter().line_segment(
            [bar.left_bottom(), bar.right_bottom()],
            Stroke::new(1.0_f32, PANEL),
        );

        let is_self = name.eq_ignore_ascii_case(&chat.own_character);
        let (prevent_bookmarks, current_memo, custom_title, loading) =
            match self.profile.entries.get(&key) {
                Some(Entry::Loaded(p)) => (
                    p.prevent_bookmarks,
                    p.memo.clone(),
                    p.custom_title.clone(),
                    false,
                ),
                Some(Entry::Loading) => (false, None, String::new(), true),
                _ => (false, None, String::new(), false),
            };

        // Icon-only action bar: Message | Bookmark | Friend | Memo | Browser
        let mut open_pm = false;
        let mut toggle_bookmark = false;
        let mut send_friend = false;
        let show_bookmark = !is_self && (!prevent_bookmarks || is_bookmarked);
        let cols = if is_self {
            2
        } else if show_bookmark {
            5
        } else {
            4
        };
        ui.columns(cols, |c| {
            let mut idx = 0;
            if !is_self {
                let (r, clicked) = icon_tile(&mut c[idx], "act-pm", false, true);
                draw_message_icon(&c[idx], r.center(), SKY);
                open_pm = clicked;
                idx += 1;
            }
            if show_bookmark {
                let (r, clicked) = icon_tile(
                    &mut c[idx],
                    "act-bm",
                    is_bookmarked,
                    !self.profile.bookmark_busy,
                );
                draw_star_icon(
                    &c[idx],
                    r.center(),
                    is_bookmarked,
                    !self.profile.bookmark_busy,
                );
                toggle_bookmark = clicked;
                idx += 1;
            }
            if !is_self {
                let enabled = !self.profile.friend_busy && !is_friend;
                let (r, clicked) = icon_tile(&mut c[idx], "act-friend", is_friend, enabled);
                draw_friend_icon(&c[idx], r.center(), is_friend, !self.profile.friend_busy);
                send_friend = clicked;
                idx += 1;
            }
            {
                let (r, clicked) = icon_tile(
                    &mut c[idx],
                    "act-memo",
                    self.profile.editing_memo,
                    !self.profile.memo_busy,
                );
                draw_memo_icon(
                    &c[idx],
                    r.center(),
                    current_memo.is_some(),
                    !self.profile.memo_busy,
                );
                if clicked {
                    self.profile.editing_memo = !self.profile.editing_memo;
                    if self.profile.editing_memo {
                        self.profile.memo_draft = current_memo.clone().unwrap_or_default();
                    }
                }
                idx += 1;
            }
            {
                let (r, clicked) = icon_tile(&mut c[idx], "act-web", false, true);
                draw_browser_icon(&c[idx], r.center());
                if clicked {
                    (self.bg.open_url)(&profile_url(&name));
                }
            }
        });

        let mut clicked_link: Option<Link> = None;
        if !custom_title.is_empty() || !status_text.is_empty() {
            if !custom_title.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(&custom_title).size(13.0).color(MUTED))
                        .truncate(),
                );
            }
            if !status_text.is_empty() {
                let status_body = Body::parse_compact(&status_text);
                let (link, _) = paint_body(ui, &status_body, Some(&mut self.media), false);
                if link.is_some() {
                    clicked_link = link;
                }
            }
        }

        if !self.profile.notice.is_empty() {
            ui.colored_label(SKY, &self.profile.notice);
        }

        let mut prompt = None;
        if self.profile.editing_memo {
            prompt = Some(Prompt::Memo(self.profile.memo_draft.clone()).place(ui));
        } else if let Some(memo) = &current_memo {
            Frame::new()
                .fill(Color32::from_rgb(30, 50, 82))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.colored_label(TEXT, memo);
                });
        }

        let active_tab = self.profile.tab;
        ui.columns(4, |cols| {
            for (col, (label, tab)) in cols.iter_mut().zip([
                ("About", ProfileTab::About),
                ("Details", ProfileTab::Details),
                ("Kinks", ProfileTab::Kinks),
                ("Images", ProfileTab::Images),
            ]) {
                if widgets::tab(col, label, active_tab == tab) {
                    self.profile.tab = tab;
                }
            }
        });

        // Pull-to-refresh indicator
        if self.profile.pull_offset > 12.0 || loading {
            let text = if loading {
                "Refreshing profile…"
            } else if self.profile.pull_offset >= PULL_REFRESH_THRESHOLD {
                "Release to refresh"
            } else {
                "Pull down to refresh"
            };
            ui.horizontal(|ui| {
                if loading {
                    ui.spinner();
                }
                ui.colored_label(SKY, text);
            });
        }

        let mut doc_action: Option<DocAction> = None;
        let mut new_viewer: Option<ImageViewer> = None;
        self.profile.label_notice(ui);
        let mappings = self.profile.mappings.clone();
        let viewer = &chat.own_character;
        let other = !name.eq_ignore_ascii_case(viewer)
            && !matches!(self.profile.entries.get(&key), Some(Entry::Loaded(p)) if p.is_self);
        let mut preferences = self
            .profile
            .pending_settings
            .clone()
            .unwrap_or_else(|| settings.matching.clone());
        let before = preferences.clone();
        let retry_settings = self.profile.pending_settings.is_some()
            && crate::client::button(ui, "Matching preferences not saved · Retry");
        if other && matches!(self.profile.tab, ProfileTab::About | ProfileTab::Kinks) {
            if preferences.enabled && self.profile.pair.is_none() {
                match self.profile.entries.get(&viewer.to_lowercase()) {
                    Some(Entry::Error(_)) => {
                        if crate::client::button(ui, format!("Could not load {viewer} · Retry")) {
                            self.profile.fetch(viewer, true, ui.ctx().clone());
                        }
                    }
                    Some(Entry::Loading) => {
                        ui.colored_label(MUTED, format!("Loading {viewer} for comparison…"));
                    }
                    _ => {}
                }
            }
        }
        if matches!(self.profile.entries.get(&key), Some(Entry::Error(_)))
            && crate::client::button(ui, "Retry profile")
        {
            self.profile.fetch(&name, true, ui.ctx().clone());
        }
        let body_area = ui.available_rect_before_wrap();

        let refresh = if self.profile.tab == ProfileTab::Kinks {
            match self.profile.entries.get(&key) {
                None | Some(Entry::Loading) => {
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.colored_label(TEXT, "Loading profile…");
                    });
                }
                Some(Entry::Error(err)) => {
                    ui.add_space(12.0);
                    ui.colored_label(CORAL, format!("Could not load profile: {err}"));
                }
                Some(Entry::Loaded(profile)) => {
                    let pair = self
                        .profile
                        .pair
                        .as_ref()
                        .filter(|_| other && preferences.enabled);
                    if pair.is_some() {
                        ui.visuals_mut().override_text_color = Some(TEXT);
                        ui.checkbox(&mut self.profile.compare, format!("Compare with {viewer}"));
                        if self.profile.compare {
                            ui.colored_label(
                                MUTED,
                                "Green · mutual favorite    Red · disagreement",
                            );
                        }
                    }
                    render_kinks_area(
                        ui,
                        profile,
                        mappings.as_deref(),
                        pair.filter(|_| self.profile.compare)
                            .map(|p| (&p.mine, preferences.complementary)),
                        &mut self.profile.kink_level,
                        &mut self.profile.kink_swipe_start,
                        &key,
                    );
                }
            }
            track_pull_to_refresh(
                ui,
                body_area,
                true,
                &mut self.profile.pull_start,
                &mut self.profile.pull_offset,
            )
        } else {
            let scroll_out = ScrollArea::vertical()
                .id_salt(("profile-body", &key, self.profile.tab as u8))
                .min_scrolled_height(1.0)
                .auto_shrink([false, false])
                .show(ui, |ui| match self.profile.entries.get(&key) {
                    None | Some(Entry::Loading) => {
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.colored_label(TEXT, "Loading profile…");
                        });
                    }
                    Some(Entry::Error(err)) => {
                        ui.add_space(12.0);
                        ui.colored_label(CORAL, format!("Could not load profile: {err}"));
                    }
                    Some(Entry::Loaded(profile)) => match self.profile.tab {
                        ProfileTab::About => {
                            if other {
                                comparison::about(
                                    ui,
                                    viewer,
                                    self.profile.pair.as_ref(),
                                    &mut preferences,
                                );
                            }
                            if profile.description.trim().is_empty() {
                                ui.colored_label(MUTED, "No description.");
                            } else {
                                let needs_parse = self
                                    .profile
                                    .ast_cache
                                    .as_ref()
                                    .is_none_or(|(k, _)| k != &key);
                                if needs_parse {
                                    self.profile.ast_cache =
                                        Some((key.clone(), parse_document(&profile.description)));
                                }
                                if let Some((_, nodes)) = &self.profile.ast_cache {
                                    let mut rctx = DocRenderCtx {
                                        chat,
                                        scope: &key,
                                        inlines: &profile.inlines,
                                        revealed: &mut self.profile.revealed,
                                        media: &mut self.media,
                                    };
                                    doc_action = render_document(ui, nodes, &mut rctx);
                                }
                            }
                        }
                        ProfileTab::Details => render_details(ui, profile, mappings.as_deref()),
                        ProfileTab::Images => {
                            new_viewer = render_images(ui, profile, &mut self.media);
                        }
                        ProfileTab::Kinks => {}
                    },
                });
            track_pull_to_refresh(
                ui,
                body_area,
                scroll_out.state.offset.y <= 1.0,
                &mut self.profile.pull_start,
                &mut self.profile.pull_offset,
            )
        };

        if let Some(viewer) = new_viewer {
            self.profile.viewer = Some(viewer);
            ui.ctx().request_repaint();
        }
        if let Some(action) = doc_action {
            match action {
                DocAction::Link(link) => clicked_link = Some(link),
                DocAction::OpenImage { url, caption } => {
                    self.profile.viewer = Some(ImageViewer::single(url, caption));
                    ui.ctx().request_repaint();
                }
            }
        }
        if open_pm {
            let pm_key = chat.ensure_private_conversation(&name);
            self.select(chat, &pm_key);
            return None;
        }
        if toggle_bookmark {
            self.profile
                .toggle_bookmark(&name, !is_bookmarked, ui.ctx().clone());
        }
        if send_friend {
            let own = chat.own_character.clone();
            self.profile
                .send_friend_request(&own, &name, ui.ctx().clone());
        }
        if preferences != before || retry_settings {
            let saved = self
                .library
                .edit(settings, |s| s.matching = preferences.clone());
            self.profile.pending_settings = (!saved).then_some(preferences);
        }
        if refresh {
            self.profile.fetch(&name, true, ui.ctx().clone());
        }
        if let Some(link) = clicked_link {
            self.handle_link(chat, link, ui.ctx());
        }
        prompt
    }
}
