use super::{has_channel_ci, insert_channel_ci, remove_channel_ci};
use crate::fonts::bold_font_family;
use crate::modals::ModalStates;
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke};
use fchat_core::ChatSession;
use fchat_protocol::ChannelMode;

pub(super) fn render_channels_card(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    sess: &ChatSession,
    palette: &ThemePalette,
    green: Color32,
) {
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::same(10),
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ad_chans: Vec<(String, String, ChannelMode, Option<String>)> = sess
                .channel_convs
                .iter()
                .filter_map(|conv| {
                    let cid = conv.channel_id.clone()?;
                    let mode = sess
                        .channels
                        .get(&cid.to_lowercase())
                        .map(|c| c.mode)
                        .unwrap_or(ChannelMode::Both);
                    if mode == ChannelMode::Chat {
                        return None;
                    }
                    let running_name = sess
                        .channel_active_campaign_name(&cid)
                        .map(str::to_string);
                    Some((cid, conv.name.clone(), mode, running_name))
                })
                .collect();

            let running_chan_count = ad_chans
                .iter()
                .filter(|(_, _, _, running)| running.is_some())
                .count();
            let selected_chan_count = modals.launcher_channels.len();

            let mut unjoined_saved: Vec<String> = modals
                .launcher_channels
                .iter()
                .filter(|cid| {
                    !ad_chans
                        .iter()
                        .any(|(id, _, _, _)| id.eq_ignore_ascii_case(cid))
                })
                .cloned()
                .collect();
            unjoined_saved.sort_by_key(|c| c.to_lowercase());

            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("2. Target Channels")
                        .family(bold_font_family())
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(format!("({selected_chan_count} selected)"))
                        .small()
                        .color(palette.accent_hover),
                );
                if running_chan_count > 0 {
                    ui.label(
                        RichText::new(format!("• {running_chan_count} running ads"))
                            .small()
                            .color(green),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !modals.launcher_channels.is_empty() && ui.small_button("None").clicked() {
                        modals.launcher_channels.clear();
                    }
                    let any_available = ad_chans.iter().any(|(_, _, _, r)| r.is_none());
                    if any_available
                        && ui
                            .small_button("Available")
                            .on_hover_text("Select all joined channels that do not have ads running")
                            .clicked()
                    {
                        modals.launcher_channels.clear();
                        for (cid, _, _, running) in &ad_chans {
                            if running.is_none() {
                                insert_channel_ci(&mut modals.launcher_channels, cid);
                            }
                        }
                    }
                });
            });
            ui.add_space(6.0);

            if ad_chans.is_empty() {
                ui.label(
                    RichText::new(
                        "Join at least one channel that allows RP ads to launch a campaign.",
                    )
                    .family(crate::fonts::italic_font_family())
                    .color(palette.text_muted),
                );
            } else {
                let use_two_cols = ui.available_width() >= 420.0;
                ScrollArea::vertical()
                    .id_salt("ad_launcher_channels_scroll")
                    .max_height(155.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if use_two_cols {
                            ui.columns(2, |cols| {
                                for (idx, (cid, cname, mode, running)) in
                                    ad_chans.iter().enumerate()
                                {
                                    render_channel_item(
                                        &mut cols[idx % 2],
                                        modals,
                                        palette,
                                        green,
                                        cid,
                                        cname,
                                        *mode,
                                        running.as_deref(),
                                    );
                                }
                            });
                        } else {
                            for (cid, cname, mode, running) in &ad_chans {
                                render_channel_item(
                                    ui,
                                    modals,
                                    palette,
                                    green,
                                    cid,
                                    cname,
                                    *mode,
                                    running.as_deref(),
                                );
                            }
                        }
                    });
            }

            if !unjoined_saved.is_empty() {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Not currently joined: {}",
                            unjoined_saved.join(", ")
                        ))
                        .small()
                        .color(palette.text_muted),
                    );
                    if ui.small_button("Clear unjoined").clicked() {
                        for cid in &unjoined_saved {
                            remove_channel_ci(&mut modals.launcher_channels, cid);
                        }
                    }
                });
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn render_channel_item(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    green: Color32,
    cid: &str,
    cname: &str,
    mode: ChannelMode,
    running_campaign: Option<&str>,
) {
    let mut sel = has_channel_ci(&modals.launcher_channels, cid);
    let is_busy = running_campaign.is_some();
    let is_conflict = is_busy && sel;

    let (fill, stroke) = if is_conflict {
        (
            Color32::from_rgba_unmultiplied(
                palette.danger.r(),
                palette.danger.g(),
                palette.danger.b(),
                26,
            ),
            Stroke::new(1.0_f32, palette.danger),
        )
    } else if is_busy {
        (
            Color32::from_rgba_unmultiplied(72, 196, 120, 20),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(72, 196, 120, 120)),
        )
    } else {
        (Color32::TRANSPARENT, Stroke::NONE)
    };

    let row_resp = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(4, 2))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if ui.checkbox(&mut sel, "").changed() {
                    if sel {
                        insert_channel_ci(&mut modals.launcher_channels, cid);
                    } else {
                        remove_channel_ci(&mut modals.launcher_channels, cid);
                    }
                }
                if ui
                    .add(
                        egui::Label::new(RichText::new(cname).color(if is_conflict {
                            palette.danger
                        } else {
                            palette.text_primary
                        }))
                        .truncate()
                        .sense(egui::Sense::click()),
                    )
                    .clicked()
                {
                    if sel {
                        remove_channel_ci(&mut modals.launcher_channels, cid);
                    } else {
                        insert_channel_ci(&mut modals.launcher_channels, cid);
                    }
                }
                let (badge, bcol) = match mode {
                    ChannelMode::Ads => ("ADS", palette.accent_hover),
                    ChannelMode::Both => ("BOTH", palette.text_muted),
                    ChannelMode::Chat => unreachable!(),
                };
                ui.label(RichText::new(badge).size(9.5).color(bcol));

                if let Some(camp_name) = running_campaign {
                    let pill_col = if is_conflict { palette.danger } else { green };
                    let short_name: String = if camp_name.chars().count() > 12 {
                        let mut s: String = camp_name.chars().take(11).collect();
                        s.push('…');
                        s
                    } else {
                        camp_name.to_string()
                    };
                    let pill_text = if is_conflict {
                        format!("⚠ {short_name}")
                    } else {
                        format!("● {short_name}")
                    };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(
                                pill_col.r(),
                                pill_col.g(),
                                pill_col.b(),
                                32,
                            ))
                            .stroke(Stroke::new(1.0_f32, pill_col))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(4, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(pill_text)
                                        .size(9.5)
                                        .family(bold_font_family())
                                        .color(pill_col),
                                );
                            });
                    });
                }
            });
        })
        .response;

    if let Some(camp_name) = running_campaign {
        let hover = if is_conflict {
            format!(
                "Conflict: ads are already running in {cname} ({camp_name}). Stop that campaign or deselect this channel."
            )
        } else {
            format!("Ads are already running in {cname} ({camp_name}).")
        };
        row_resp.on_hover_text(hover);
    }
    ui.add_space(2.0);
}
