//! Pixel-locked scroll anchoring, zero-flicker bottom-pinning, and per-tab conversation-switch
//! scroll/focus tracking for chat feeds.

use fchat_core::ConversationKind;

#[derive(Clone, Copy)]
struct SavedScrollAnchor {
    msg_id: u64,
    rel_y: f32,
}

#[derive(Clone, Copy)]
struct SavedBottomLock {
    at_bottom: bool,
    last_offset_y: f32,
}

/// Pixel-locked scroll anchoring & bottom-pinning for chat feeds.
///
/// - When pinned to the bottom (`at_bottom == true`), keeps the feed glued to `max_scroll_y`
///   across window resizes, tab switches, and embed/BBCode reflows by compensating `state.offset.y`
///   and calling `ctx.request_discard(...)` whenever the offset actually painted on this pass
///   differs from the target offset, so the intermediate frame is never painted.
/// - When scrolled up reading older messages, compensates `ScrollArea` offset whenever content
///   above the viewport changes height so the visible message stays rock-solid in place.
pub struct ScrollAnchorTracker {
    key: egui::Id,
    bottom_key: egui::Id,
    prev: Option<SavedScrollAnchor>,
    prev_bottom: SavedBottomLock,
    content_origin_y: f32,
    anchor_delta: Option<f32>,
    next_anchor: Option<SavedScrollAnchor>,
    viewport_top_y: f32,
}

impl ScrollAnchorTracker {
    pub fn begin(
        ctx: &egui::Context,
        own_character: &str,
        conv_key: &str,
        content_origin_y: f32,
        viewport_top_y: f32,
    ) -> Self {
        let key = egui::Id::new(("chat_scroll_anchor", own_character, conv_key));
        let bottom_key = egui::Id::new(("chat_scroll_bottom_lock", own_character, conv_key));
        Self::from_keys(ctx, key, bottom_key, content_origin_y, viewport_top_y)
    }

    pub fn begin_scoped(
        ctx: &egui::Context,
        id: egui::Id,
        content_origin_y: f32,
        viewport_top_y: f32,
    ) -> Self {
        Self::from_keys(
            ctx,
            id.with("anchor"),
            id.with("bottom"),
            content_origin_y,
            viewport_top_y,
        )
    }

    fn from_keys(
        ctx: &egui::Context,
        key: egui::Id,
        bottom_key: egui::Id,
        content_origin_y: f32,
        viewport_top_y: f32,
    ) -> Self {
        let prev = ctx.data(|d| d.get_temp::<SavedScrollAnchor>(key));
        let prev_bottom = ctx.data(|d| {
            d.get_temp::<SavedBottomLock>(bottom_key)
                .unwrap_or(SavedBottomLock {
                    at_bottom: true,
                    last_offset_y: 0.0,
                })
        });
        Self {
            key,
            bottom_key,
            prev,
            prev_bottom,
            content_origin_y,
            anchor_delta: None,
            next_anchor: None,
            viewport_top_y,
        }
    }

    pub fn previous_id(&self) -> Option<u64> {
        self.prev.map(|a| a.msg_id)
    }

    pub fn scrolled_up(&self, offset: f32, max: f32) -> bool {
        offset + 1.0 < self.prev_bottom.last_offset_y && offset + 1.0 < max
    }

    /// Call around each rendered message group with its first message ID and screen-space top/bottom Y.
    pub fn observe_group(&mut self, msg_id: u64, top_y: f32, bottom_y: f32) {
        let rel_y = top_y - self.content_origin_y;
        if let Some(prev) = self.prev {
            if prev.msg_id == msg_id {
                self.anchor_delta = Some(rel_y - prev.rel_y);
            }
        }
        // Pick the first group intersecting or below the top edge of the viewport as next frame's anchor
        if self.next_anchor.is_none() && bottom_y > self.viewport_top_y + 2.0 {
            self.next_anchor = Some(SavedScrollAnchor { msg_id, rel_y });
        }
    }

    /// Apply zero-flicker bottom-pinning or scroll-up anchor compensation.
    /// Returns `true` when the viewport is settled at the bottom on this pass.
    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        self,
        ctx: &egui::Context,
        scroll_id: egui::Id,
        mut state: egui::scroll_area::State,
        inner_rect_top_y: f32,
        max_scroll_y: f32,
        dist_from_bottom: f32,
        force_scroll_bottom: bool,
    ) -> bool {
        // Actual scroll offset that `ScrollArea::begin` used to paint this pass.
        // Note: `ScrollArea::end` updates `state.offset.y` for `stick_to_bottom(true)` AFTER
        // painting without calling `request_discard`, so comparing only `state.offset.y` would
        // let a mispositioned frame paint to screen before snapping on the next frame.
        let rendered_offset_y = (inner_rect_top_y - self.content_origin_y).max(0.0);

        // Detect intentional upward scrolling by the user (wheel up, scrollbar drag, PageUp)
        // vs. passive content growth (window resize, embed load, new message arriving).
        let user_scrolled_up = self.scrolled_up(state.offset.y, max_scroll_y);
        let stay_pinned_bottom = force_scroll_bottom
            || (!user_scrolled_up && (self.prev_bottom.at_bottom || dist_from_bottom <= 18.0));

        if stay_pinned_bottom {
            let target_y = max_scroll_y.max(0.0);
            ctx.data_mut(|d| d.remove::<SavedScrollAnchor>(self.key));
            if (target_y - state.offset.y).abs() > 0.5 {
                state.offset.y = target_y;
                state.store(ctx, scroll_id);
            }
            let needs_discard = (target_y - rendered_offset_y).abs() > 0.5;
            if needs_discard {
                ctx.request_discard("snap chat scroll to bottom");
            }
            ctx.data_mut(|d| {
                d.insert_temp(
                    self.bottom_key,
                    SavedBottomLock {
                        at_bottom: true,
                        last_offset_y: target_y,
                    },
                )
            });
            return !needs_discard;
        }

        // Scrolled up reading older messages: keep the anchor message locked in place.
        if let Some(delta) = self.anchor_delta {
            if delta.abs() > 0.5 {
                state.offset.y = (state.offset.y + delta).clamp(0.0, max_scroll_y.max(0.0));
                state.store(ctx, scroll_id);
                ctx.request_discard("scroll anchor compensation");
                ctx.data_mut(|d| {
                    d.insert_temp(
                        self.bottom_key,
                        SavedBottomLock {
                            at_bottom: false,
                            last_offset_y: state.offset.y,
                        },
                    );
                    if let Some(prev) = self.prev {
                        d.insert_temp(
                            self.key,
                            SavedScrollAnchor {
                                msg_id: prev.msg_id,
                                rel_y: prev.rel_y + delta,
                            },
                        );
                    }
                });
                return false;
            }
        }

        ctx.data_mut(|d| {
            d.insert_temp(
                self.bottom_key,
                SavedBottomLock {
                    at_bottom: false,
                    last_offset_y: state.offset.y,
                },
            );
            if let Some(next) = self.next_anchor {
                d.insert_temp(self.key, next);
            } else {
                d.remove::<SavedScrollAnchor>(self.key);
            }
        });
        false
    }
}

/// Track conversation switches for a tab.
/// When switching into a DM or channel, schedules scrolling to the most recent message and focusing the chat input.
pub fn track_conversation_switch(
    ctx: &egui::Context,
    own_character: &str,
    conv_key: &str,
    conv_kind: ConversationKind,
) {
    let last_key_id = egui::Id::new(("chat_last_conv_key", own_character));
    let prev: Option<String> = ctx.data(|d| d.get_temp(last_key_id));
    if prev.as_deref() != Some(conv_key) {
        ctx.data_mut(|d| d.insert_temp(last_key_id, conv_key.to_string()));
        if matches!(
            conv_kind,
            ConversationKind::Private | ConversationKind::Channel
        ) {
            request_scroll_to_bottom(ctx, own_character, conv_key, 2);
            let focus_id = egui::Id::new(("chat_pending_input_focus", own_character));
            ctx.data_mut(|d| d.insert_temp(focus_id, conv_key.to_string()));
        }
    }
}

/// Request that the chat feed `ScrollArea` snap to the bottom for up to `frames` fallback frames.
pub fn request_scroll_to_bottom(
    ctx: &egui::Context,
    own_character: &str,
    conv_key: &str,
    frames: u8,
) {
    let id = egui::Id::new(("chat_scroll_bottom_frames", own_character, conv_key));
    ctx.data_mut(|d| d.insert_temp(id, frames));
    ctx.request_repaint();
}

/// Check whether a scroll-to-bottom snap is pending for this conversation without consuming it.
pub fn has_scroll_to_bottom(ctx: &egui::Context, own_character: &str, conv_key: &str) -> bool {
    let id = egui::Id::new(("chat_scroll_bottom_frames", own_character, conv_key));
    ctx.data(|d| d.get_temp::<u8>(id).unwrap_or(0)) > 0
}

/// Finalize a pending scroll-to-bottom request after `ScrollAnchorTracker::finish`:
/// - When settled at the bottom on this pass, clear immediately (no extra repaint).
/// - When the pass is being discarded for an immediate same-frame re-run, keep the flag intact.
/// - Only if `max_passes` prevented discarding, decrement the fallback counter and repaint once.
pub fn settle_scroll_to_bottom(
    ctx: &egui::Context,
    own_character: &str,
    conv_key: &str,
    settled_at_bottom: bool,
) {
    let id = egui::Id::new(("chat_scroll_bottom_frames", own_character, conv_key));
    let remaining: u8 = ctx.data(|d| d.get_temp(id).unwrap_or(0));
    if remaining == 0 {
        return;
    }
    if settled_at_bottom {
        ctx.data_mut(|d| d.remove::<u8>(id));
    } else if !ctx.will_discard() {
        let next = remaining.saturating_sub(1);
        ctx.data_mut(|d| {
            if next == 0 {
                d.remove::<u8>(id);
            } else {
                d.insert_temp(id, next);
            }
        });
        if next > 0 {
            ctx.request_repaint();
        }
    }
}

/// If a DM or channel was just opened/switched to and no modal is blocking input, focus its chat input box.
pub fn apply_pending_input_focus(
    ctx: &egui::Context,
    own_character: &str,
    conv_key: &str,
    conv_kind: ConversationKind,
    modal_open: bool,
    text_edit_id: egui::Id,
) {
    if modal_open
        || !matches!(
            conv_kind,
            ConversationKind::Private | ConversationKind::Channel
        )
    {
        return;
    }
    let focus_id = egui::Id::new(("chat_pending_input_focus", own_character));
    let pending: Option<String> = ctx.data(|d| d.get_temp(focus_id));
    if pending.as_deref() == Some(conv_key) {
        ctx.memory_mut(|m| m.request_focus(text_edit_id));
        ctx.data_mut(|d| d.remove::<String>(focus_id));
    }
}
