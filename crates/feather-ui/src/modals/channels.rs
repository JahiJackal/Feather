use crate::modals::{show_centered_modal, show_centered_modal_tabs, ActiveModal, ModalStates};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea};
use fchat_core::{channel_conv_key, ChatSession};
use fchat_protocol::{ChannelMode, ClientCommand};
use std::collections::HashSet;
use std::time::{Duration, Instant};

const REFRESH_INTERVAL: Duration = Duration::from_secs(60);

fn refresh_due(next: &mut Option<Instant>, now: Instant) -> (bool, Duration) {
    let deadline = next.get_or_insert(now);
    let due = now >= *deadline;
    if due {
        *deadline = now + REFRESH_INTERVAL;
    }
    (due, *deadline - now)
}

pub(super) fn show_channel_browser(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let (due, wait) = refresh_due(&mut modals.chan_next_refresh, Instant::now());
    if due {
        sess.send_protocol(ClientCommand::Cha);
        sess.send_protocol(ClientCommand::Ors);
    }
    ctx.request_repaint_after(wait);

    let mut open = true;
    let mut active_tab = usize::from(modals.chan_tab_private);
    let pub_lbl = format!("Official Public ({})", sess.official_channels.len());
    let priv_lbl = format!("Open Private Rooms ({})", sess.open_rooms.len());
    show_centered_modal_tabs(
        ctx,
        "channel_browser",
        &[pub_lbl.as_str(), priv_lbl.as_str()],
        &mut active_tab,
        [640.0, 560.0],
        palette,
        &mut open,
        |ui, tab_idx, _| {
            modals.chan_tab_private = tab_idx == 1;
            ui.vertical_centered(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut modals.chan_filter)
                        .hint_text("Filter channels...")
                        .desired_width((ui.available_width() * 0.75).min(440.0)),
                );
            });
            ui.separator();

            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                // A bottom-up row starts at its reserved height. The themed button
                // can be taller than egui's default row and would grow past the clip.
                let text_h = ui
                    .text_style_height(&egui::TextStyle::Button)
                    .max(ui.text_style_height(&egui::TextStyle::Body));
                let row_h = (text_h + 2.0 * ui.spacing().button_padding.y)
                    .max(ui.spacing().interact_size.y);
                ui.add_space(4.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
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
                    },
                );
                ui.separator();
                ui.vertical(|ui| {
                    ScrollArea::vertical()
                        .id_salt(("channel_list", tab_idx))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            channel_rows(
                                ui,
                                sess,
                                palette,
                                modals.chan_tab_private,
                                &modals.chan_filter,
                            );
                        });
                });
            });
        },
    );
    if !open {
        modals.active = ActiveModal::None;
    }
}

fn channel_rows(
    ui: &mut egui::Ui,
    sess: &mut ChatSession,
    palette: &ThemePalette,
    private: bool,
    filter: &str,
) {
    let filter = filter.to_lowercase();
    let joined: HashSet<_> = sess
        .channel_convs
        .iter()
        .filter_map(|c| c.channel_id.as_ref().map(|id| id.to_lowercase()))
        .collect();

    // Borrow the sorted lists and apply a membership change after drawing the rows.
    let mut change = None;
    let mut row = |id: &str, title: &str, count: u32, mode: Option<ChannelMode>| {
        let key = id.to_lowercase();
        if !filter.is_empty() && !key.contains(&filter) && !title.to_lowercase().contains(&filter) {
            return;
        }
        let mut checked = joined.contains(&key);
        ui.push_id(id, |ui| {
            ui.horizontal(|ui| {
                if ui.checkbox(&mut checked, "").changed() {
                    change = Some((id.to_owned(), checked));
                }
                ui.label(RichText::new(title).strong());
                let details = match mode {
                    Some(mode) => format!("({count}) [{}]", mode.as_str()),
                    None => format!("({count})"),
                };
                ui.label(RichText::new(details).small().color(palette.text_muted));
            });
        });
    };
    if private {
        for room in &sess.open_rooms {
            row(&room.id, &room.title, room.characters, None);
        }
    } else {
        for ch in &sess.official_channels {
            row(&ch.name, &ch.name, ch.characters, Some(ch.mode));
        }
    }
    if let Some((channel, join)) = change {
        if join {
            sess.send_protocol(ClientCommand::Jch { channel });
        } else {
            sess.close_conversation(&channel_conv_key(&channel));
        }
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

#[cfg(test)]
mod tests;
