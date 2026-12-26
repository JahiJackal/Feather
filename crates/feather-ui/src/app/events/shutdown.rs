use crate::app::tabs::TabMode;
use crate::app::FeatherApp;
use crate::modals::ActiveModal;

pub(in crate::app) enum Shutdown<'a> {
    Quit,
    Update(&'a std::path::Path),
    #[cfg(all(windows, not(feature = "portable")))]
    Install,
}

impl FeatherApp {
    fn commit_open_settings(&mut self) {
        if matches!(
            self.modals.active,
            ActiveModal::Settings | ActiveModal::ProfileMetadata
        ) {
            self.modals.apply_settings_edits(&mut self.general);
            self.sync_log_store();
        }
    }

    pub(in crate::app) fn request_quit(&mut self) {
        self.commit_open_settings();
        self.modals.active = ActiveModal::ConfirmQuit;
    }

    pub(in crate::app) fn shutdown(&mut self, ctx: &egui::Context, action: Shutdown<'_>) {
        if self.suppress_close_confirm {
            return;
        }
        self.commit_open_settings();
        self.general.flush(&self.settings_store);
        for tab in &mut self.tabs {
            if let TabMode::Connected(sess) = &mut tab.mode {
                sess.save_char_settings();
                sess.flush_drafts();
            }
        }
        // Setup waits for this process. Keep every session live if spawning fails.
        match action {
            Shutdown::Quit => {}
            Shutdown::Update(path) => {
                if let Err(err) = crate::updater::install::relaunch_binary(path) {
                    self.modals.update_checker.install_phase =
                        crate::updater::UpdateInstallPhase::Failed(err);
                    return;
                }
            }
            #[cfg(all(windows, not(feature = "portable")))]
            Shutdown::Install => {
                if let Err(err) = crate::windows_setup::spawn_installer_relaunch() {
                    if let Some(info) = self.modals.windows_install_info.as_mut() {
                        info.launch_error = Some(format!("Could not open setup window: {err}"));
                    }
                    return;
                }
            }
        }
        self.suppress_close_confirm = true;
        for tab in &mut self.tabs {
            if let TabMode::Connected(sess) = &mut tab.mode {
                sess.disconnect();
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
