use crate::fonts::discover_system_fonts;
use crate::modals::{ActiveModal, ModalStates};
use fchat_storage::{detect_horizon_data_dirs, GeneralSettings};
use std::path::PathBuf;

impl ModalStates {
    pub(crate) fn open_settings(&mut self, general: &GeneralSettings) {
        self.settings_search.clear();
        self.settings_search_focus_req = false;
        self.settings_search_target = None;
        self.theme_editor.clear_edits();
        self.hl_words_buf = general.highlight_words.join(", ");
        self.hl_users_buf = general.highlight_users.join(", ");
        self.disallowed_tags_buf = general.disallowed_tags.join(", ");
        self.custom_log_dir_buf = general
            .custom_log_dir
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.detected_horizon_dirs = detect_horizon_data_dirs();
        if self.system_fonts.is_empty() {
            self.system_fonts = discover_system_fonts();
        }
        #[cfg(windows)]
        {
            self.windows_install_info = None;
        }
        self.active = ActiveModal::Settings;
    }

    pub(crate) fn apply_settings_edits(&self, general: &mut GeneralSettings) {
        general.highlight_words = split_csv(&self.hl_words_buf);
        general.highlight_users = split_csv(&self.hl_users_buf);
        general.disallowed_tags = split_csv(&self.disallowed_tags_buf);
        let dir_trimmed = self.custom_log_dir_buf.trim();
        general.custom_log_dir = if dir_trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(dir_trimmed))
        };
    }
}

fn split_csv(s: &str) -> Vec<String> {
    s.split(',')
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_buffered_settings_before_relaunch() {
        let mut edits = ModalStates::default();
        edits.hl_words_buf = " first, , second ".into();
        edits.hl_users_buf = "Alice".into();
        edits.disallowed_tags_buf = "url, icon".into();
        edits.custom_log_dir_buf = " custom logs ".into();
        let mut settings = GeneralSettings::default();
        edits.apply_settings_edits(&mut settings);
        assert_eq!(settings.highlight_words, ["first", "second"]);
        assert_eq!(settings.highlight_users, ["Alice"]);
        assert_eq!(settings.disallowed_tags, ["url", "icon"]);
        assert_eq!(settings.custom_log_dir, Some("custom logs".into()));
        edits.custom_log_dir_buf.clear();
        edits.apply_settings_edits(&mut settings);
        assert!(settings.custom_log_dir.is_none());
    }
}
