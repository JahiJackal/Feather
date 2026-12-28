use crate::app::{FeatherApp, MemberSortMode, MAX_TABS};
use crate::bbcode::editor::Toolbar;
use crate::char_select::CharacterSelectState;
use crate::login_view::LoginForm;
use crate::uploader;
use crate::uploader::ImageUploadManager;
use fchat_core::ChatSession;
use fchat_protocol::{Gender, Status, DEFAULT_WS_URL};
use std::collections::HashSet;

use crate::modals::CharacterDialogs;

pub(super) enum TabMode {
    Login(LoginForm),
    CharacterSelect(CharacterSelectState),
    Connected(Box<ChatSession>),
}

pub(super) struct AppTab {
    pub(super) ui: ChatUi,
    // Active dialogs live in ModalStates alongside shared settings and backup jobs.
    // Inactive tabs retain their own drafts and receive their own asynchronous results.
    pub(super) parked: Option<Box<CharacterDialogs>>,
    pub(super) id: usize,
    pub(super) mode: TabMode,
}

impl AppTab {
    pub(super) fn title(&self) -> String {
        match &self.mode {
            TabMode::Login(_) => "New Tab".into(),
            TabMode::CharacterSelect(s) => format!("Select ({})", s.account),
            TabMode::Connected(sess) => sess.own_character.clone(),
        }
    }

    pub(super) fn connected_character(&self) -> Option<&str> {
        match &self.mode {
            TabMode::Connected(s) => Some(&s.own_character),
            _ => None,
        }
    }

    pub(super) fn unread_mentions(&self) -> usize {
        match &self.mode {
            TabMode::Connected(s) => s.total_unread_mentions(),
            _ => 0,
        }
    }

    pub(super) fn character_tab_alerts(&self) -> usize {
        match &self.mode {
            TabMode::Connected(s) => s.character_tab_alerts(),
            _ => 0,
        }
    }

    pub(super) fn has_unread(&self) -> bool {
        match &self.mode {
            TabMode::Connected(s) => s.has_any_unread(),
            _ => false,
        }
    }
}

pub(super) struct ChatUi {
    pub(super) uploader: ImageUploadManager,
    pub(super) show_bbcode_toolbar: bool,
    pub(super) chat_toolbar: Toolbar,
    pub(super) show_find_bar: bool,
    pub(super) find_query: String,
    pub(super) right_tab: usize, // 0=Friends, 1=Members/AllFriends
    pub(super) last_right_sidebar_conv: Option<String>,
    pub(super) member_filter: String,
    pub(super) member_sort: MemberSortMode,
    pub(super) member_filter_statuses: HashSet<Status>,
    pub(super) member_filter_genders: HashSet<Gender>,
    pub(super) show_member_filter_panel: bool,
    pub(super) new_group_name: String,
    pub(super) show_new_group_input: bool,
    pub(super) new_pm_group_name: String,
    pub(super) show_new_pm_group_input: bool,
    pub(super) expanded_ads: HashSet<u64>,
    pub(super) revealed_spoilers: HashSet<String>,
    pub(super) collapsed_embeds: HashSet<String>,
}

impl Default for ChatUi {
    fn default() -> Self {
        Self {
            uploader: ImageUploadManager::new(),
            show_bbcode_toolbar: true,
            chat_toolbar: Toolbar::chat(),
            show_find_bar: false,
            find_query: String::new(),
            right_tab: 0,
            last_right_sidebar_conv: None,
            member_filter: String::new(),
            member_sort: MemberSortMode::Normal,
            member_filter_statuses: HashSet::new(),
            member_filter_genders: HashSet::new(),
            show_member_filter_panel: false,
            new_group_name: String::new(),
            show_new_group_input: false,
            new_pm_group_name: String::new(),
            show_new_pm_group_input: false,
            expanded_ads: HashSet::new(),
            revealed_spoilers: HashSet::new(),
            collapsed_embeds: HashSet::new(),
        }
    }
}

impl FeatherApp {
    pub(super) fn all_dialogs_mut(&mut self) -> impl Iterator<Item = &mut CharacterDialogs> {
        std::iter::once(&mut self.modals.character).chain(
            self.tabs
                .iter_mut()
                .filter_map(|tab| tab.parked.as_deref_mut()),
        )
    }

    pub(super) fn invalidate_log_views(&mut self) {
        for dialogs in self.all_dialogs_mut() {
            dialogs.log_loaded_key.clear();
        }
    }

    pub(super) fn apply_synced_pins(&mut self, pins: &fchat_storage::sync_pins::PinsSnapshot) {
        if self.general.pinned_characters != pins.pinned_characters
            || self.general.pinned_eicons != pins.pinned_eicons
            || self.general.eicon_mosaics != pins.eicon_mosaics
            || self.general.eicon_categories != pins.eicon_categories
            || self.general.vanished_users != pins.vanished_users
            || self.general.character_prefixes != pins.character_prefixes
            || self.general.highlight_words != pins.highlight_words
            || self.general.highlight_users != pins.highlight_users
            || self.general.disallowed_tags != pins.disallowed_tags
            || self.general.custom_themes != pins.custom_themes
            || self.general.saved_visualiser_characters != pins.saved_visualiser_characters
            || self.general.custom_dictionary != pins.custom_dictionary
            || self.general.search_history != pins.search_history
        {
            let active_theme_name = self.general.custom_theme().map(|t| t.name.clone());
            self.general.pinned_characters = pins.pinned_characters.clone();
            self.general.pinned_eicons = pins.pinned_eicons.clone();
            self.general.eicon_mosaics = pins.eicon_mosaics.clone();
            self.general.eicon_categories = pins.eicon_categories.clone();
            self.general.vanished_users = pins.vanished_users.clone();
            self.general.character_prefixes = pins.character_prefixes.clone();
            self.general.highlight_words = pins.highlight_words.clone();
            self.general.highlight_users = pins.highlight_users.clone();
            self.general.disallowed_tags = pins.disallowed_tags.clone();
            self.general.custom_themes = pins.custom_themes.clone();
            if let Some(name) = active_theme_name {
                self.general.active_custom_theme = self
                    .general
                    .custom_themes
                    .iter()
                    .position(|t| t.name.eq_ignore_ascii_case(&name));
            }
            self.general.saved_visualiser_characters = pins.saved_visualiser_characters.clone();
            self.general.custom_dictionary = pins.custom_dictionary.clone();
            self.general.search_history = pins.search_history.clone();
        }
        for tab in &mut self.tabs {
            if let TabMode::Connected(sess) = &mut tab.mode {
                let updated = pins.for_character(&sess.own_character);
                let updated_modes: std::collections::HashMap<_, _> =
                    updated.channel_modes.clone().into_iter().collect();
                let updated_conv: std::collections::HashMap<_, _> =
                    updated.conversation_settings.clone().into_iter().collect();
                if sess.char_settings.pinned_channels != updated.pinned_channels
                    || sess.char_settings.pinned_private != updated.pinned_private
                    || sess.char_settings.favorite_eicons != updated.favorite_eicons
                    || sess.char_settings.channel_order != updated.channel_order
                    || sess.char_settings.private_order != updated.private_order
                    || sess.char_settings.channel_groups != updated.channel_groups
                    || sess.char_settings.pm_groups != updated.pm_groups
                    || sess.char_settings.status_pins != updated.status_pins
                    || sess.char_settings.status_history != updated.status_history
                    || sess.char_settings.ads != updated.ads
                    || sess.char_settings.hidden_users != updated.hidden_users
                    || sess.char_settings.highlight_words != updated.highlight_words
                    || sess.char_settings.highlight_users != updated.highlight_users
                    || sess.char_settings.channel_modes != updated_modes
                    || sess.char_settings.conversation_settings != updated_conv
                    || sess.char_settings.recent_eicons != updated.recent_eicons
                    || sess.char_settings.eicon_usage != updated.eicon_usage
                {
                    sess.char_settings.pinned_channels = updated.pinned_channels.clone();
                    sess.char_settings.pinned_private = updated.pinned_private.clone();
                    sess.char_settings.favorite_eicons = updated.favorite_eicons.clone();
                    sess.char_settings.channel_order = updated.channel_order;
                    sess.char_settings.private_order = updated.private_order;
                    sess.char_settings.channel_groups = updated.channel_groups;
                    sess.char_settings.pm_groups = updated.pm_groups;
                    sess.char_settings.status_pins = updated.status_pins;
                    sess.char_settings.status_history = updated.status_history;
                    sess.char_settings.ads = updated.ads;
                    sess.char_settings.hidden_users = updated.hidden_users;
                    sess.char_settings.highlight_words = updated.highlight_words;
                    sess.char_settings.highlight_users = updated.highlight_users;
                    sess.char_settings.channel_modes = updated_modes;
                    sess.char_settings.conversation_settings = updated_conv;
                    sess.char_settings.recent_eicons = updated.recent_eicons;
                    sess.char_settings.eicon_usage = updated.eicon_usage;
                    for partner in &updated.pinned_private {
                        sess.ensure_private_conversation(partner);
                    }
                    sess.save_char_settings();
                }
                sess.reload_drafts();
            }
        }
    }

    fn reset_tab_focus(&mut self) {
        self.feed_cache = Default::default();
        self.ime_preedit_active = false;
        self.egui_ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
            m.close_popup();
        });
        crate::bbcode_select::clear_selection(&self.egui_ctx);
        crate::sidebar_list::cancel_drag(&self.egui_ctx);
    }

    pub(super) fn select_tab(&mut self, idx: usize) {
        if idx == self.active_tab_idx {
            return;
        }
        self.reset_tab_focus();
        AppTab::activate(
            &mut self.tabs,
            &mut self.active_tab_idx,
            idx,
            &mut self.modals.character,
        );
    }

    pub(super) fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.spawn_new_tab();
        } else if idx == self.active_tab_idx {
            self.select_tab(if idx + 1 < self.tabs.len() {
                idx + 1
            } else {
                idx - 1
            });
        }
        if let TabMode::Connected(mut sess) = self.tabs.remove(idx).mode {
            sess.disconnect();
        }
        if idx < self.active_tab_idx {
            self.active_tab_idx -= 1;
        }
    }

    pub(super) fn spawn_new_tab(&mut self) {
        if self.tabs.len() >= MAX_TABS {
            return;
        }
        let pw = if self.general.save_login && !self.general.account.is_empty() {
            self.settings_store
                .load_password(&self.general.account)
                .unwrap_or_default()
        } else {
            String::new()
        };
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(AppTab {
            ui: ChatUi::default(),
            parked: None,
            id,
            mode: TabMode::Login(LoginForm {
                account: self.general.account.clone(),
                password: pw,
                host: if self.general.host.is_empty() {
                    DEFAULT_WS_URL.to_string()
                } else {
                    self.general.host.clone()
                },
                save_login: self.general.save_login,
                auto_login: self.general.auto_login,
                logging_in: false,
                error: None,
            }),
        });
        self.select_tab(self.tabs.len() - 1);
    }

    pub(super) fn logout_active_tab(&mut self) {
        self.reset_tab_focus();
        let tab = &mut self.tabs[self.active_tab_idx];
        tab.id = self.next_tab_id;
        tab.ui = ChatUi::default();
        self.next_tab_id += 1;
        self.modals.character = CharacterDialogs {
            tab_id: tab.id,
            ..Default::default()
        };
        if let TabMode::Connected(mut sess) = std::mem::replace(
            &mut tab.mode,
            TabMode::Login(LoginForm {
                account: self.general.account.clone(),
                password: self
                    .settings_store
                    .load_password(&self.general.account)
                    .unwrap_or_default(),
                host: self.general.host.clone(),
                save_login: self.general.save_login,
                auto_login: self.general.auto_login,
                logging_in: false,
                error: None,
            }),
        ) {
            sess.disconnect();
        }
    }
}

impl AppTab {
    fn activate(tabs: &mut [Self], active: &mut usize, idx: usize, dialogs: &mut CharacterDialogs) {
        debug_assert_eq!(dialogs.tab_id, tabs[*active].id);
        let tab = &mut tabs[idx];
        let next = tab
            .parked
            .take()
            .map(|d| *d)
            .unwrap_or_else(|| CharacterDialogs {
                tab_id: tab.id,
                ..Default::default()
            });
        tabs[*active].parked = Some(Box::new(std::mem::replace(dialogs, next)));
        *active = idx;
    }

    pub(super) fn dialogs_for<'a>(
        tabs: &'a mut [Self],
        active: &'a mut CharacterDialogs,
        id: usize,
    ) -> Option<&'a mut CharacterDialogs> {
        if active.tab_id == id {
            return Some(active);
        }
        tabs.iter_mut()
            .find(|tab| tab.id == id)?
            .parked
            .as_deref_mut()
    }

    /// File selection and reading can outlive both the tab and its conversation.
    pub(super) fn upload_target<'a>(
        tabs: &'a mut [Self],
        id: usize,
        key: &str,
    ) -> Option<&'a mut Self> {
        let tab = tabs.iter_mut().find(|t| t.id == id)?;
        let TabMode::Connected(session) = &tab.mode else {
            return None;
        };
        session.conversation(key)?;
        Some(tab)
    }

    pub(super) fn poll_uploads(&mut self) {
        for done in self.ui.uploader.poll() {
            self.insert_upload(done);
        }
    }

    fn insert_upload(&mut self, done: uploader::CompletedUpload) {
        let TabMode::Connected(sess) = &mut self.mode else {
            return;
        };
        let Some(conv) = sess.conversation_mut(&done.target_conv_key) else {
            return;
        };
        let buf = conv.entered_text_mut();
        if !buf.is_empty() && !buf.ends_with(char::is_whitespace) {
            buf.push(' ');
        }
        if done.wrap_in_url_tag {
            let label = if done.is_video { "Video" } else { "Image" };
            buf.push_str(&format!("[url={}]{label}[/url]", done.url));
        } else {
            buf.push_str(&done.url);
        }
    }
}

#[cfg(test)]
mod tests;
