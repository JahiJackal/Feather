use super::LauncherAction;
use crate::fonts::bold_font_family;
use crate::modals::ModalStates;
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, Vec2};
use fchat_core::{channel_conv_key, ChatSession};

pub(super) fn render_campaigns_panel(
    ui: &mut egui::Ui,
    modals: &ModalStates,
    sess: &ChatSession,
    palette: &ThemePalette,
    actions: &mut Vec<LauncherAction>,
) {
    let green = Color32::from_rgb(72, 196, 120);

    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::same(10),
        ))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());

            ScrollArea::vertical()
                .id_salt("ad_launcher_campaigns_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // ─── ACTIVE CAMPAIGNS ───────────────────────────────
                    if sess.has_active_ads() {
                        let count = sess.active_ad_campaign_count();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("● ACTIVE ({count})"))
                                    .size(11.0)
                                    .family(bold_font_family())
                                    .color(green),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Stop All")
                                                    .small()
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(palette.danger)
                                            .corner_radius(CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        actions.push(LauncherAction::StopAll);
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);

                        if sess.active_campaigns.is_empty() {
                            // Fallback if a channel runner was started outside active_campaigns.
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(72, 196, 120, 22))
                                .stroke(Stroke::new(1.0_f32, green))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(crate::theme::density_margin(
                                ui.ctx(),
                                egui::Margin::same(8),
                            ))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("Active Campaign")
                                            .family(bold_font_family())
                                            .color(green),
                                    );
                                });
                            ui.add_space(6.0);
                        } else {
                            for camp in &sess.active_campaigns {
                                let mut chan_names: Vec<String> = Vec::new();
                                let mut soonest_secs: Option<u64> = None;
                                for cid in &camp.channel_ids {
                                    let key = channel_conv_key(cid);
                                    if let Some(conv) =
                                        sess.channel_convs.iter().find(|c| c.key == key)
                                    {
                                        chan_names.push(conv.name.clone());
                                        if let Some(rem) =
                                            conv.ad_runner.remaining_next_auto_secs()
                                        {
                                            soonest_secs = Some(
                                                soonest_secs.map_or(rem, |cur| cur.min(rem)),
                                            );
                                        }
                                    } else {
                                        chan_names.push(cid.clone());
                                    }
                                }
                                let chan_list_str = chan_names.join(", ");

                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(72, 196, 120, 22))
                                    .stroke(Stroke::new(1.0_f32, green))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(crate::theme::density_margin(
                                ui.ctx(),
                                egui::Margin::same(8),
                            ))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&camp.name)
                                                        .family(bold_font_family())
                                                        .color(palette.text_primary),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("⏹ Stop")
                                                                    .small()
                                                                    .color(Color32::WHITE),
                                                            )
                                                            .fill(palette.danger)
                                                            .corner_radius(CornerRadius::same(4)),
                                                        )
                                                        .on_hover_text("Stop this campaign")
                                                        .clicked()
                                                    {
                                                        actions.push(LauncherAction::StopCampaign(
                                                            camp.id.clone(),
                                                        ));
                                                    }
                                                    if ui
                                                        .small_button("+3h")
                                                        .on_hover_text(
                                                            "Renew this campaign for 3 hours",
                                                        )
                                                        .clicked()
                                                    {
                                                        actions.push(LauncherAction::RenewCampaign(
                                                            camp.id.clone(),
                                                        ));
                                                    }
                                                },
                                            );
                                        });
                                        let eta = soonest_secs
                                            .map(|s| format!(" • next {}m {}s", s / 60, s % 60))
                                            .unwrap_or_default();
                                        ui.label(
                                            RichText::new(format!(
                                                "{} ad{} • {} ch{eta}",
                                                camp.ad_count,
                                                if camp.ad_count == 1 { "" } else { "s" },
                                                camp.channel_ids.len()
                                            ))
                                            .small()
                                            .color(green),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&chan_list_str)
                                                    .small()
                                                    .color(palette.text_muted),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&chan_list_str);
                                    });
                                ui.add_space(6.0);
                            }
                        }

                        ui.separator();
                        ui.add_space(6.0);
                    }

                    // ─── SAVED CAMPAIGNS ────────────────────────────────
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("SAVED CAMPAIGNS")
                                .size(11.0)
                                .family(bold_font_family())
                                .color(palette.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+ New").small().color(Color32::WHITE),
                                    )
                                    .fill(palette.accent)
                                    .corner_radius(CornerRadius::same(4)),
                                )
                                .on_hover_text("Clear the form to set up a new campaign")
                                .clicked()
                            {
                                actions.push(LauncherAction::NewDraft);
                            }
                        });
                    });
                    ui.add_space(6.0);

                    if sess.char_settings.ad_campaigns.is_empty() {
                        ui.label(
                            RichText::new(
                                "No saved campaigns yet.\nName a campaign on the right and click Save Campaign to reuse it later.",
                            )
                            .small()
                            .family(crate::fonts::italic_font_family())
                            .color(palette.text_muted),
                        );
                        return;
                    }

                    for saved in &sess.char_settings.ad_campaigns {
                        let is_selected =
                            modals.launcher_campaign_id.as_deref() == Some(saved.id.as_str());
                        let running_id = sess.running_campaign_for_preset(&saved.id);
                        let is_running = running_id.is_some();

                        // Check if another active campaign currently occupies any of this preset's channels.
                        let busy_other_count = if is_running {
                            0
                        } else {
                            saved
                                .channels
                                .iter()
                                .filter(|cid| sess.channel_active_campaign_name(cid).is_some())
                                .count()
                        };

                        let stroke = if is_selected {
                            Stroke::new(2.0_f32, palette.accent)
                        } else if is_running {
                            Stroke::new(1.0_f32, green)
                        } else {
                            Stroke::new(1.0_f32, palette.border)
                        };
                        let fill = if is_selected {
                            palette.ad_bg
                        } else {
                            palette.panel_bg
                        };

                        let mut clicked_ctrl = false;
                        let card_resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(crate::theme::density_margin(
                                ui.ctx(),
                                egui::Margin::same(8),
                            ))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&saved.name)
                                                .family(bold_font_family())
                                                .color(palette.text_primary),
                                        )
                                        .truncate(),
                                    );
                                    if is_running {
                                        egui::Frame::new()
                                            .fill(Color32::from_rgba_unmultiplied(
                                                72, 196, 120, 32,
                                            ))
                                            .stroke(Stroke::new(1.0_f32, green))
                                            .corner_radius(CornerRadius::same(4))
                                            .inner_margin(egui::Margin::symmetric(4, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("● RUN")
                                                        .size(9.5)
                                                        .family(bold_font_family())
                                                        .color(green),
                                                );
                                            });
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button(
                                                    RichText::new("×").color(palette.danger),
                                                )
                                                .on_hover_text("Delete saved campaign")
                                                .clicked()
                                            {
                                                actions.push(LauncherAction::DeleteSaved(
                                                    saved.id.clone(),
                                                ));
                                                clicked_ctrl = true;
                                            }
                                        },
                                    );
                                });

                                let ad_summary = if saved.use_specific_ads {
                                    format!(
                                        "{} ad{}",
                                        saved.ad_ids.len(),
                                        if saved.ad_ids.len() == 1 { "" } else { "s" }
                                    )
                                } else if saved.tags.is_empty() {
                                    "All enabled ads".into()
                                } else {
                                    format!("Tags: {}", saved.tags.join(", "))
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "{ad_summary} • {} ch • {}m/{}m",
                                            saved.channels.len(),
                                            saved.timeout_mins,
                                            saved.interval_mins
                                        ))
                                        .small()
                                        .color(palette.text_muted),
                                    )
                                    .truncate(),
                                );

                                if busy_other_count > 0 {
                                    ui.label(
                                        RichText::new(format!(
                                            "⚠ {busy_other_count} channel{} already running ads",
                                            if busy_other_count == 1 { "" } else { "s" }
                                        ))
                                        .size(10.5)
                                        .color(palette.warning),
                                    );
                                }

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                    if let Some(camp_id) = running_id {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("⏹ Stop")
                                                        .small()
                                                        .color(Color32::WHITE),
                                                )
                                                .fill(palette.danger)
                                                .corner_radius(CornerRadius::same(4)),
                                            )
                                            .clicked()
                                        {
                                            actions.push(LauncherAction::StopCampaign(
                                                camp_id.to_string(),
                                            ));
                                            clicked_ctrl = true;
                                        }
                                    } else if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("▶ Start")
                                                    .small()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(palette.accent)
                                            .corner_radius(CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        actions.push(LauncherAction::StartSaved(saved.id.clone()));
                                        clicked_ctrl = true;
                                    }
                                    if ui
                                        .small_button("Edit")
                                        .on_hover_text("Load this campaign into the setup panel")
                                        .clicked()
                                    {
                                        actions.push(LauncherAction::LoadSaved(saved.id.clone()));
                                        clicked_ctrl = true;
                                    }
                                });
                            })
                            .response;

                        let card_clicked = !clicked_ctrl
                            && ui.rect_contains_pointer(card_resp.rect)
                            && ui.input(|i| i.pointer.primary_clicked());
                        if card_clicked {
                            actions.push(LauncherAction::LoadSaved(saved.id.clone()));
                        }
                        ui.add_space(6.0);
                    }
                });
        });
}
