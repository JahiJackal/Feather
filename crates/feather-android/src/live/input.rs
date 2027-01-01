use super::*;
impl Live {
    pub fn finish(&mut self, prompt: Prompt, value: &str) {
        let session = self.session.clone();
        let mut guard = session.lock().unwrap();
        let Session { chat, settings, .. } = &mut *guard;
        if let Some(picker) = &mut self.picker {
            picker.input(&prompt, value, &mut self.library, settings);
            return;
        }
        if let Some(payload) = value.strip_prefix('E') {
            self.start_picker(chat, &prompt, payload);
            return;
        }
        match prompt {
            Prompt::Message { key, is_ad, .. } => {
                let Some(text) = value.strip_prefix('S').or_else(|| value.strip_prefix('D')) else {
                    return;
                };
                let active = chat.selected_key == key;
                let Some(conv) = chat.conversation_mut(&key) else {
                    self.notice = "Conversation closed. Nothing was sent.".into();
                    return;
                };
                if is_ad {
                    conv.entered_ad = text.into();
                } else {
                    conv.entered_chat = text.into();
                }
                let mode_matches = conv.is_sending_ads == is_ad;
                if value.starts_with('D') {
                    if !is_ad && chat.status == ConnectionStatus::Connected {
                        chat.notify_pm_input_changed(&key);
                    }
                } else if value.starts_with('S')
                    && active
                    && mode_matches
                    && chat.status == ConnectionStatus::Connected
                {
                    if is_ad {
                        match chat.post_ad(&key, settings) {
                            fchat_core::AdPostOutcome::Sent => {
                                self.notice = "Ad submitted.".into();
                                self.scroll = true;
                            }
                            fchat_core::AdPostOutcome::Queued => {
                                self.notice = "Ad queued for delivery.".into();
                            }
                            fchat_core::AdPostOutcome::Blocked(err) => {
                                self.notice = err;
                            }
                            fchat_core::AdPostOutcome::Uncertain(err) => {
                                self.notice = format!("Delivery uncertain: {err}");
                            }
                        }
                    } else {
                        chat.send_input(&key, settings);
                        self.scroll = true;
                    }
                } else if value.starts_with('S') {
                    chat.flush_drafts();
                    self.notice = "Not sent. Your draft was kept.".into();
                }
            }
            Prompt::ChannelCommand { key, .. } => {
                if let Some(text) = value.strip_prefix('D') {
                    self.channel_cmd = text.into();
                } else if let Some(text) = value.strip_prefix('S') {
                    self.channel_cmd = text.into();
                    if chat.selected_key == key {
                        match chat.run_channel_command(&key, text, settings) {
                            Ok(()) => {
                                self.channel_cmd.clear();
                                self.channel_cmd_open = false;
                            }
                            Err(err) => {
                                self.notice = err;
                            }
                        }
                    }
                }
            }
            Prompt::AdSearch(_) => {
                if let Some(text) = value.strip_prefix('S').or_else(|| value.strip_prefix('D')) {
                    self.ads.filter_query = text.into();
                }
            }
            Prompt::AdBody(_) => {
                if let Some(text) = value.strip_prefix('D').or_else(|| value.strip_prefix('S')) {
                    self.ads.set_editor_body(text.into());
                }
            }
            Prompt::AdTags(_) => {
                if let Some(text) = value.strip_prefix('D').or_else(|| value.strip_prefix('S')) {
                    self.ads.set_editor_tags(text.into());
                }
            }
            Prompt::CampaignName(_) => {
                if let Some(text) = value.strip_prefix('D').or_else(|| value.strip_prefix('S')) {
                    self.ads.set_campaign_name(text.into());
                }
            }
            prompt @ (Prompt::Members { .. } | Prompt::Highlights { .. }) => {
                if self.screen == Screen::Feed {
                    self.tools.finish(chat, &prompt, value);
                }
            }
            Prompt::StatusMessage(_) => {
                if let Some(text) = value.strip_prefix('D') {
                    self.status_editor.message = text.into();
                } else if let Some(text) = value.strip_prefix('S') {
                    self.status_editor.message = text.into();
                    self.apply_status(chat);
                }
            }
            Prompt::Memo(_) => {
                if let Some(text) = value.strip_prefix('D') {
                    self.profile.memo_draft = text.into();
                } else if let Some(text) = value.strip_prefix('S') {
                    self.profile.memo_draft = text.into();
                    if let Some(ctx) = self.ctx.clone() {
                        self.profile.save_memo(ctx);
                    }
                }
            }
            Prompt::Private => {
                if let Some(name) = value.strip_prefix('S').map(str::trim) {
                    if name.is_empty()
                        || name == CONSOLE_KEY
                        || name.starts_with('#')
                        || name.eq_ignore_ascii_case(&chat.own_character)
                    {
                        self.notice = "Choose another character.".into();
                        return;
                    }
                    let key = chat.ensure_private_conversation(name);
                    self.select(chat, &key);
                }
            }
            Prompt::Search(index, _) => {
                if let Some(text) = value.strip_prefix('S') {
                    self.search.queries[index] = text.into();
                }
            }
            Prompt::People(_) => {
                if let Some(query) = value.strip_prefix('S') {
                    self.people_query = query.trim().to_lowercase();
                }
            }
            Prompt::Filter(_) => {
                if let Some(query) = value.strip_prefix('S') {
                    self.query = query.trim().to_lowercase();
                }
            }
            _ => {}
        }
    }
}
