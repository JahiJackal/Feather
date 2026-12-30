use super::sidebar;
use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::icons::{header_icon_button, IconKind};
use crate::modals::ActiveModal;
use crate::sidebar_list::{
    render_channel_row, ChannelRowEvent, SidebarDragKind, SidebarDragTracker,
};
use egui::{RichText, Vec2};
use fchat_core::UnreadState;
use fchat_storage::ChannelGroup;
use std::collections::HashSet;
use uuid::Uuid;

impl ChatView<'_> {
    pub(super) fn channels(
        &mut self,
        ui: &mut egui::Ui,
        drag_tracker: &mut SidebarDragTracker,
        changes: &mut sidebar::SidebarChanges,
    ) {
        let sess = &mut *self.sess;
        let palette = self.palette;
        let modals = &mut *self.modals;
        let ChatUi {
            new_group_name,
            show_new_group_input,
            ..
        } = &mut *self.chat_ui;
        let compact = self.general.is_compact_ui();
        ui.add_space(if compact { 3.0 } else { 8.0 });
        // Channels Header (fixed single-row height; reserves buttons first so label never touches them)
        let ch_hdr_w = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(ch_hdr_w, if compact { 18.0 } else { 22.0 }),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if header_icon_button(
                    ui,
                    IconKind::Plus,
                    None,
                    false,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.button_hover_bg(),
                    palette.accent,
                    "Browse / Join Channels",
                )
                .clicked()
                {
                    modals.chan_next_refresh = None;
                    modals.active = ActiveModal::ChannelBrowser;
                }
                if header_icon_button(
                    ui,
                    IconKind::FolderPlus,
                    None,
                    *show_new_group_input,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.button_hover_bg(),
                    palette.accent,
                    "Create Channel Folder",
                )
                .clicked()
                {
                    *show_new_group_input = !*show_new_group_input;
                }
                let ch_count = sess.channel_convs.len();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Channels ({ch_count})"))
                                .small()
                                .strong()
                                .color(palette.text_muted),
                        )
                        .truncate()
                        .selectable(false),
                    )
                    .on_hover_text(format!("Channels ({ch_count})"));
                });
            },
        );

        if *show_new_group_input {
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(new_group_name)
                        .hint_text("Folder name")
                        .desired_width(130.0),
                );
                let submit = ui.small_button("Add").clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if submit && !new_group_name.trim().is_empty() {
                    sess.char_settings.channel_groups.push(ChannelGroup {
                        id: Uuid::new_v4().to_string(),
                        name: new_group_name.trim().to_string(),
                        collapsed: false,
                        channels: Vec::new(),
                    });
                    sess.save_char_settings();
                    new_group_name.clear();
                    *show_new_group_input = false;
                }
            });
        }

        let mut grouped_ids: HashSet<String> = HashSet::new();
        let groups_snapshot = sess.char_settings.channel_groups.clone();

        // Channel Folders
        for grp in &groups_snapshot {
            for cid in &grp.channels {
                grouped_ids.insert(cid.to_lowercase());
            }
            let mut member_count = 0usize;
            let mut folder_unread = UnreadState::None;
            let mut folder_unread_count = 0usize;
            for ch in &sess.channel_convs {
                let cid = ch.channel_id.as_deref().unwrap_or("");
                if grp.channels.iter().any(|g| g.eq_ignore_ascii_case(cid)) {
                    member_count += 1;
                    folder_unread_count += ch.unread_count;
                    folder_unread = match (folder_unread, ch.unread) {
                        (UnreadState::Mention, _) | (_, UnreadState::Mention) => {
                            UnreadState::Mention
                        }
                        (UnreadState::Unread, _) | (_, UnreadState::Unread) => UnreadState::Unread,
                        _ => UnreadState::None,
                    };
                }
            }

            match crate::chat::sidebar_folders::render_sidebar_folder_header(
                ui,
                SidebarDragKind::ChannelFolder,
                &grp.id,
                &grp.name,
                grp.collapsed,
                member_count,
                folder_unread,
                folder_unread_count,
                palette,
                drag_tracker,
            ) {
                crate::chat::sidebar_folders::FolderHeaderEvent::ToggleCollapse => {
                    changes.channels.toggle_collapse = Some(grp.id.clone());
                }
                crate::chat::sidebar_folders::FolderHeaderEvent::Rename(new_name) => {
                    changes.channels.rename = Some((grp.id.clone(), new_name));
                }
                crate::chat::sidebar_folders::FolderHeaderEvent::Delete => {
                    changes.channels.delete = Some(grp.id.clone());
                }
                crate::chat::sidebar_folders::FolderHeaderEvent::None => {}
            }

            if !grp.collapsed {
                ui.scope(|ui| {
                    ui.spacing_mut().indent = if compact { 5.0 } else { 8.0 };
                    ui.indent(format!("ch_grp_body:{}", grp.id), |ui| {
                        for ch in &sess.channel_convs {
                            let cid = ch.channel_id.as_deref().unwrap_or("");
                            if grp.channels.iter().any(|g| g.eq_ignore_ascii_case(cid)) {
                                let is_sel = sess.selected_key == ch.key;
                                let is_pinned = sess
                                    .char_settings
                                    .pinned_channels
                                    .iter()
                                    .any(|p| p.eq_ignore_ascii_case(cid));
                                let ev = render_channel_row(
                                    ui,
                                    &ch.key,
                                    &ch.name,
                                    is_sel,
                                    is_pinned,
                                    ch.unread,
                                    ch.unread_count,
                                    ch.ad_runner.active,
                                    palette,
                                    &groups_snapshot,
                                    Some(grp.id.clone()),
                                    drag_tracker,
                                );
                                match ev {
                                    ChannelRowEvent::Select => {
                                        changes.select_key = Some(ch.key.clone())
                                    }
                                    ChannelRowEvent::Close => {
                                        changes.close_key = Some(ch.key.clone())
                                    }
                                    ChannelRowEvent::TogglePin => {
                                        changes.channels.toggle_pin = Some(cid.to_string())
                                    }
                                    ChannelRowEvent::MoveToGroup(gid) => {
                                        changes.channels.assign = Some((Some(gid), cid.to_string()))
                                    }
                                    ChannelRowEvent::RemoveFromGroup => {
                                        changes.channels.assign = Some((None, cid.to_string()))
                                    }
                                    ChannelRowEvent::None => {}
                                }
                            }
                        }
                    });
                });
            }
        }

        // Ungrouped Channels
        for ch in &sess.channel_convs {
            let cid = ch.channel_id.as_deref().unwrap_or("");
            if grouped_ids.contains(&cid.to_lowercase()) {
                continue;
            }
            let is_sel = sess.selected_key == ch.key;
            let is_pinned = sess
                .char_settings
                .pinned_channels
                .iter()
                .any(|p| p.eq_ignore_ascii_case(cid));
            let ev = render_channel_row(
                ui,
                &ch.key,
                &ch.name,
                is_sel,
                is_pinned,
                ch.unread,
                ch.unread_count,
                ch.ad_runner.active,
                palette,
                &groups_snapshot,
                None,
                drag_tracker,
            );
            match ev {
                ChannelRowEvent::Select => changes.select_key = Some(ch.key.clone()),
                ChannelRowEvent::Close => changes.close_key = Some(ch.key.clone()),
                ChannelRowEvent::TogglePin => changes.channels.toggle_pin = Some(cid.to_string()),
                ChannelRowEvent::MoveToGroup(gid) => {
                    changes.channels.assign = Some((Some(gid), cid.to_string()))
                }
                ChannelRowEvent::RemoveFromGroup => {
                    changes.channels.assign = Some((None, cid.to_string()))
                }
                ChannelRowEvent::None => {}
            }
        }
    }
}
