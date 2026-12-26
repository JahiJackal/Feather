use crate::app::events::BgResult;
use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::char_select::CharacterSelectState;
use fchat_core::ChatSession;
use fchat_protocol::ClientCommand;

impl FeatherApp {
    pub(in crate::app) fn start_login(&mut self, tab_idx: usize) {
        let Some(tab) = self.tabs.get_mut(tab_idx) else {
            return;
        };
        let tab_id = tab.id;
        let (account, password, host, save_login, auto_login) = match &mut tab.mode {
            TabMode::Login(form) => {
                if self.modals.horizon.running() {
                    form.error =
                        Some("Wait for the Horizon import to finish before signing in.".into());
                    return;
                }
                if form.logging_in {
                    return;
                }
                let acc = form.account.trim().to_string();
                let pw = form.password.clone();
                if acc.is_empty() || pw.is_empty() {
                    form.error = Some("Please enter both your F-List account and password.".into());
                    return;
                }
                form.logging_in = true;
                form.error = None;
                (
                    acc,
                    pw,
                    form.host.trim().to_string(),
                    form.save_login,
                    form.auto_login,
                )
            }
            _ => return,
        };

        self.general.account = account.clone();
        self.general.host = host.clone();
        self.general.save_login = save_login;
        self.general.auto_login = auto_login;
        if save_login {
            self.settings_store.save_password(&account, &password);
        } else {
            self.settings_store.clear_password(&account);
        }

        let api = self.api.clone();
        self.spawn_result(async move {
            match api.get_ticket(&account, &password, None).await {
                Ok(res) => {
                    let mut chars: Vec<(String, u64)> = res.characters.into_iter().collect();
                    chars.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                    BgResult::LoginOk {
                        tab_id,
                        account,
                        password,
                        host,
                        characters: chars,
                        default_character: res.default_character,
                    }
                }
                Err(e) => BgResult::LoginErr {
                    tab_id,
                    error: e.to_string(),
                },
            }
        });
    }

    pub(in crate::app) fn connect_character(&mut self, tab_idx: usize, char_name: String) {
        if self.modals.horizon.running() {
            if let Some(TabMode::CharacterSelect(s)) =
                self.tabs.get_mut(tab_idx).map(|t| &mut t.mode)
            {
                s.error = Some(
                    "Wait for the Horizon import to finish before opening a character.".into(),
                );
            }
            return;
        }
        // Prevent duplicate logins of the same character across tabs
        if self
            .tabs
            .iter()
            .filter_map(|t| t.connected_character())
            .any(|c| c.eq_ignore_ascii_case(&char_name))
        {
            if let Some(TabMode::CharacterSelect(s)) =
                self.tabs.get_mut(tab_idx).map(|t| &mut t.mode)
            {
                s.error = Some(format!("{char_name} is already connected in another tab."));
            }
            return;
        }
        let Some(tab) = self.tabs.get_mut(tab_idx) else {
            return;
        };
        let (account, password, host) = match &tab.mode {
            TabMode::CharacterSelect(s) => (s.account.clone(), s.password.clone(), s.host.clone()),
            _ => return,
        };
        let own_char = char_name.clone();
        let host_key = host.trim().to_lowercase();
        let shared = self
            .shared_servers
            .entry(host_key)
            .or_insert_with(fchat_core::SharedServerState::new)
            .clone();
        let mut session = ChatSession::new(
            account,
            password,
            char_name,
            host,
            self.log_store.clone(),
            self.settings_store.clone(),
            self.ad_coordinator.clone(),
            shared,
        );
        session.connect(self.rt.handle(), self.api.clone());
        if let Some(counts) = self.last_site_counts {
            session.unread_notifications_count = counts.unread_messages;
            session.unread_notes_count = counts.unread_notes;
        }
        tab.mode = TabMode::Connected(Box::new(session));
        self.feed_cache = Default::default();
        // Fetch own profile immediately to apply any Horizon/Rising Portrait override
        self.auto_fetched_profiles.insert(own_char.to_lowercase());
        self.fetch_profile(own_char);
        // Fetch real site-wide Notifications & Notes counts from F-List (matching Horizon's NoteChecker)
        self.sync_site_counts();
    }

    pub(in crate::app) fn active_credentials(&self) -> Option<(String, String)> {
        if let Some(tab) = self.tabs.get(self.active_tab_idx) {
            match &tab.mode {
                TabMode::Connected(s) => return Some((s.account.clone(), s.password.clone())),
                TabMode::CharacterSelect(s) => {
                    return Some((s.account.clone(), s.password.clone()))
                }
                TabMode::Login(_) => {}
            }
        }
        for tab in &self.tabs {
            if let TabMode::Connected(s) = &tab.mode {
                return Some((s.account.clone(), s.password.clone()));
            }
        }
        None
    }

    pub(super) fn login_ok(
        &mut self,
        tab_id: usize,
        account: String,
        password: String,
        host: String,
        characters: Vec<(String, u64)>,
        default_character: Option<String>,
    ) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            let selected = default_character
                .clone()
                .or_else(|| characters.first().map(|(n, _)| n.clone()));
            tab.mode = TabMode::CharacterSelect(CharacterSelectState {
                account,
                password,
                host,
                characters,
                default_character,
                filter: String::new(),
                selected,
                error: None,
            });
        }
    }

    pub(super) fn login_err(&mut self, tab_id: usize, error: String) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            if let TabMode::Login(form) = &mut tab.mode {
                form.logging_in = false;
                form.error = Some(error);
            }
        }
    }

    pub(super) fn report_submitted(
        &mut self,
        tab_id: usize,
        log_id: Option<u64>,
        report_text: String,
        channel: String,
    ) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab_id) {
            if let TabMode::Connected(sess) = &mut tab.mode {
                if let Some(lid) = log_id {
                    sess.send_protocol(ClientCommand::SfcReport {
                        report: report_text,
                        tab: Some(channel),
                        logid: lid,
                    });
                }
            }
        }
    }

    pub(super) fn join_channel(&mut self, ch: String) {
        if let Some(TabMode::Connected(sess)) =
            self.tabs.get_mut(self.active_tab_idx).map(|t| &mut t.mode)
        {
            sess.send_protocol(ClientCommand::Jch { channel: ch });
        }
    }

    pub(super) fn confirm_logout(&mut self) {
        self.logout_active_tab();
    }

    pub(super) fn confirm_close_tab(&mut self) {
        if let Some(idx) = self
            .modals
            .pending_close_tab
            .take()
            .and_then(|(id, _)| self.tabs.iter().position(|tab| tab.id == id))
        {
            self.close_tab(idx);
        }
    }

    pub(super) fn confirm_quit(&mut self, ctx: &egui::Context) {
        self.general.flush(&self.settings_store);
        self.suppress_close_confirm = true;
        for tab in &mut self.tabs {
            if let TabMode::Connected(sess) = &mut tab.mode {
                sess.save_char_settings();
                sess.disconnect();
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub(super) fn submit_report(
        &mut self,
        character: String,
        report_text: String,
        channel: String,
        report_user: Option<String>,
    ) {
        if let Some(tab) = self.tabs.get(self.active_tab_idx) {
            let tab_id = tab.id;
            if let TabMode::Connected(sess) = &tab.mode {
                let log_lines: Vec<String> = sess
                    .active_conversation()
                    .visible_messages()
                    .iter()
                    .map(|m| format!("[{}] {}: {}", m.time.format("%H:%M"), m.sender, m.text))
                    .collect();
                let log_json = serde_json::to_string(&log_lines).unwrap_or_else(|_| "[]".into());
                let acc = sess.account.clone();
                let pw = sess.password.clone();
                let api = self.api.clone();
                self.spawn_optional(async move {
                    let log_id = api
                        .submit_report(
                            &acc,
                            &pw,
                            &character,
                            &report_text,
                            &log_json,
                            &channel,
                            report_user.as_deref(),
                        )
                        .await
                        .ok()?;
                    Some(BgResult::ReportSubmitted {
                        tab_id,
                        log_id,
                        report_text,
                        channel,
                    })
                });
            }
        }
    }
}
