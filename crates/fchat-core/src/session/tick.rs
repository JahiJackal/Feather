use super::{ChatSession, ConnectionStatus, TYPING_PAUSE_SECS};
use crate::conversation::{ChatMessage, ConversationKind, UnreadState};
use fchat_protocol::{ClientCommand, TypingStatus};
use fchat_storage::{GeneralSettings, LogMessageType};
use std::time::{Duration, Instant};

impl ChatSession {
    /// Poll incoming WebSocket events, tick timers (typing pause, queued channel joins, automated ads).
    pub fn tick(&mut self, general: &GeneralSettings, window_focused: bool) -> bool {
        self.tick_at(general, window_focused, Instant::now())
    }

    /// Tick with an explicit monotonic clock `now` (enables deterministic scheduler tests).
    pub fn tick_at(
        &mut self,
        general: &GeneralSettings,
        window_focused: bool,
        now: Instant,
    ) -> bool {
        self.autosave_drafts();
        let mut changed = false;

        // If the window & tab are focused, clear any unread highlight on the currently viewed conversation
        if window_focused && self.active_conversation().unread != UnreadState::None {
            self.active_conversation_mut().mark_read();
            changed = true;
        }

        // A lost reply must not block the remaining joins indefinitely.
        if self.pending_join.is_some()
            && self.last_join_sent.is_some_and(|t| t.elapsed() >= Duration::from_secs(10))
        {
            self.pending_join = None;
        }

        // 1. Drain incoming WebSocket events
        let mut events = Vec::new();
        if let Some(rx) = &mut self.ws_rx {
            while let Ok(evt) = rx.try_recv() {
                events.push(evt);
            }
        }
        for evt in events {
            changed = true;
            self.handle_ws_event(evt, general, window_focused);
        }

        // 2. Staggered channel auto-join queue (100ms spacing like Horizon)
        if self.status == ConnectionStatus::Connected
            && self.pending_join.is_none()
            && !self.join_queue.is_empty()
        {
            let ready = self
                .last_join_sent
                .map(|t| t.elapsed() >= Duration::from_millis(100))
                .unwrap_or(true);
            if ready {
                if let Some(chan) = self.join_queue.pop_front() {
                    self.send_protocol(ClientCommand::Jch { channel: chan });
                    changed = true;
                }
            }
        }

        // Drain queued (throttled) message sends when the post throttle allows.
        changed |= self.process_pending_sends(general);

        // 3. PM typing 5-second pause timer
        let mut pause_sends = Vec::new();
        for conv in &mut self.private_convs {
            if conv.own_typing_status == TypingStatus::Typing {
                if let Some(t) = conv.own_typing_updated_at {
                    if t.elapsed() >= Duration::from_secs(TYPING_PAUSE_SECS) {
                        conv.own_typing_status = TypingStatus::Paused;
                        if let Some(p) = &conv.partner {
                            pause_sends.push(p.clone());
                        }
                    }
                }
            }
        }
        for character in pause_sends {
            self.send_protocol(ClientCommand::Tpn {
                character,
                status: TypingStatus::Paused,
            });
            changed = true;
        }

        // 4. Automated channel ad posting campaigns
        let mut any_expired = false;
        for conv in &mut self.channel_convs {
            if conv.ad_runner.check_expired_at(now) {
                changed = true;
                any_expired = true;
            }
        }
        if any_expired {
            self.prune_finished_campaigns();
        }
        if self.status == ConnectionStatus::Connected {
            let mut due_idx = None;
            for (idx, conv) in self.channel_convs.iter().enumerate() {
                if !conv.ad_runner.is_due_at(now) {
                    continue;
                }
                if conv.ad_runner.remaining_manual_cooldown_secs_at(now) > 0 {
                    continue;
                }
                if self.channel_allows_ads_now(&conv.key).is_ok() {
                    due_idx = Some(idx);
                    break;
                }
            }
            if let Some(idx) = due_idx {
                let post_ready = self
                    .last_post_at
                    .map(|t| now.saturating_duration_since(t) >= Duration::from_millis(5000))
                    .unwrap_or(true);
                if post_ready {
                    let lfrp_flood = self.vars.lfrp_flood.max(600.0) as u64;
                    let (chan_id, raw_ad, desc) = {
                        let conv = &self.channel_convs[idx];
                        let cid = conv.channel_id.clone().unwrap_or_default();
                        let ad = conv.ad_runner.current_ad().unwrap_or("").to_string();
                        let d = self
                            .channels
                            .get(&cid.to_lowercase())
                            .map(|c| c.description.clone())
                            .unwrap_or_default();
                        (cid, ad, d)
                    };
                    match self.validate_ad_body(&raw_ad) {
                        Err(reason) => {
                            let conv = &mut self.channel_convs[idx];
                            conv.error_text = Some(format!("Auto-ad skipped: {reason}"));
                            conv.ad_runner.skip_current();
                            conv.ad_runner
                                .backoff_after_reject_at(now, Duration::from_secs(30));
                            changed = true;
                        }
                        Ok(formatted) if !chan_id.is_empty() => {
                            if self.ad_coordinator.try_claim_slot_at(now) {
                                if self.try_send_protocol(ClientCommand::Lrp {
                                    channel: chan_id.clone(),
                                    message: formatted.clone(),
                                }) {
                                    self.last_post_at = Some(now);
                                    let msg_id = self.alloc_msg_id();
                                    let msg = ChatMessage::new(
                                        msg_id,
                                        LogMessageType::Ad,
                                        self.own_character.clone(),
                                        formatted,
                                        true,
                                    );
                                    let conv = &mut self.channel_convs[idx];
                                    conv.error_text = None;
                                    conv.ad_runner.record_sent_at(now, &desc, lfrp_flood);
                                    conv.push_message(msg.clone());
                                    let key = conv.key.clone();
                                    let name = conv.name.clone();
                                    self.maybe_log(
                                        &key,
                                        &name,
                                        ConversationKind::Channel,
                                        &msg,
                                        general,
                                    );
                                    changed = true;
                                } else {
                                    let conv = &mut self.channel_convs[idx];
                                    conv.error_text = Some(
                                        "Failed to queue scheduled ad for transport; will retry later."
                                            .into(),
                                    );
                                    conv.ad_runner
                                        .backoff_after_reject_at(now, Duration::from_secs(30));
                                    changed = true;
                                }
                            }
                        }
                        Ok(_) => {}
                    }
                }
            }
        }

        changed
    }
}
