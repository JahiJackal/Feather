use crate::app::events::BgResult;
use crate::app::tabs::{AppTab, TabMode};
use crate::app::FeatherApp;
use fchat_protocol::ApiClient;

use crate::modals::FriendChange;

impl FriendChange {
    async fn apply(
        self,
        api: &ApiClient,
        account: &str,
        password: &str,
        target_id: u64,
    ) -> Result<Option<String>, String> {
        use FriendChange::*;
        let message = match self {
            Refresh => return Ok(None),
            Send(name, id) => {
                api.send_friend_request_by_id(account, password, id, target_id)
                    .await
                    .map_err(|e| e.to_string())?;
                format!("Friend request sent from {name}!")
            }
            Remove(name, id) => {
                api.remove_friend_by_id(account, password, id, target_id)
                    .await
                    .map_err(|e| e.to_string())?;
                format!("Removed friendship with {name}.")
            }
            Cancel(id) => {
                api.cancel_friend_request(account, password, id)
                    .await
                    .map_err(|e| e.to_string())?;
                "Friend request cancelled.".into()
            }
            Accept(id) => {
                api.accept_friend_request(account, password, id)
                    .await
                    .map_err(|e| e.to_string())?;
                "Friend request accepted!".into()
            }
            Deny(id) => {
                api.deny_friend_request(account, password, id)
                    .await
                    .map_err(|e| e.to_string())?;
                "Friend request ignored.".into()
            }
        };
        Ok(Some(message))
    }
}
impl FeatherApp {
    pub(super) fn change_friend(
        &mut self,
        tab_id: usize,
        target_name: String,
        target_id: u64,
        change: FriendChange,
    ) {
        let Some((account, password)) = self.active_credentials() else {
            self.character_friends_loaded(
                tab_id,
                target_name,
                target_id,
                None,
                Err("Sign in to manage friends.".into()),
            );
            return;
        };
        let api = self.api.clone();
        self.spawn_result(async move {
            let (status_msg, result) =
                match change.apply(&api, &account, &password, target_id).await {
                    Ok(status) => (
                        status,
                        api.get_character_friends(&account, &password, target_id)
                            .await
                            .map_err(|e| e.to_string()),
                    ),
                    Err(error) => (None, Err(error)),
                };
            BgResult::CharacterFriendsLoaded {
                tab_id,
                target_name,
                target_id,
                status_msg,
                result,
            }
        });
    }

    pub(super) fn character_friends_loaded(
        &mut self,
        tab_id: usize,
        target_name: String,
        target_id: u64,
        status_msg: Option<String>,
        result: Result<(fchat_protocol::CharacterFriendsData, Vec<(String, u64)>), String>,
    ) {
        match result {
            Ok((data, our_chars)) => {
                let low = target_name.to_lowercase();
                let any_friend = !data.existing.is_empty();
                let mut updated_sources: Vec<String> = data
                    .existing
                    .iter()
                    .map(|f| f.source.name.clone())
                    .collect();
                updated_sources.sort_by_key(|s| s.to_lowercase());
                updated_sources.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
                for tab in &mut self.tabs {
                    if let TabMode::Connected(sess) = &mut tab.mode {
                        let is_char_f = data
                            .existing
                            .iter()
                            .any(|f| f.source.name.eq_ignore_ascii_case(&sess.own_character));
                        if updated_sources.is_empty() {
                            sess.friend_sources.remove(&low);
                        } else {
                            sess.friend_sources
                                .insert(low.clone(), updated_sources.clone());
                        }
                        if let Some(ch) = sess.characters_write().get_mut(&low) {
                            ch.is_friend = any_friend;
                        }
                        sess.set_character_friend(&target_name, is_char_f);
                    }
                }
                if let Some(dialogs) =
                    AppTab::dialogs_for(&mut self.tabs, &mut self.modals.character, tab_id)
                        .filter(|d| d.friend_modal.target_id == target_id)
                {
                    dialogs.friend_modal.loading = false;
                    dialogs.friend_modal.busy = false;
                    dialogs.friend_modal.data = data;
                    dialogs.friend_modal.our_characters = our_chars;
                    dialogs.friend_modal.status_msg = status_msg.map(|m| (m, false));
                }
            }
            Err(err) => {
                if let Some(dialogs) =
                    AppTab::dialogs_for(&mut self.tabs, &mut self.modals.character, tab_id)
                        .filter(|d| d.friend_modal.target_id == target_id)
                {
                    dialogs.friend_modal.loading = false;
                    dialogs.friend_modal.busy = false;
                    dialogs.friend_modal.status_msg = Some((err, true));
                }
            }
        }
    }
}
