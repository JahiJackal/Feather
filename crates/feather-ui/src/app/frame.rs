use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::audio;
use crate::fonts::{apply_fonts, discover_system_fonts};
use crate::modals::ActiveModal;
use crate::theme::ThemePalette;
use fchat_core::CONSOLE_KEY;
use fchat_storage::detect_horizon_data_dirs;
use std::time::{Duration, Instant};

impl FeatherApp {
    pub(super) fn open_settings_modal(&mut self) {
        self.modals.hl_words_buf = self.general.highlight_words.join(", ");
        self.modals.hl_users_buf = self.general.highlight_users.join(", ");
        self.modals.disallowed_tags_buf = self.general.disallowed_tags.join(", ");
        self.modals.custom_log_dir_buf = self
            .general
            .custom_log_dir
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.modals.detected_horizon_dirs = detect_horizon_data_dirs();
        if self.modals.system_fonts.is_empty() {
            self.modals.system_fonts = discover_system_fonts();
        }
        #[cfg(windows)]
        {
            self.modals.windows_install_info = None;
        }
        self.modals.active = ActiveModal::Settings;
    }

    pub(super) fn handle_global_shortcuts(&mut self, ctx: &egui::Context) {
        let mut quick_jump = false;
        let mut find_bar = false;
        let mut nav_back = false;
        let mut nav_fwd = false;
        let mut cycle_up = false;
        let mut cycle_down = false;

        ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(egui::Key::T) {
                quick_jump = true;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::F) {
                find_bar = true;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft) {
                nav_back = true;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight) {
                nav_fwd = true;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::ArrowUp) {
                cycle_up = true;
            }
            if i.modifiers.alt && i.key_pressed(egui::Key::ArrowDown) {
                cycle_down = true;
            }
        });

        if quick_jump
            && matches!(
                self.tabs.get(self.active_tab_idx).map(|t| &t.mode),
                Some(TabMode::Connected(_))
            )
        {
            self.modals.quick_jump_query.clear();
            self.modals.quick_jump_focus_req = true;
            self.modals.active = ActiveModal::QuickJump;
        }
        if find_bar {
            let ui = &mut self.tabs[self.active_tab_idx].ui;
            ui.show_find_bar = !ui.show_find_bar;
        }
        if let Some(TabMode::Connected(sess)) =
            self.tabs.get_mut(self.active_tab_idx).map(|t| &mut t.mode)
        {
            if nav_back {
                sess.navigate_back();
            }
            if nav_fwd {
                sess.navigate_forward();
            }
            if cycle_up || cycle_down {
                let mut keys = vec![CONSOLE_KEY.to_string()];
                keys.extend(sess.private_convs.iter().map(|c| c.key.clone()));
                keys.extend(sess.channel_convs.iter().map(|c| c.key.clone()));
                if let Some(pos) = keys.iter().position(|k| k == &sess.selected_key) {
                    let next = if cycle_up {
                        if pos == 0 {
                            keys.len() - 1
                        } else {
                            pos - 1
                        }
                    } else {
                        (pos + 1) % keys.len()
                    };
                    sess.select_conversation(&keys[next]);
                }
            }
        }
    }

    pub(super) fn prepare_frame(&mut self, ctx: &egui::Context) -> ThemePalette {
        // Intercept the OS window-close request and show a confirmation instead of quitting.
        if ctx.input(|i| i.viewport().close_requested()) && !self.suppress_close_confirm {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.modals.active = ActiveModal::ConfirmQuit;
        }
        // Handle system tray menu actions.
        for event in crate::tray::poll_events() {
            match event {
                crate::tray::TrayEvent::Quit => {
                    self.modals.active = ActiveModal::ConfirmQuit;
                }
                crate::tray::TrayEvent::FocusTab(tab_id) => {
                    if let Some(idx) = self
                        .tabs
                        .iter()
                        .position(|tab| tab.id == tab_id && tab.connected_character().is_some())
                    {
                        self.select_tab(idx);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
            }
        }
        // Keep the tray menu in sync with connected characters.
        let tray_chars: Vec<_> = self
            .tabs
            .iter()
            .filter_map(|t| t.connected_character().map(|s| (t.id, s.to_string())))
            .collect();
        if tray_chars != self.last_tray_chars {
            if let Some(tray) = &self.tray {
                crate::tray::update_menu(tray, &tray_chars);
            }
            self.last_tray_chars = tray_chars;
        }
        // Expose custom global character name prefixes and emoji cache/style to UI renderers.
        crate::emoji::cache::install_emoji_context(
            ctx,
            &self.emoji_cache,
            self.general.emoji_style,
        );
        // Periodic background update check (every 4 hours while Feather stays open)
        if self.general.check_for_updates
            && !self.modals.update_checker.checking
            && self
                .modals
                .update_checker
                .last_checked
                .map(|t| {
                    t.elapsed() >= Duration::from_secs(crate::updater::PERIODIC_UPDATE_CHECK_SECS)
                })
                .unwrap_or(false)
        {
            self.spawn_update_check(false);
        }
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("global_char_prefixes"),
                std::sync::Arc::new(self.general.character_prefixes.clone()),
            );
        });

        // Workaround for egui 0.31 + winit X11 dead keys (', ", ~, ^, accents):
        // X11 XIM sends `Ime::Commit` without a prior `Ime::Preedit`, which egui's TextEdit
        // silently drops whenever the cursor is not at index 0. Convert orphan commits into
        // normal `Event::Text` so dead keys work reliably everywhere.
        ctx.input_mut(|i| {
            for ev in &mut i.events {
                match ev {
                    egui::Event::Ime(egui::ImeEvent::Preedit(s)) => {
                        self.ime_preedit_active = !s.is_empty();
                    }
                    egui::Event::Ime(egui::ImeEvent::Disabled) => {
                        self.ime_preedit_active = false;
                    }
                    egui::Event::Ime(egui::ImeEvent::Commit(s)) => {
                        if !self.ime_preedit_active {
                            let committed = std::mem::take(s);
                            *ev = egui::Event::Text(committed);
                        } else {
                            self.ime_preedit_active = false;
                        }
                    }
                    _ => {}
                }
            }
        });

        let palette = ThemePalette::for_theme(self.general.theme);
        let theme_key = (self.general.theme, (self.general.font_size * 10.0) as u32);
        if self.last_theme != Some(theme_key) {
            palette.apply_to_egui(ctx, self.general.font_size);
            self.last_theme = Some(theme_key);
        }
        if self.last_font_path.as_ref() != Some(&self.general.custom_font_path) {
            match apply_fonts(ctx, self.general.custom_font_path.as_deref()) {
                Ok(()) => self.modals.font_error = None,
                Err(e) => self.modals.font_error = Some(e),
            }
            self.last_font_path = Some(self.general.custom_font_path.clone());
        }

        palette
    }

    fn sweep_profiles(&mut self) {
        let now = Instant::now();
        if !self.profiles.due(now) {
            return;
        }
        let mut protected = std::collections::HashSet::new();
        crate::profile::cache::protect_dialogs(&self.modals.character, &mut protected);
        for tab in &self.tabs {
            if let Some(dialogs) = &tab.parked {
                crate::profile::cache::protect_dialogs(dialogs, &mut protected);
            }
            if let TabMode::Connected(session) = &tab.mode {
                protected.insert(session.own_character.to_lowercase());
                if let Some(partner) = &session.active_conversation().partner {
                    protected.insert(partner.to_lowercase());
                }
            }
        }
        self.profiles.sweep(now, &protected);
    }

    pub(super) fn tick_sessions(&mut self, ctx: &egui::Context) {
        // Auto-login on first frame if configured
        if !self.auto_login_triggered {
            self.auto_login_triggered = true;
            if self.general.auto_login
                && self.general.save_login
                && !self.general.account.is_empty()
            {
                if let Some(TabMode::Login(f)) = self.tabs.first().map(|t| &t.mode) {
                    if !f.password.is_empty() {
                        self.start_login(0);
                    }
                }
            }
        }

        // Poll async media, background API tasks, periodic eicon refresh, and all active character sessions
        self.images
            .set_show_custom_portraits(self.general.show_custom_portraits);
        self.images
            .set_show_custom_name_colors(self.general.show_custom_name_colors);
        self.images.poll(ctx);
        self.poll_background(ctx);
        self.sweep_profiles();
        // Poll active image uploads and insert completed links into target conversations
        self.test_uploader.poll();
        self.modals.uploader_test_busy = self.test_uploader.has_active_test();
        if let Some(res) = self.test_uploader.last_test_result.take() {
            self.modals.uploader_test_result = Some(res);
        }
        for tab in &mut self.tabs {
            tab.poll_uploads();
        }
        // Reload an evicted DM profile on demand.
        if let Some(TabMode::Connected(sess)) = self.tabs.get(self.active_tab_idx).map(|t| &t.mode)
        {
            if let Some(partner) = sess.active_conversation().partner.clone() {
                let low = partner.to_lowercase();
                if self.profiles.get(&low).is_none()
                    && !self.loading_profiles.contains(&low)
                    && self.auto_fetched_profiles.insert(low)
                {
                    self.fetch_profile(partner);
                }
            }
        }
        if !self.eicon_syncing {
            if let Some(next) = self.eicon_next_sync {
                if Instant::now() >= next {
                    self.sync_eicon_index();
                }
            }
        }
        if !self.site_counts_syncing {
            if let Some(next) = self.site_counts_next_sync {
                if Instant::now() >= next {
                    self.sync_site_counts();
                }
            }
        }

        let window_focused = ctx.input(|i| i.focused);
        let mut any_connected = false;
        let mut notifications = Vec::new();
        let mut clipboard_out = None;
        for (idx, tab) in self.tabs.iter_mut().enumerate() {
            if let TabMode::Connected(sess) = &mut tab.mode {
                any_connected = true;
                let tab_focused = window_focused && idx == self.active_tab_idx;
                sess.tick(&self.general, tab_focused);
                notifications.extend(sess.pending_notifications.drain(..));
                if let Some(clip) = sess.pending_clipboard.take() {
                    clipboard_out = Some(clip);
                }
            }
        }
        if let Some(clip) = clipboard_out {
            ctx.copy_text(clip);
        }
        if !notifications.is_empty() {
            for notif in &notifications {
                audio::dispatch_notification(notif, &self.general);
            }
            if !window_focused {
                let attention = if notifications.iter().any(|n| n.is_urgent) {
                    egui::UserAttentionType::Critical
                } else {
                    egui::UserAttentionType::Informational
                };
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(attention));
                self.attention_requested = true;
            }
        }
        if window_focused && self.attention_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Reset,
            ));
            self.attention_requested = false;
        }
        let total_mentions: usize = self.tabs.iter().map(|t| t.unread_mentions()).sum();
        let any_unread = self.tabs.iter().any(|t| t.has_unread());
        let desired_title = if total_mentions > 0 {
            format!("({total_mentions}) Feather")
        } else if any_unread {
            "• Feather".to_string()
        } else {
            "Feather".to_string()
        };
        if desired_title != self.last_window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(desired_title.clone()));
            self.last_window_title = desired_title;
        }
        if any_connected {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        self.handle_global_shortcuts(ctx);
    }

    pub(super) fn finish_frame(&mut self, ctx: &egui::Context) {
        // Only dispatch media fetches and tear down off-screen video players on the final
        // settled pass so discarded layout passes (e.g. cold conversation open before bottom snap)
        // never waste fetch slots on off-screen top messages.
        if !ctx.will_discard() {
            self.images.dispatch_pending_fetches(ctx);
            self.images
                .finish_playback(ctx, self.modals.media_lightbox_url.as_deref());
        }

        // Periodic automated backup scheduler (checks once per minute)
        if !self.modals.auto_backup_in_progress
            && !self.modals.horizon.running()
            && self.last_auto_backup_check.elapsed() >= Duration::from_secs(60)
        {
            self.last_auto_backup_check = Instant::now();
            if let Some(interval) = self.general.auto_backup.frequency.interval_secs() {
                let now = chrono::Utc::now().timestamp();
                let due = match self.general.auto_backup.last_backup_unix {
                    None => true,
                    Some(last) => now.saturating_sub(last) >= interval,
                };
                if due {
                    self.trigger_auto_backup(false);
                }
            }
        }

        // Keep active spellcheck dictionaries synced when toggled or removed in Settings
        crate::spellcheck::sync_dictionaries(
            self.general.spellcheck_en_us_enabled,
            &self.general.spellcheck_languages,
            Some(ctx.clone()),
        );

        self.general.autosave(&self.settings_store);
    }
}
