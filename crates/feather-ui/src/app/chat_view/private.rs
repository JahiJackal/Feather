use super::sidebar;
use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::icons::{header_icon_button, IconKind};
use crate::modals::{ActiveModal, ModalAction};
use crate::sidebar_list::{render_pm_card, PmRowEvent, SidebarDragKind, SidebarDragTracker};
use egui::{RichText, Vec2};
use fchat_core::UnreadState;
use fchat_storage::ChannelGroup;
use std::collections::HashSet;
use uuid::Uuid;

impl ChatView<'_> {
    pub(super) fn private_messages(
        &mut self,
        ui: &mut egui::Ui,
        drag_tracker: &mut SidebarDragTracker,
        changes: &mut sidebar::SidebarChanges,
    ) {
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let modals = &mut *self.modals;
        let actions = &mut self.actions;
        let ChatUi {
            new_pm_group_name,
            show_new_pm_group_input,
            ..
        } = &mut *self.chat_ui;
        // PMs Header (fixed single-row height; reserves buttons first so label never touches them)
        let compact = general.is_compact_ui();
        let pm_hdr_w = ui.available_width();
        ui.allocate_ui_with_layout(
            Vec2::new(pm_hdr_w, if compact { 18.0 } else { 22.0 }),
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
                    "New Private Message",
                )
                .clicked()
                {
                    modals.active = ActiveModal::AddPmPartner;
                }
                if header_icon_button(
                    ui,
                    IconKind::FolderPlus,
                    None,
                    *show_new_pm_group_input,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.button_hover_bg(),
                    palette.accent,
                    "Create PM Folder",
                )
                .clicked()
                {
                    *show_new_pm_group_input = !*show_new_pm_group_input;
                }
                let pm_count = sess.private_convs.len();
                let pm_title = if ui.available_width() < 130.0 {
                    format!("PMs ({pm_count})")
                } else {
                    format!("Private Messages ({pm_count})")
                };
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(pm_title)
                                .small()
                                .strong()
                                .color(palette.text_muted),
                        )
                        .truncate()
                        .selectable(false),
                    )
                    .on_hover_text(format!("Private Messages ({pm_count})"));
                });
            },
        );

        if *show_new_pm_group_input {
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(new_pm_group_name)
                        .hint_text("Folder name")
                        .desired_width(130.0),
                );
                let submit = ui.small_button("Add").clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if submit && !new_pm_group_name.trim().is_empty() {
                    sess.char_settings.pm_groups.push(ChannelGroup {
                        id: Uuid::new_v4().to_string(),
                        name: new_pm_group_name.trim().to_string(),
                        collapsed: false,
                        channels: Vec::new(),
                    });
                    sess.save_char_settings();
                    new_pm_group_name.clear();
                    *show_new_pm_group_input = false;
                }
            });
        }

        let mut grouped_pm_partners: HashSet<String> = HashSet::new();
        let pm_groups_snapshot = sess.char_settings.pm_groups.clone();

        let chars_pm = sess.characters_read();
        // PM Folders
        for grp in &pm_groups_snapshot {
            for pname in &grp.channels {
                grouped_pm_partners.insert(pname.to_lowercase());
            }
            let mut member_count = 0usize;
            let mut folder_unread = UnreadState::None;
            let mut folder_unread_count = 0usize;
            for pm in &sess.private_convs {
                let partner = pm.partner.as_deref().unwrap_or(&pm.name);
                if grp.channels.iter().any(|g| g.eq_ignore_ascii_case(partner)) {
                    member_count += 1;
                    folder_unread_count += pm.unread_count;
                    folder_unread = match (folder_unread, pm.unread) {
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
                SidebarDragKind::PrivateFolder,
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
                    changes.private.toggle_collapse = Some(grp.id.clone());
                }
                crate::chat::sidebar_folders::FolderHeaderEvent::Rename(new_name) => {
                    changes.private.rename = Some((grp.id.clone(), new_name));
                }
                crate::chat::sidebar_folders::FolderHeaderEvent::Delete => {
                    changes.private.delete = Some(grp.id.clone());
                }
                crate::chat::sidebar_folders::FolderHeaderEvent::None => {}
            }

            if !grp.collapsed {
                ui.scope(|ui| {
                    ui.spacing_mut().indent = if compact { 5.0 } else { 8.0 };
                    ui.indent(format!("pm_grp_body:{}", grp.id), |ui| {
                        for pm in &sess.private_convs {
                            let partner = pm.partner.as_deref().unwrap_or(&pm.name);
                            if !grp.channels.iter().any(|g| g.eq_ignore_ascii_case(partner)) {
                                continue;
                            }
                            let is_sel = sess.selected_key == pm.key;
                            let ch_opt = chars_pm.get(&partner.to_lowercase());
                            let is_pinned = sess
                                .char_settings
                                .pinned_private
                                .iter()
                                .any(|p| p.eq_ignore_ascii_case(partner));

                            match render_pm_card(
                                ui,
                                &pm.key,
                                partner,
                                &pm.name,
                                ch_opt,
                                is_sel,
                                is_pinned,
                                pm.unread,
                                pm.unread_count,
                                pm.typing_status,
                                general.mark_awaiting_reply && pm.awaiting_reply(),
                                general,
                                palette,
                                images,
                                &pm_groups_snapshot,
                                Some(grp.id.clone()),
                                drag_tracker,
                            ) {
                                PmRowEvent::Select => changes.select_key = Some(pm.key.clone()),
                                PmRowEvent::Close => changes.close_key = Some(pm.key.clone()),
                                PmRowEvent::TogglePin => {
                                    changes.private.toggle_pin = Some(partner.to_string())
                                }
                                PmRowEvent::OpenProfile => {
                                    actions.push(ModalAction::OpenProfile(partner.to_string()));
                                }
                                PmRowEvent::MoveToGroup(gid) => {
                                    changes.private.assign = Some((Some(gid), partner.to_string()));
                                }
                                PmRowEvent::RemoveFromGroup => {
                                    changes.private.assign = Some((None, partner.to_string()));
                                }
                                PmRowEvent::None => {}
                            }
                        }
                    });
                });
            }
        }

        // Ungrouped PMs
        for pm in &sess.private_convs {
            let partner = pm.partner.as_deref().unwrap_or(&pm.name);
            if grouped_pm_partners.contains(&partner.to_lowercase()) {
                continue;
            }
            let is_sel = sess.selected_key == pm.key;
            let ch_opt = chars_pm.get(&partner.to_lowercase());
            let is_pinned = sess
                .char_settings
                .pinned_private
                .iter()
                .any(|p| p.eq_ignore_ascii_case(partner));

            match render_pm_card(
                ui,
                &pm.key,
                partner,
                &pm.name,
                ch_opt,
                is_sel,
                is_pinned,
                pm.unread,
                pm.unread_count,
                pm.typing_status,
                general.mark_awaiting_reply && pm.awaiting_reply(),
                general,
                palette,
                images,
                &pm_groups_snapshot,
                None,
                drag_tracker,
            ) {
                PmRowEvent::Select => changes.select_key = Some(pm.key.clone()),
                PmRowEvent::Close => changes.close_key = Some(pm.key.clone()),
                PmRowEvent::TogglePin => changes.private.toggle_pin = Some(partner.to_string()),
                PmRowEvent::OpenProfile => {
                    actions.push(ModalAction::OpenProfile(partner.to_string()));
                }
                PmRowEvent::MoveToGroup(gid) => {
                    changes.private.assign = Some((Some(gid), partner.to_string()));
                }
                PmRowEvent::RemoveFromGroup => {
                    changes.private.assign = Some((None, partner.to_string()));
                }
                PmRowEvent::None => {}
            }
        }
        drop(chars_pm);
    }
}
