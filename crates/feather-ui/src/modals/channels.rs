use crate::modals::{show_centered_modal, ActiveModal, ModalStates};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea};
use fchat_core::{channel_conv_key, ChatSession};
use fchat_protocol::{ChannelMode, ClientCommand};
use std::collections::HashSet;

pub(super) fn show_channel_browser(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let mut open = true;
    show_centered_modal(
        ctx,
        "channel_browser",
        "Channel Browser",
        [640.0, 560.0],
        palette,
        &mut open,
        |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut modals.chan_tab_private,
                    false,
                    format!("Official Public ({})", sess.official_channels.len()),
                );
                ui.selectable_value(
                    &mut modals.chan_tab_private,
                    true,
                    format!("Open Private Rooms ({})", sess.open_rooms.len()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Refresh").clicked() {
                        sess.send_protocol(ClientCommand::Cha);
                        sess.send_protocol(ClientCommand::Ors);
                    }
                    let sort_lbl = if modals.chan_sort_count {
                        "Sort: Users"
                    } else {
                        "Sort: A-Z"
                    };
                    if ui.button(sort_lbl).clicked() {
                        modals.chan_sort_count = !modals.chan_sort_count;
                    }
                });
            });
            ui.add(
                egui::TextEdit::singleline(&mut modals.chan_filter)
                    .hint_text("Filter channels...")
                    .desired_width(f32::INFINITY),
            );
            ui.separator();

            let filter_low = modals.chan_filter.to_lowercase();
            let joined: HashSet<String> = sess
                .channel_convs
                .iter()
                .filter_map(|c| c.channel_id.as_ref().map(|id| id.to_lowercase()))
                .collect();

            ScrollArea::vertical().max_height(350.0).show(ui, |ui| {
                if !modals.chan_tab_private {
                    let mut rows = sess.official_channels.clone();
                    if !filter_low.is_empty() {
                        rows.retain(|c| c.name.to_lowercase().contains(&filter_low));
                    }
                    if modals.chan_sort_count {
                        rows.sort_by(|a, b| {
                            b.characters
                                .cmp(&a.characters)
                                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                        });
                    } else {
                        rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                    }
                    for ch in rows {
                        let is_joined = joined.contains(&ch.name.to_lowercase());
                        let mut checked = is_joined;
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut checked, "").changed() {
                                if checked {
                                    sess.send_protocol(ClientCommand::Jch {
                                        channel: ch.name.clone(),
                                    });
                                } else {
                                    sess.close_conversation(&channel_conv_key(&ch.name));
                                }
                            }
                            ui.label(RichText::new(&ch.name).strong());
                            ui.label(
                                RichText::new(format!(
                                    "({}) [{}]",
                                    ch.characters,
                                    ch.mode.as_str()
                                ))
                                .small()
                                .color(palette.text_muted),
                            );
                        });
                    }
                } else {
                    let mut rows = sess.open_rooms.clone();
                    if !filter_low.is_empty() {
                        rows.retain(|c| {
                            c.title.to_lowercase().contains(&filter_low)
                                || c.id.to_lowercase().contains(&filter_low)
                        });
                    }
                    if modals.chan_sort_count {
                        rows.sort_by(|a, b| {
                            b.characters
                                .cmp(&a.characters)
                                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                        });
                    } else {
                        rows.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
                    }
                    for rm in rows {
                        let is_joined = joined.contains(&rm.id.to_lowercase());
                        let mut checked = is_joined;
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut checked, "").changed() {
                                if checked {
                                    sess.send_protocol(ClientCommand::Jch {
                                        channel: rm.id.clone(),
                                    });
                                } else {
                                    sess.close_conversation(&channel_conv_key(&rm.id));
                                }
                            }
                            ui.label(RichText::new(&rm.title).strong());
                            ui.label(
                                RichText::new(format!("({})", rm.characters))
                                    .small()
                                    .color(palette.text_muted),
                            );
                        });
                    }
                }
            });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Create private room:");
                let resp = ui.text_edit_singleline(&mut modals.new_room_name);
                if (ui.button("Create").clicked()
                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))))
                    && !modals.new_room_name.trim().is_empty()
                {
                    sess.send_protocol(ClientCommand::Ccr {
                        channel: modals.new_room_name.trim().to_string(),
                    });
                    modals.new_room_name.clear();
                }
            });
        },
    );
    if !open {
        modals.active = ActiveModal::None;
    }
}

pub(super) fn show_manage_channel(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let mut open = true;
    let active = sess.active_conversation().clone();
    let Some(cid) = active.channel_id.clone() else {
        modals.active = ActiveModal::None;
        return;
    };
    let (desc, mode, is_private, owner, ops) = sess
        .channels
        .get(&cid.to_lowercase())
        .map(|c| {
            (
                c.description.clone(),
                c.mode,
                c.is_private(),
                c.owner.clone(),
                c.op_list.clone(),
            )
        })
        .unwrap_or_default();

    if modals.manage_loaded_chan != cid {
        modals.manage_loaded_chan = cid.clone();
        modals.manage_desc_draft = desc;
        modals.manage_timeout_mins = 15;
    }

    show_centered_modal(
        ctx,
        "manage_channel",
        format!("Manage Channel: {}", active.name),
        [640.0, 520.0],
        palette,
        &mut open,
        |ui| {
            ui.label(
                RichText::new(format!(
                    "Owner: {owner} | Ops: {}",
                    if ops.is_empty() {
                        "None".into()
                    } else {
                        ops.join(", ")
                    }
                ))
                .small()
                .color(palette.text_muted),
            );
            ui.separator();

            ui.label("Channel Description (BBCode):");
            egui::ScrollArea::vertical()
                .id_salt("manage_channel_desc_scroll")
                .max_height(220.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let w = ui.available_width();
                    ui.add(
                        egui::TextEdit::multiline(&mut modals.manage_desc_draft)
                            .desired_rows(10)
                            .desired_width(w),
                    );
                });
            ui.horizontal(|ui| {
                if ui.button("Save Description").clicked() {
                    sess.send_protocol(ClientCommand::Cds {
                        channel: cid.clone(),
                        description: modals.manage_desc_draft.clone(),
                    });
                }
                ui.label("Channel Mode:");
                for m in [ChannelMode::Both, ChannelMode::Chat, ChannelMode::Ads] {
                    if ui.selectable_label(mode == m, m.as_str()).clicked() {
                        sess.send_protocol(ClientCommand::Rmo {
                            channel: cid.clone(),
                            mode: m,
                        });
                    }
                }
                if is_private {
                    if ui.button("Open Room").clicked() {
                        sess.send_protocol(ClientCommand::Rst {
                            channel: cid.clone(),
                            public: true,
                        });
                    }
                    if ui.button("Close Room").clicked() {
                        sess.send_protocol(ClientCommand::Rst {
                            channel: cid.clone(),
                            public: false,
                        });
                    }
                }
            });

            ui.separator();
            ui.label(RichText::new("Moderation Actions").strong());
            ui.horizontal(|ui| {
                ui.label("Character:");
                ui.text_edit_singleline(&mut modals.manage_target_user);
                ui.label("Mins:");
                ui.add(egui::DragValue::new(&mut modals.manage_timeout_mins).range(1..=90));
            });
            let target = modals.manage_target_user.trim().to_string();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Kick").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Cku {
                        channel: cid.clone(),
                        character: target.clone(),
                    });
                }
                if ui.button("Ban").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Cbu {
                        channel: cid.clone(),
                        character: target.clone(),
                    });
                }
                if ui.button("Unban").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Cub {
                        channel: cid.clone(),
                        character: target.clone(),
                    });
                }
                if ui.button("Timeout").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Ctu {
                        channel: cid.clone(),
                        character: target.clone(),
                        length: modals.manage_timeout_mins,
                    });
                }
                if ui.button("Invite").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Ciu {
                        channel: cid.clone(),
                        character: target.clone(),
                    });
                }
                if ui.button("Op").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Coa {
                        channel: cid.clone(),
                        character: target.clone(),
                    });
                }
                if ui.button("Deop").clicked() && !target.is_empty() {
                    sess.send_protocol(ClientCommand::Cor {
                        channel: cid.clone(),
                        character: target.clone(),
                    });
                }
                if ui.button("Ban List").clicked() {
                    sess.send_protocol(ClientCommand::Cbl {
                        channel: cid.clone(),
                    });
                }
            });
        },
    );
    if !open {
        modals.manage_loaded_chan.clear();
        modals.active = ActiveModal::None;
    }
}
