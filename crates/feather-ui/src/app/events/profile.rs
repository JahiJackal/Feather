use crate::app::events::BgResult;
use crate::app::tabs::AppTab;
use crate::app::FeatherApp;
use crate::modals::ActiveModal;
use fchat_protocol::{
    extract_custom_name_color, extract_safe_custom_portrait_url, CharacterProfile,
};

impl FeatherApp {
    pub(in crate::app) fn fetch_profile(&mut self, name: String) {
        let low = name.to_lowercase();
        if self.loading_profiles.contains(&low) {
            return;
        }
        let creds = self.active_credentials();
        let Some((account, password)) = creds else {
            return;
        };
        self.loading_profiles.insert(low);
        let api = self.api.clone();
        self.spawn_result(async move {
            match api.get_character_profile(&account, &password, &name).await {
                Ok(prof) => BgResult::ProfileOk(prof),
                Err(e) => BgResult::ProfileErr {
                    name,
                    error: e.to_string(),
                },
            }
        });
    }

    pub(super) fn fetch_memo(&mut self, name: String) {
        let low = name.to_lowercase();
        if self.loading_memos.contains(&low) {
            return;
        }
        let Some((account, password)) = self.active_credentials() else {
            return;
        };
        self.loading_memos.insert(low);
        let tab_id = self.tabs[self.active_tab_idx].id;
        let api = self.api.clone();
        self.spawn_result(async move {
            match api.get_memo(&account, &password, &name).await {
                Ok((target_id, note)) => BgResult::MemoOk {
                    tab_id,
                    name,
                    target_id,
                    note,
                },
                Err(e) => BgResult::MemoErr {
                    tab_id,
                    name,
                    error: e.to_string(),
                },
            }
        });
    }

    pub(super) fn open_profile_modal(&mut self, name: String) {
        if self.modals.profile_history.is_empty()
            || self
                .modals
                .profile_history
                .get(self.modals.profile_history_idx)
                != Some(&name)
        {
            if self.modals.profile_history_idx + 1 < self.modals.profile_history.len() {
                self.modals
                    .character
                    .profile_history
                    .truncate(self.modals.character.profile_history_idx + 1);
            }
            self.modals.profile_history.push(name.clone());
            if self.modals.profile_history.len() > 30 {
                self.modals.profile_history.remove(0);
            }
            self.modals.profile_history_idx = self.modals.profile_history.len().saturating_sub(1);
        }
        self.modals.profile_target = name.clone();
        self.modals.profile_tab = 0;
        if self.modals.active == ActiveModal::CharacterSearch {
            self.modals.return_to_modal = Some(ActiveModal::CharacterSearch);
        } else if self.modals.active != ActiveModal::ProfileViewer
            && self.modals.active != ActiveModal::UserMenu
        {
            self.modals.return_to_modal = None;
        }
        self.modals.active = ActiveModal::ProfileViewer;
        if !self.profiles.contains_key(&name.to_lowercase()) {
            self.fetch_profile(name);
        }
    }

    pub(super) fn profile_ok(&mut self, prof: CharacterProfile) {
        let low = prof.name.to_lowercase();
        self.loading_profiles.remove(&low);
        let portrait = extract_safe_custom_portrait_url(&prof.description);
        self.images.set_portrait_override(&prof.name, portrait);
        let custom_color = extract_custom_name_color(&prof.description);
        self.images
            .set_name_color_override(&prof.name, custom_color);
        if prof.id > 0 {
            self.memos.insert(
                low.clone(),
                (prof.id, prof.memo.clone().unwrap_or_default()),
            );
        }
        self.profiles.insert(low, prof);
    }

    pub(super) fn profile_err(&mut self, name: String, error: String) {
        tracing::warn!("Failed to load profile for {name}: {error}");
        self.loading_profiles.remove(&name.to_lowercase());
    }

    pub(super) fn guestbook_loaded(
        &mut self,
        tab_id: usize,
        character_id: u64,
        page: u32,
        result: Result<fchat_protocol::GuestbookPage, String>,
    ) {
        let Some(dialogs) = AppTab::dialogs_for(&mut self.tabs, &mut self.modals.character, tab_id)
        else {
            return;
        };
        if dialogs.profile_guestbook.character_id == character_id
            && dialogs.profile_guestbook.page == page
        {
            dialogs.profile_guestbook.loading = false;
            match result {
                Ok(gb) => {
                    dialogs.profile_guestbook.loaded_for = Some((character_id, page));
                    dialogs.profile_guestbook.data = Some(gb);
                    dialogs.profile_guestbook.error = None;
                }
                Err(err) => {
                    dialogs.profile_guestbook.error = Some(err);
                }
            }
        }
    }

    pub(super) fn memo_ok(&mut self, tab_id: usize, name: String, target_id: u64, note: String) {
        let low = name.to_lowercase();
        self.loading_memos.remove(&low);
        if let Some(dialogs) =
            AppTab::dialogs_for(&mut self.tabs, &mut self.modals.character, tab_id)
                .filter(|d| d.memo_target.eq_ignore_ascii_case(&name))
        {
            dialogs.memo_error = None;
        }
        self.memos.insert(low.clone(), (target_id, note.clone()));
        if let Some(prof) = self.profiles.get_mut(&low) {
            prof.memo = if note.is_empty() { None } else { Some(note) };
        }
    }

    pub(super) fn memo_err(&mut self, tab_id: usize, name: String, error: String) {
        tracing::warn!("Failed to load memo for {name}: {error}");
        self.loading_memos.remove(&name.to_lowercase());
        if let Some(dialogs) =
            AppTab::dialogs_for(&mut self.tabs, &mut self.modals.character, tab_id)
                .filter(|d| d.memo_target.eq_ignore_ascii_case(&name))
        {
            dialogs.memo_error = Some(error);
        }
    }

    pub(super) fn fetch_profile_friends(
        &mut self,
        tab_id: usize,
        character_id: u64,
        request_id: uuid::Uuid,
    ) {
        let Some((account, password)) = self.active_credentials() else {
            self.modals
                .profile_friends
                .complete(request_id, Err("Sign in to view this friends list.".into()));
            return;
        };
        let api = self.api.clone();
        self.spawn_result(async move {
            let result = api
                .get_public_profile_friends(&account, &password, character_id)
                .await
                .map_err(|e| e.to_string());
            BgResult::ProfileFriendsLoaded {
                tab_id,
                request_id,
                result,
            }
        });
    }

    pub(super) fn fetch_guestbook(&mut self, tab_id: usize, character_id: u64, page: u32) {
        if let Some((account, password)) = self.active_credentials() {
            let api = self.api.clone();
            self.spawn_result(async move {
                let result = api
                    .get_character_guestbook(&account, &password, character_id, page)
                    .await
                    .map_err(|e| e.to_string());
                BgResult::GuestbookLoaded {
                    tab_id,
                    character_id,
                    page,
                    result,
                }
            });
        } else {
            self.modals.profile_guestbook.loading = false;
            self.modals.profile_guestbook.error =
                Some("Sign in to view guestbook posts.".to_string());
        }
    }

    pub(super) fn open_user_menu(&mut self, ctx: &egui::Context, name: String) {
        self.modals.user_menu_target = name;
        self.modals.user_menu_pos = ctx
            .pointer_interact_pos()
            .or_else(|| ctx.pointer_latest_pos());
        self.modals.user_menu_opened_frame = ctx.cumulative_pass_nr();
        if self.modals.active == ActiveModal::CharacterSearch {
            self.modals.return_to_modal = Some(ActiveModal::CharacterSearch);
        }
        self.modals.active = ActiveModal::UserMenu;
    }

    pub(super) fn save_memo(&mut self, target_name: String, target_id: u64, note: String) {
        let low = target_name.to_lowercase();
        self.memos.insert(low.clone(), (target_id, note.clone()));
        if let Some(prof) = self.profiles.get_mut(&low) {
            prof.memo = if note.is_empty() {
                None
            } else {
                Some(note.clone())
            };
        }
        if self.modals.profile_memo_loaded_for == low {
            self.modals.profile_memo_draft = note.clone();
        }
        if self.modals.memo_loaded_for == low {
            self.modals.memo_draft = note.clone();
        }
        if let Some((account, password)) = self.active_credentials() {
            let api = self.api.clone();
            self.rt.spawn(async move {
                let _ = api.save_memo(&account, &password, target_id, &note).await;
            });
        }
    }

    pub(super) fn toggle_bookmark(&mut self, name: String, add: bool) {
        if let Some((account, password)) = self.active_credentials() {
            let api = self.api.clone();
            self.rt.spawn(async move {
                let _ = api.set_bookmark(&account, &password, &name, add).await;
            });
        }
    }
}
