use super::ChatSession;
use fchat_protocol::ChannelMode;
use fchat_storage::sync_pins::SyncUpdate;

impl ChatSession {
    pub fn apply_sync_update(&mut self, update: &SyncUpdate) {
        if update.drafts_changed(&self.own_character) {
            self.refresh_synced_drafts();
        }
        if let Some(state) = &mut self.preferences {
            update.apply_character(&self.own_character, &mut state.get_mut().unwrap().saved);
        }
        let old_modes = self.char_settings.channel_modes.clone();
        if !update.apply_character(&self.own_character, &mut self.char_settings) {
            return;
        }
        for partner in self.char_settings.pinned_private.clone() {
            self.ensure_private_conversation(&partner);
        }
        self.apply_private_order();
        self.apply_channel_order();
        for conv in &mut self.channel_convs {
            let mode = self.char_settings.channel_modes.get(&conv.key);
            if old_modes.get(&conv.key) == mode {
                continue;
            }
            // A saved display preference only applies in mixed channels.
            let server = conv
                .channel_id
                .as_ref()
                .and_then(|id| self.channels.get(&id.to_lowercase()));
            if server.is_none_or(|c| c.mode == ChannelMode::Both) {
                conv.view_mode = mode.copied().unwrap_or(ChannelMode::Both);
            }
        }
        self.save_char_settings();
    }
}
