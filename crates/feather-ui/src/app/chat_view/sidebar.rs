use super::console;
use super::ChatView;
use crate::chat::sidebar_folders::{move_item_to_group, rename_group_in_vec};
use crate::icons::{header_icon_button, IconKind};
use crate::modals::ActiveModal;
use crate::sidebar_list::{SidebarDragKind, SidebarDragTracker};
use egui::{ScrollArea, Stroke, Vec2};
use fchat_core::{ChatSession, CONSOLE_KEY};
use fchat_storage::ChannelGroup;

impl ChatView<'_> {
    pub(super) fn left(&mut self) {
        let ctx = self.ctx;
        let palette = self.palette;
        let compact = self.general.is_compact_ui();
        // ─── LEFT SIDEBAR ───────────────────────────────────────────────
        egui::SidePanel::left("feather_left_sidebar")
            .resizable(true)
            .default_width(if compact { 205.0 } else { 230.0 })
            .width_range(if compact { 165.0..=360.0 } else { 190.0..=360.0 })
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .inner_margin(egui::Margin::same(if compact { 4 } else { 8 }))
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                ui.push_id(self.modals.tab_id, |ui| {
                    self.account(ui);
                    ScrollArea::vertical().drag_to_scroll(false).show(ui, |ui| {
                        let mut drag_tracker = SidebarDragTracker::begin(ctx);
                        self.sidebar_controls(ui);
                        let mut changes = SidebarChanges::default();
                        self.private_messages(ui, &mut drag_tracker, &mut changes);
                        self.channels(ui, &mut drag_tracker, &mut changes);
                        changes.apply(self.sess, drag_tracker.finish(ctx, palette));
                    });
                })
            });
    }

    fn sidebar_controls(&mut self, ui: &mut egui::Ui) {
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let modals = &mut *self.modals;

        // Modern Console Card
        let cons_sel = sess.selected_key == CONSOLE_KEY;
        if console::render_console_card(
            ui,
            cons_sel,
            sess.console.unread,
            sess.console.unread_count,
            general,
            palette,
        )
        .clicked()
        {
            sess.select_conversation(CONSOLE_KEY);
        }

        let compact = general.is_compact_ui();
        ui.add_space(if compact { 1.5 } else { 4.0 });
        // Centered, evenly spaced global sidebar actions (below Console, above Private Messages)
        let bar_w = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(bar_w, if compact { 21.0 } else { 26.0 }),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let btn_w = if compact { 24.0_f32 } else { 30.0_f32 };
                let gap = if compact { 10.0_f32 } else { 16.0_f32 };
                let group_w = btn_w * 3.0 + gap * 2.0;
                let left_pad = ((bar_w - group_w) * 0.5).max(0.0);
                ui.spacing_mut().item_spacing.x = 0.0;
                if left_pad > 0.0 {
                    ui.add_space(left_pad);
                }
                ui.spacing_mut().item_spacing.x = gap;
                if header_icon_button(
                    ui,
                    IconKind::ArrowUpDown,
                    None,
                    false,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.button_hover_bg(),
                    palette.accent,
                    "Quick Jump (Ctrl+T)",
                )
                .clicked()
                {
                    modals.quick_jump_query.clear();
                    modals.quick_jump_focus_req = true;
                    modals.active = ActiveModal::QuickJump;
                }
                if header_icon_button(
                    ui,
                    IconKind::History,
                    None,
                    false,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.button_hover_bg(),
                    palette.accent,
                    "Recent Conversations (reopen previous PMs & channels)",
                )
                .clicked()
                {
                    modals.recent_tab = 0;
                    modals.recent_filter.clear();
                    modals.active = ActiveModal::RecentConversations;
                }
                if header_icon_button(
                    ui,
                    IconKind::CheckCheck,
                    None,
                    false,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.button_hover_bg(),
                    palette.accent,
                    "Mark All Read",
                )
                .clicked()
                {
                    sess.mark_all_read();
                }
            },
        );

        ui.add_space(if compact { 1.5 } else { 4.0 });
    }
}

#[derive(Default)]
pub(super) struct SidebarChanges {
    pub(super) select_key: Option<String>,
    pub(super) close_key: Option<String>,
    pub(super) private: GroupChanges,
    pub(super) channels: GroupChanges,
}

#[derive(Default)]
pub(super) struct GroupChanges {
    pub(super) toggle_pin: Option<String>,
    pub(super) toggle_collapse: Option<String>,
    pub(super) rename: Option<(String, String)>,
    pub(super) delete: Option<String>,
    pub(super) assign: Option<(Option<String>, String)>,
}

impl GroupChanges {
    fn apply(self, groups: &mut Vec<ChannelGroup>, pins: &mut Vec<String>) -> bool {
        let mut changed = false;
        if let Some(item) = self.toggle_pin {
            let before = pins.len();
            pins.retain(|name| !name.eq_ignore_ascii_case(&item));
            if pins.len() == before {
                pins.push(item);
            }
            changed = true;
        }
        if let Some(id) = self.toggle_collapse {
            if let Some(group) = groups.iter_mut().find(|g| g.id == id) {
                group.collapsed = !group.collapsed;
                changed = true;
            }
        }
        if let Some((id, name)) = self.rename {
            changed |= rename_group_in_vec(groups, &id, &name);
        }
        if let Some(id) = self.delete {
            let before = groups.len();
            groups.retain(|g| g.id != id);
            changed |= before != groups.len();
        }
        if let Some((id, item)) = self.assign {
            move_item_to_group(groups, id.as_deref(), &item);
            changed = true;
        }
        changed
    }
}

impl SidebarChanges {
    // Apply after both lists have released their borrows of the session.
    fn apply(self, sess: &mut ChatSession, reorder: Option<crate::sidebar_list::SidebarReorderOp>) {
        if let Some(op) = reorder {
            match op {
                crate::sidebar_list::SidebarReorderOp::Reorder {
                    kind,
                    from_key,
                    to_key,
                    insert_after,
                    target_group,
                } => match kind {
                    SidebarDragKind::Private(src_group) => {
                        if src_group != target_group {
                            if let Some(partner) = sess
                                .private_convs
                                .iter()
                                .find(|p| p.key == from_key)
                                .map(|p| p.partner.as_deref().unwrap_or(&p.name).to_string())
                            {
                                crate::chat::sidebar_folders::move_item_to_group(
                                    &mut sess.char_settings.pm_groups,
                                    target_group.as_deref(),
                                    &partner,
                                );
                                sess.save_char_settings();
                            }
                        }
                        sess.reorder_private_conversation(&from_key, &to_key, insert_after);
                    }
                    SidebarDragKind::PrivateFolder => {
                        if crate::chat::sidebar_folders::reorder_groups_vec(
                            &mut sess.char_settings.pm_groups,
                            &from_key,
                            &to_key,
                            insert_after,
                        ) {
                            sess.save_char_settings();
                        }
                    }
                    SidebarDragKind::Channel(src_group) => {
                        if src_group != target_group {
                            if let Some(cid) = sess
                                .channel_convs
                                .iter()
                                .find(|c| c.key == from_key)
                                .and_then(|c| c.channel_id.clone())
                            {
                                crate::chat::sidebar_folders::move_item_to_group(
                                    &mut sess.char_settings.channel_groups,
                                    target_group.as_deref(),
                                    &cid,
                                );
                                sess.save_char_settings();
                            }
                        }
                        sess.reorder_channel_conversation(&from_key, &to_key, insert_after);
                    }
                    SidebarDragKind::ChannelFolder => {
                        if crate::chat::sidebar_folders::reorder_groups_vec(
                            &mut sess.char_settings.channel_groups,
                            &from_key,
                            &to_key,
                            insert_after,
                        ) {
                            sess.save_char_settings();
                        }
                    }
                },
                crate::sidebar_list::SidebarReorderOp::MoveIntoFolder {
                    is_pm,
                    from_key,
                    folder_id,
                } => {
                    if is_pm {
                        if let Some(partner) = sess
                            .private_convs
                            .iter()
                            .find(|p| p.key == from_key)
                            .map(|p| p.partner.as_deref().unwrap_or(&p.name).to_string())
                        {
                            crate::chat::sidebar_folders::move_item_to_group(
                                &mut sess.char_settings.pm_groups,
                                Some(&folder_id),
                                &partner,
                            );
                            sess.save_char_settings();
                        }
                    } else if let Some(cid) = sess
                        .channel_convs
                        .iter()
                        .find(|c| c.key == from_key)
                        .and_then(|c| c.channel_id.clone())
                    {
                        crate::chat::sidebar_folders::move_item_to_group(
                            &mut sess.char_settings.channel_groups,
                            Some(&folder_id),
                            &cid,
                        );
                        sess.save_char_settings();
                    }
                }
            }
        }
        if let Some(k) = self.select_key {
            sess.select_conversation(&k);
        }
        if let Some(k) = self.close_key {
            sess.close_conversation(&k);
        }
        let settings = &mut sess.char_settings;
        let pm_changed = self
            .private
            .apply(&mut settings.pm_groups, &mut settings.pinned_private);
        let channels_changed = self
            .channels
            .apply(&mut settings.channel_groups, &mut settings.pinned_channels);
        if pm_changed || channels_changed {
            sess.save_char_settings();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_changes_apply_to_both_lists_without_crossing_over() {
        let group = ChannelGroup {
            id: "folder".into(),
            name: "original".into(),
            channels: vec![],
            collapsed: false,
        };
        let mut private = vec![group.clone()];
        let mut channels = vec![group];
        let mut pm_pins = vec!["Alice".to_owned()];
        let mut channel_pins = vec![];
        let pm = GroupChanges {
            toggle_pin: Some("alice".into()),
            assign: Some((Some("folder".into()), "Bob".into())),
            ..Default::default()
        };
        let rooms = GroupChanges {
            toggle_pin: Some("Lobby".into()),
            toggle_collapse: Some("folder".into()),
            ..Default::default()
        };
        assert!(pm.apply(&mut private, &mut pm_pins));
        assert!(rooms.apply(&mut channels, &mut channel_pins));
        assert_eq!(private[0].channels, ["Bob"]);
        assert!(!private[0].collapsed);
        assert!(channels[0].channels.is_empty());
        assert!(channels[0].collapsed);
        assert!(pm_pins.is_empty());
        assert_eq!(channel_pins, ["Lobby"]);
        assert!(!GroupChanges::default().apply(&mut channels, &mut channel_pins));
    }
}
