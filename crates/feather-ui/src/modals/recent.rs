use crate::media::{add_avatar_image, ImageCache};
use crate::modals::{show_centered_modal_tabs, ActiveModal, ModalStates};
use crate::theme::{status_glyph, ThemePalette};
use egui::{RichText, ScrollArea};
use fchat_core::{channel_conv_key, ChatSession};
use fchat_protocol::{ClientCommand, Gender, Status};
use fchat_storage::GeneralSettings;

pub(super) fn show_recent_conversations(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
) {
    let mut open = true;
    let mut open_pm: Option<String> = None;
    let mut open_chan: Option<String> = None;
    let mut remove_pm: Option<String> = None;
    let mut remove_chan: Option<String> = None;

    let recent_pms = sess.char_settings.recent_private.clone();
    let recent_chans = sess.char_settings.recent_channels.clone();

    let mut active_tab = modals.recent_tab.min(1);
    let pm_lbl = format!("Private Messages ({})", recent_pms.len());
    let ch_lbl = format!("Channels ({})", recent_chans.len());
    show_centered_modal_tabs(
        ctx,
        "recent_conversations",
        &[pm_lbl.as_str(), ch_lbl.as_str()],
        &mut active_tab,
        [520.0, 480.0],
        palette,
        &mut open,
        |ui, tab_idx, _| {
            modals.recent_tab = tab_idx;
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut modals.recent_filter)
                    .hint_text("Filter recent conversations...")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);

            let q = modals.recent_filter.to_lowercase();
            let list_h = ui.available_height().max(120.0);
            ScrollArea::vertical()
                .id_salt(("recent_conv_scroll", modals.recent_tab))
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if modals.recent_tab == 0 {
                        let filtered: Vec<&String> = recent_pms
                            .iter()
                            .filter(|n| q.is_empty() || n.to_lowercase().contains(&q))
                            .collect();
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("No recent private conversations yet.")
                                    .family(crate::fonts::italic_font_family())
                                    .color(palette.text_muted),
                            );
                        } else {
                            let chars = sess.characters_read();
                            for name in filtered {
                                let ch_opt = chars.get(&name.to_lowercase());
                                let st = ch_opt.map(|c| c.status).unwrap_or(Status::Offline);
                                let name_col = if let Some(cc) =
                                    images.effective_name_color_override(name)
                                {
                                    palette.character_name_color(
                                        Gender::None,
                                        Some(cc),
                                        general.colorblind_mode,
                                        general.show_custom_name_colors,
                                    )
                                } else {
                                    ch_opt
                                        .map(|c| {
                                            palette.gender_color(
                                                c.effective_gender(),
                                                general.colorblind_mode,
                                            )
                                        })
                                        .unwrap_or(palette.text_primary)
                                };
                                let already_open = sess
                                    .private_convs
                                    .iter()
                                    .any(|c| c.key == name.to_lowercase());

                                egui::Frame::new()
                                    .fill(palette.panel_bg)
                                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                                    .corner_radius(6.0)
                                    .inner_margin(crate::theme::density_margin(
                                        ui.ctx(),
                                        egui::Margin::symmetric(8, 5),
                                    ))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            if general.show_avatars {
                                                if let Some((tex, sz)) =
                                                    images.get_or_load_avatar(ui.ctx(), name)
                                                {
                                                    add_avatar_image(
                                                        ui,
                                                        &tex,
                                                        sz,
                                                        30.0,
                                                        5.0,
                                                        egui::Sense::hover(),
                                                    );
                                                }
                                            }
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                crate::emoji::render::add_character_name_with_emojis(
                                                    ui,
                                                    "",
                                                    name,
                                                    "",
                                                    general.is_vanished(name),
                                                    general.character_prefix(name),
                                                    if general.is_vanished(name) {
                                                        palette.vanished_name_color()
                                                    } else {
                                                        name_col
                                                    },
                                                    general.font_size,
                                                    true,
                                                    false,
                                                    egui::Sense::hover(),
                                                );
                                                if general.use_status_symbols {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 4.0;
                                                        crate::status_icon::add_status_indicator(
                                                            ui,
                                                            12.0,
                                                            st,
                                                            palette.status_color(st),
                                                            true,
                                                        );
                                                        ui.label(
                                                            RichText::new(st.display_name())
                                                                .small()
                                                                .color(palette.status_color(st)),
                                                        );
                                                    });
                                                } else {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{} {}",
                                                            status_glyph(st),
                                                            st.display_name()
                                                        ))
                                                        .small()
                                                        .color(palette.status_color(st)),
                                                    );
                                                }
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("×")
                                                        .on_hover_text("Remove from recent list")
                                                        .clicked()
                                                    {
                                                        remove_pm = Some(name.clone());
                                                    }
                                                    let lbl = if already_open {
                                                        "Switch to"
                                                    } else {
                                                        "Open PM"
                                                    };
                                                    if ui.button(lbl).clicked() {
                                                        open_pm = Some(name.clone());
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    } else {
                        let filtered: Vec<&(String, String)> = recent_chans
                            .iter()
                            .filter(|(id, title)| {
                                q.is_empty()
                                    || title.to_lowercase().contains(&q)
                                    || id.to_lowercase().contains(&q)
                            })
                            .collect();
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("No recent channels yet.")
                                    .family(crate::fonts::italic_font_family())
                                    .color(palette.text_muted),
                            );
                        } else {
                            for (cid, title) in filtered {
                                let icon = if cid.starts_with("adh-") { "#" } else { "★" };
                                let key = channel_conv_key(cid);
                                let already_joined =
                                    sess.channel_convs.iter().any(|c| c.key == key);

                                egui::Frame::new()
                                    .fill(palette.panel_bg)
                                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                                    .corner_radius(6.0)
                                    .inner_margin(crate::theme::density_margin(
                                        ui.ctx(),
                                        egui::Margin::symmetric(8, 6),
                                    ))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(format!("{icon} {title}"))
                                                    .strong()
                                                    .color(palette.text_primary),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("×")
                                                        .on_hover_text("Remove from recent list")
                                                        .clicked()
                                                    {
                                                        remove_chan = Some(cid.clone());
                                                    }
                                                    let lbl = if already_joined {
                                                        "Switch to"
                                                    } else {
                                                        "Join"
                                                    };
                                                    if ui.button(lbl).clicked() {
                                                        open_chan = Some(cid.clone());
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    }
                });
        },
    );

    if let Some(name) = remove_pm {
        sess.char_settings
            .recent_private
            .retain(|n| !n.eq_ignore_ascii_case(&name));
        sess.save_char_settings();
    }
    if let Some(cid) = remove_chan {
        sess.char_settings
            .recent_channels
            .retain(|(id, _)| !id.eq_ignore_ascii_case(&cid));
        sess.save_char_settings();
    }
    if let Some(name) = open_pm {
        let key = sess.ensure_private_conversation(&name);
        sess.select_conversation(&key);
    }
    if let Some(cid) = open_chan {
        let key = channel_conv_key(&cid);
        if sess.channel_convs.iter().any(|c| c.key == key) {
            sess.select_conversation(&key);
        } else {
            sess.send_protocol(ClientCommand::Jch { channel: cid });
        }
    }
    if !open {
        modals.active = ActiveModal::None;
    }
}
