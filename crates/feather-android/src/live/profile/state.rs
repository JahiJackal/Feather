use super::viewer::ImageViewer;
use egui::Pos2;
use fchat_bbcode::BBCodeNode;
use fchat_core::ChatSession;
use fchat_protocol::{ApiClient, CharacterProfile, MappingList};
use std::{
    collections::{HashMap, HashSet},
    sync::{mpsc, Arc},
};
use tokio::runtime::Handle;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ProfileTab {
    #[default]
    About,
    Details,
    Kinks,
    Images,
}

pub(super) enum Entry {
    Loading,
    Loaded(Box<CharacterProfile>),
    Error(String),
}

enum Msg {
    Profile(String, u64, Result<Box<CharacterProfile>, String>),
    Bookmark {
        name: String,
        added: bool,
        result: Result<(), String>,
    },
    FriendRequest {
        name: String,
        result: Result<(), String>,
    },
    Memo {
        name: String,
        note: String,
        result: Result<(), String>,
    },
}

pub(in crate::live) struct ProfileState {
    account: String,
    password: String,
    api: Option<ApiClient>,
    runtime: Option<Handle>,
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    pub(in crate::live) mappings: Option<Arc<MappingList>>,
    shared: super::Mappings,
    store: fchat_storage::SettingsStore,
    pub(super) pair: Option<super::comparison::Pair>,
    pub(super) compare: bool,
    pub(in crate::live) pending_settings: Option<fchat_storage::MatchingSettings>,
    sequence: u64,
    requests: HashMap<String, (u64, tokio::task::AbortHandle)>,
    pub(super) entries: HashMap<String, Entry>,
    pub(in crate::live) current: String,
    pub(super) tab: ProfileTab,
    pub(super) kink_level: usize,
    pub(super) kink_swipe_start: Option<Pos2>,
    pub(super) pull_start: Option<Pos2>,
    pub(super) pull_offset: f32,
    pub(in crate::live) ast_cache: Option<(String, Vec<BBCodeNode>)>,
    pub(super) revealed: HashSet<String>,
    pub(super) viewer: Option<ImageViewer>,
    pub(in crate::live) editing_memo: bool,
    pub(in crate::live) memo_draft: String,
    pub(super) memo_busy: bool,
    pub(super) bookmark_busy: bool,
    pub(super) friend_busy: bool,
    pub(super) notice: String,
}

impl ProfileState {
    pub(in crate::live) fn new(
        account: String,
        password: String,
        shared: super::Mappings,
        store: fchat_storage::SettingsStore,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            account,
            password,
            api: None,
            runtime: None,
            tx,
            rx,
            mappings: None,
            pair: None,
            compare: false,
            pending_settings: None,
            shared,
            store,
            sequence: 0,
            requests: HashMap::new(),
            entries: HashMap::new(),
            current: String::new(),
            tab: ProfileTab::About,
            kink_level: 0,
            kink_swipe_start: None,
            pull_start: None,
            pull_offset: 0.0,
            ast_cache: None,
            revealed: HashSet::new(),
            viewer: None,
            editing_memo: false,
            memo_draft: String::new(),
            memo_busy: false,
            bookmark_busy: false,
            friend_busy: false,
            notice: String::new(),
        }
    }

    pub(in crate::live) fn attach(&mut self, runtime: Handle, api: ApiClient, ctx: egui::Context) {
        self.runtime = Some(runtime);
        self.api = Some(api);
        self.refresh_labels(ctx, false);
    }

    fn refresh_labels(&self, ctx: egui::Context, retry: bool) {
        if let (Some(rt), Some(api)) = (&self.runtime, &self.api) {
            self.shared
                .refresh(rt, api.clone(), self.store.clone(), ctx, retry);
        }
    }

    pub(in crate::live) fn label_notice(&self, ui: &mut egui::Ui) {
        if self.shared.notice(ui) {
            self.refresh_labels(ui.ctx().clone(), true);
        }
    }

    pub(in crate::live) fn fetch(&mut self, name: &str, force: bool, ctx: egui::Context) {
        let key = name.to_lowercase();
        if !force
            && matches!(
                self.entries.get(&key),
                Some(Entry::Loading | Entry::Loaded(_))
            )
        {
            return;
        }
        let (Some(rt), Some(api)) = (self.runtime.clone(), self.api.clone()) else {
            if matches!(self.entries.get(&key), Some(Entry::Loaded(_))) {
                self.notice = "Connect to refresh the profile.".into();
                return;
            }
            self.entries.insert(
                key,
                Entry::Error("Connect to F-List to load profiles.".into()),
            );
            return;
        };
        if self.current.to_lowercase() == key {
            self.notice.clear();
        }
        if let Some((_, task)) = self.requests.remove(&key) {
            task.abort();
        }
        self.sequence += 1;
        let id = self.sequence;
        if !matches!(self.entries.get(&key), Some(Entry::Loaded(_))) {
            self.entries.insert(key.clone(), Entry::Loading);
        }
        let account = self.account.clone();
        let password = self.password.clone();
        let target = name.to_owned();
        let tx = self.tx.clone();
        let owner = key.clone();
        let task = rt.spawn(async move {
            let res = api
                .get_character_profile(&account, &password, &target)
                .await
                .map(Box::new)
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Profile(key, id, res));
            ctx.request_repaint();
        });
        self.requests.insert(owner, (id, task.abort_handle()));
    }

    pub(in crate::live) fn poll(&mut self, chat: &mut ChatSession) {
        if let Some(map) = self.shared.snapshot() {
            if !self.mappings.as_ref().is_some_and(|m| Arc::ptr_eq(m, &map)) {
                self.pair = None;
                self.mappings = Some(map);
            }
        }
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Profile(key, id, result) => {
                    if self.requests.get(&key).map(|r| r.0) != Some(id) {
                        continue;
                    }
                    self.requests.remove(&key);
                    match result {
                        Ok(profile) => {
                            self.pair = None;
                            if self.current.to_lowercase() == key {
                                self.ast_cache = None;
                            }
                            self.entries.insert(key, Entry::Loaded(profile));
                        }
                        Err(_) if matches!(self.entries.get(&key), Some(Entry::Loaded(_))) => {
                            if self.current.to_lowercase() == key {
                                self.notice = "Refresh failed. Pull down to retry.".into();
                            }
                        }
                        Err(err) => {
                            self.entries.insert(key, Entry::Error(err));
                        }
                    }
                }
                Msg::Bookmark {
                    name,
                    added,
                    result,
                } => {
                    self.bookmark_busy = false;
                    match result {
                        Ok(()) => {
                            if added {
                                if !chat
                                    .bookmark_list
                                    .iter()
                                    .any(|b| b.eq_ignore_ascii_case(&name))
                                {
                                    chat.bookmark_list.push(name.clone());
                                }
                            } else {
                                chat.bookmark_list
                                    .retain(|b| !b.eq_ignore_ascii_case(&name));
                            }
                            chat.with_character_mut(&name, |ch| ch.is_bookmarked = added);
                            if !self.current.eq_ignore_ascii_case(&name) {
                                continue;
                            }
                            self.notice = if added {
                                "Bookmarked.".into()
                            } else {
                                "Removed bookmark.".into()
                            };
                        }
                        Err(e) if self.current.eq_ignore_ascii_case(&name) => {
                            self.notice = format!("Bookmark failed: {e}")
                        }
                        Err(_) => {}
                    }
                }
                Msg::FriendRequest { name, result } => {
                    self.friend_busy = false;
                    if !self.current.eq_ignore_ascii_case(&name) {
                        continue;
                    }
                    self.notice = match result {
                        Ok(()) => format!("Friend request sent to {name}."),
                        Err(e) => format!("Friend request failed: {e}"),
                    };
                }
                Msg::Memo { name, note, result } => {
                    self.memo_busy = false;
                    match result {
                        Ok(()) => {
                            let key = name.to_lowercase();
                            if let Some(Entry::Loaded(profile)) = self.entries.get_mut(&key) {
                                profile.memo = (!note.trim().is_empty()).then_some(note);
                            }
                            if !self.current.eq_ignore_ascii_case(&name) {
                                continue;
                            }
                            self.editing_memo = false;
                            self.notice = "Memo saved.".into();
                        }
                        Err(e) if self.current.eq_ignore_ascii_case(&name) => {
                            self.notice = format!("Memo save failed: {e}")
                        }
                        Err(_) => {}
                    }
                }
            }
        }
    }

    pub(in crate::live) fn save_memo(&mut self, ctx: egui::Context) {
        let key = self.current.to_lowercase();
        let target_id = match self.entries.get(&key) {
            Some(Entry::Loaded(p)) if p.id > 0 => p.id,
            _ => {
                self.notice = "Profile must finish loading before saving a memo.".into();
                return;
            }
        };
        let (Some(rt), Some(api)) = (&self.runtime, &self.api) else {
            return;
        };
        self.memo_busy = true;
        let api = api.clone();
        let account = self.account.clone();
        let password = self.password.clone();
        let name = self.current.clone();
        let note = self.memo_draft.trim().to_owned();
        let tx = self.tx.clone();
        rt.spawn(async move {
            let result = api
                .save_memo(&account, &password, target_id, &note)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Memo { name, note, result });
            ctx.request_repaint();
        });
    }

    pub(super) fn send_friend_request(
        &mut self,
        source_character: &str,
        target_name: &str,
        ctx: egui::Context,
    ) {
        let key = target_name.to_lowercase();
        let target_id = match self.entries.get(&key) {
            Some(Entry::Loaded(p)) if p.id > 0 => p.id,
            _ => {
                self.notice = "Wait for profile to load before sending a friend request.".into();
                return;
            }
        };
        let (Some(rt), Some(api)) = (&self.runtime, &self.api) else {
            return;
        };
        self.friend_busy = true;
        let api = api.clone();
        let account = self.account.clone();
        let password = self.password.clone();
        let source = source_character.to_owned();
        let name = target_name.to_owned();
        let tx = self.tx.clone();
        rt.spawn(async move {
            let result = api
                .send_friend_request(&account, &password, &source, target_id)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::FriendRequest { name, result });
            ctx.request_repaint();
        });
    }

    pub(in crate::live) fn toggle_bookmark(&mut self, name: &str, add: bool, ctx: egui::Context) {
        let (Some(rt), Some(api)) = (&self.runtime, &self.api) else {
            return;
        };
        self.bookmark_busy = true;
        let api = api.clone();
        let account = self.account.clone();
        let password = self.password.clone();
        let target = name.to_owned();
        let tx = self.tx.clone();
        rt.spawn(async move {
            let result = api
                .set_bookmark(&account, &password, &target, add)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(Msg::Bookmark {
                name: target,
                added: add,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub(in crate::live) fn close_viewer(&mut self) {
        self.viewer = None;
    }

    #[cfg(test)]
    pub(in crate::live) fn has_viewer(&self) -> bool {
        self.viewer.is_some()
    }

    #[cfg(test)]
    pub(in crate::live) fn insert_for_test(
        &mut self,
        profile: CharacterProfile,
        mappings: MappingList,
    ) {
        self.mappings = Some(Arc::new(mappings));
        self.entries.insert(
            profile.name.to_lowercase(),
            Entry::Loaded(Box::new(profile)),
        );
    }
}

impl Drop for ProfileState {
    fn drop(&mut self) {
        for (_, task) in self.requests.values() {
            task.abort();
        }
    }
}

impl ProfileState {
    pub(in crate::live) fn dismiss_overlay(&mut self) -> bool {
        self.viewer.take().is_some() || std::mem::take(&mut self.editing_memo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Live;

    #[test]
    fn reverse_profile_completions_keep_latest_and_failed_refresh_keeps_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let state = &mut live.profile;
        let task = rt.spawn(std::future::pending::<()>());
        state
            .requests
            .insert("cedar".into(), (2, task.abort_handle()));
        for id in [2, 1] {
            let profile = CharacterProfile {
                name: "Cedar".into(),
                description: id.to_string(),
                ..Default::default()
            };
            state
                .tx
                .send(Msg::Profile("cedar".into(), id, Ok(Box::new(profile))))
                .unwrap();
        }
        let mut guard = live.session.lock().unwrap();
        state.poll(&mut guard.chat);
        state
            .requests
            .insert("cedar".into(), (3, task.abort_handle()));
        state
            .tx
            .send(Msg::Profile("cedar".into(), 3, Err("offline".into())))
            .unwrap();
        state.poll(&mut guard.chat);
        assert!(matches!(state.entries.get("cedar"),Some(Entry::Loaded(p)) if p.description=="2"));
    }
}
