use super::{Live, Screen};

impl Live {
    /// Consume one navigation layer. At the chat root Android backgrounds the task.
    pub(crate) fn back(&mut self, ctx: &egui::Context) -> bool {
        if let Some(picker) = &mut self.picker {
            if !picker.back() {
                self.picker = None;
            }
        } else if self.upload.as_ref().is_some_and(|u| u.dismissible()) {
            self.upload = None;
        } else if self.conv_menu.take().is_some() {
            return true;
        } else if self.screen == Screen::Profile && self.profile.dismiss_overlay() {
            return true;
        } else if self.screen == Screen::Ads && self.ads.back() {
            return true;
        } else if self.screen == Screen::Feed && self.channel_cmd_open {
            self.channel_cmd_open = false;
            return true;
        } else if self.screen == Screen::Feed && self.tools.back(ctx) {
            return true;
        } else if self.screen == Screen::Search && self.search.back() {
            return true;
        } else if self.new_pm {
            self.new_pm = false;
        } else if self.screen == Screen::Chats {
            return false;
        } else {
            let session = self.session.clone();
            let mut guard = session.lock().unwrap();
            self.notice.clear();
            self.go_back(&mut guard.chat, ctx);
        }
        true
    }
}
