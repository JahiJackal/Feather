use crate::app::chat_view::render_chat_view;
use crate::app::events::BgResult;
use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::char_select::{render_character_select, CharSelectAction};
use crate::hover_card::{
    clear_hover_card_overlay, get_hovered_character, render_character_hover_card,
};
use crate::login_view::render_login_view;
use crate::modals::{render_modals, ActiveModal, ModalAction};
use crate::theme::ThemePalette;
use fchat_core::ConnectionStatus;
use fchat_storage::default_data_dir;

impl FeatherApp {
    pub(super) fn render_active_tab(
        &mut self,
        ctx: &egui::Context,
        palette: &ThemePalette,
        tab_bar_bottom: f32,
    ) -> Vec<ModalAction> {
        // Main Body: Login | CharacterSelect | Connected 3-column ChatView
        let active_idx = self.active_tab_idx;
        let tab_id = self.tabs[active_idx].id;
        crate::modals::state::set_tab_scope(ctx, tab_id);
        let is_login = matches!(self.tabs[active_idx].mode, TabMode::Login(_));
        let is_char_select = matches!(self.tabs[active_idx].mode, TabMode::CharacterSelect(_));

        let mut pending_actions: Vec<ModalAction> = Vec::new();
        let mut do_login = false;
        let mut connect_char: Option<String> = None;
        let mut logout_to_chars = false;

        if is_login {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.push_id(tab_id, |ui| {
                    if let TabMode::Login(form) = &mut self.tabs[active_idx].mode {
                        if render_login_view(ui, form, palette) {
                            do_login = true;
                        }
                    }
                })
            });
        } else if is_char_select {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.push_id(tab_id, |ui| {
                    if let TabMode::CharacterSelect(sel) = &mut self.tabs[active_idx].mode {
                        match render_character_select(
                            ui,
                            sel,
                            &mut self.general,
                            palette,
                            &mut self.images,
                        ) {
                            CharSelectAction::Connect(name) => connect_char = Some(name),
                            CharSelectAction::OpenLogs => {
                                self.modals.active = ActiveModal::LogViewer;
                            }
                            CharSelectAction::None => {}
                        }
                    }
                })
            });
        } else {
            // Connected 3-column Horizon Chat View!
            let tab = &mut self.tabs[active_idx];
            if let TabMode::Connected(sess) = &mut tab.mode {
                let acts = render_chat_view(
                    ctx,
                    sess,
                    &mut self.general,
                    palette,
                    &mut self.images,
                    &mut tab.ui,
                    self.rt.handle(),
                    &mut self.modals,
                    &self.memos,
                    &mut self.feed_cache,
                );
                pending_actions.extend(acts);

                if sess.status != ConnectionStatus::Connected {
                    let screen = ctx.screen_rect();
                    let overlay_rect = egui::Rect::from_min_max(
                        egui::pos2(screen.min.x, tab_bar_bottom),
                        screen.max,
                    );
                    match crate::chat::connecting_overlay::render_connection_overlay(
                        ctx,
                        overlay_rect,
                        sess,
                        palette,
                    ) {
                        crate::chat::connecting_overlay::ConnectionOverlayAction::RetryNow => {
                            sess.connect(self.rt.handle(), self.api.clone());
                        }
                        crate::chat::connecting_overlay::ConnectionOverlayAction::BackToCharacters => {
                            logout_to_chars = true;
                        }
                        crate::chat::connecting_overlay::ConnectionOverlayAction::None => {}
                    }
                }
            }
        }

        if do_login {
            self.start_login(active_idx);
        }
        if let Some(ch_name) = connect_char {
            self.connect_character(active_idx, ch_name);
        }
        if logout_to_chars {
            self.logout_active_tab();
        }

        pending_actions
    }

    pub(super) fn render_dialogs(
        &mut self,
        ctx: &egui::Context,
        palette: &ThemePalette,
        mut pending_actions: Vec<ModalAction>,
    ) {
        // Render active modal window on top
        #[cfg(any(debug_assertions, feature = "dev-tools"))]
        {
            if ctx.input(|i| i.key_pressed(egui::Key::F12)) {
                self.dev_tools.open = !self.dev_tools.open;
            }
            if self.dev_tools.open {
                let mut shared_online_chars = 0usize;
                let mut shared_user_ads = 0usize;
                for shared in self.shared_servers.values() {
                    shared_online_chars += shared.characters_read().len();
                    shared_user_ads += shared.user_ad_sender_count();
                }
                let mut summary = crate::dev_tools::AppMemSummary {
                    open_tabs: self.tabs.len(),
                    cached_profiles: self.profiles.len(),
                    eicon_index_len: self.eicon_index.len(),
                    shared_online_chars,
                    shared_user_ads,
                    ..Default::default()
                };
                for tab in &self.tabs {
                    if let TabMode::Connected(sess) = &tab.mode {
                        if sess.status == ConnectionStatus::Connected {
                            summary.connected_tabs += 1;
                        }
                        summary.open_pms += sess.private_convs.len();
                        summary.open_channels += sess.channel_convs.len();
                        summary.total_messages_in_ram += sess.console.chat_messages.len()
                            + sess.console.ad_messages.len()
                            + sess.console.both_messages.len();
                        for c in &sess.private_convs {
                            summary.total_messages_in_ram +=
                                c.chat_messages.len() + c.ad_messages.len() + c.both_messages.len();
                        }
                        for c in &sess.channel_convs {
                            summary.total_messages_in_ram +=
                                c.chat_messages.len() + c.ad_messages.len() + c.both_messages.len();
                        }
                    }
                }
                self.dev_tools
                    .refresh_if_due(false, self.settings_store.data_dir(), || {
                        self.images.memory_stats()
                    });
                match self.dev_tools.show(
                    ctx,
                    &summary,
                    self.modals.update_checker.checking,
                    self.modals.update_checker.manual_status.as_ref(),
                    palette,
                ) {
                    crate::dev_tools::DevToolsAction::ClearImageCache => {
                        self.images.clear_all_textures();
                        self.dev_tools
                            .refresh_if_due(true, self.settings_store.data_dir(), || {
                                self.images.memory_stats()
                            });
                    }
                    crate::dev_tools::DevToolsAction::ForceUpdateCheck => {
                        self.spawn_update_check_ex(true, true);
                    }
                    crate::dev_tools::DevToolsAction::None => {}
                }
            }
        }
        if self.modals.active == ActiveModal::Settings && self.modals.system_fonts.is_empty() {
            self.open_settings_modal();
        }
        let modal_actions = {
            let tab = &mut self.tabs[self.active_tab_idx];
            let active_sess = match &mut tab.mode {
                TabMode::Connected(s) => Some(s.as_mut()),
                _ => None,
            };
            render_modals(
                ctx,
                &mut self.modals,
                active_sess,
                &mut self.general,
                palette,
                &mut self.images,
                &self.profiles,
                &self.loading_profiles,
                &self.memos,
                &self.loading_memos,
                self.mappings.as_ref(),
                &self.eicon_index,
                self.eicon_syncing,
                &self.log_store,
                &mut tab.ui.revealed_spoilers,
            )
        };
        pending_actions.extend(modal_actions);
        self.execute_modal_actions(ctx, pending_actions);
    }

    pub(super) fn render_overlays(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        // Standalone Media Lightbox (clicked DM embed or profile inline image)
        if let Some(url) = self.modals.media_lightbox_url.clone() {
            let mut lightbox_actions = Vec::new();
            let closed = crate::media_ui::render_media_lightbox(
                ctx,
                &url,
                &mut self.modals.media_lightbox_zoom,
                palette,
                &mut self.images,
                &mut lightbox_actions,
            );
            if closed {
                self.modals.media_lightbox_url = None;
                self.modals.media_lightbox_zoom = None;
            }
            if !lightbox_actions.is_empty() {
                self.execute_modal_actions(ctx, lightbox_actions);
            }
        }

        // GitHub Release Update & Changelog Modal
        let connected_chars_count = self
            .tabs
            .iter()
            .filter(|t| {
                matches!(
                    &t.mode,
                    TabMode::Connected(s) if s.status == ConnectionStatus::Connected
                )
            })
            .count();
        match crate::updater::render_update_modal(
            ctx,
            &mut self.modals.update_checker,
            connected_chars_count,
            palette,
        ) {
            crate::updater::UpdateModalAction::OpenUrl(url) => {
                let _ = open::that(url);
            }
            crate::updater::UpdateModalAction::SkipVersion(tag) => {
                self.general.dismissed_update_version = Some(tag);
            }
            crate::updater::UpdateModalAction::StartSelfUpdate {
                release,
                target,
                asset,
            } => {
                let tx = self.bg_tx.clone();

                let data_dir = default_data_dir();
                let backup_dir = self.general.auto_backup.backup_dir.clone();
                self.modals.update_checker.install_phase =
                    crate::updater::UpdateInstallPhase::BackingUp;
                self.rt.spawn(async move {
                    crate::updater::install::run_self_update(
                        release,
                        target,
                        asset,
                        data_dir,
                        backup_dir,
                        move |phase| {
                            tx.send(BgResult::UpdateInstallProgress(phase));
                        },
                    )
                    .await;
                });
            }
            crate::updater::UpdateModalAction::RestartNow(relaunch_path) => {
                self.general.flush(&self.settings_store);
                for tab in &mut self.tabs {
                    if let TabMode::Connected(sess) = &mut tab.mode {
                        sess.save_char_settings();
                        sess.disconnect();
                    }
                }
                match crate::updater::install::relaunch_binary(&relaunch_path) {
                    Ok(()) => {
                        self.suppress_close_confirm = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(err) => {
                        self.modals.update_checker.install_phase =
                            crate::updater::UpdateInstallPhase::Failed(err);
                    }
                }
            }
            crate::updater::UpdateModalAction::None => {}
        }

        // Top-left floating Character Hover Preview Card (works over main chat and Character Search)
        let mut hover_card_shown = false;
        if self.modals.media_lightbox_url.is_none()
            && matches!(
                self.modals.active,
                ActiveModal::None | ActiveModal::CharacterSearch
            )
        {
            if let Some((hovered_name, source_order, hover_hint)) = get_hovered_character(ctx) {
                let tab = &mut self.tabs[self.active_tab_idx];
                if let TabMode::Connected(sess) = &tab.mode {
                    render_character_hover_card(
                        ctx,
                        &hovered_name,
                        source_order,
                        hover_hint,
                        sess,
                        &self.memos,
                        &self.general,
                        palette,
                        &mut self.images,
                        &mut tab.ui.revealed_spoilers,
                    );
                    hover_card_shown = true;
                }
            }
        }
        if !hover_card_shown {
            clear_hover_card_overlay(ctx);
        }
    }
}
