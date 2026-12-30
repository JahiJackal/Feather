//! Modernized Ad Launcher tab (`ActiveModal::AdLauncher`):
//! - Left panel: active running campaigns (with individual stop/renew & Stop All)
//!   and saved campaign presets (one-click start/stop, edit, delete).
//! - Right panel: campaign builder with campaign name, ad selector (by tags or
//!   specific ads), target channel selector showing already-running channels and
//!   conflicts, and schedule/rotation controls.

mod builder;
mod campaigns;
mod channels;

use crate::modals::{ActiveModal, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, RichText, Stroke, Vec2};
use fchat_core::{AdCampaignLaunch, ChatSession};
use fchat_storage::SavedAdCampaign;
use std::collections::HashSet;

pub(super) enum LauncherAction {
    NewDraft,
    LoadSaved(String),
    DeleteSaved(String),
    StartSaved(String),
    StopCampaign(String),
    RenewCampaign(String),
    StopAll,
    SaveBuilder { as_new: bool },
    StartBuilder,
}

pub(super) fn has_channel_ci(set: &HashSet<String>, cid: &str) -> bool {
    set.iter().any(|existing| existing.eq_ignore_ascii_case(cid))
}

pub(super) fn insert_channel_ci(set: &mut HashSet<String>, cid: &str) {
    if !has_channel_ci(set, cid) {
        set.insert(cid.to_string());
    }
}

pub(super) fn remove_channel_ci(set: &mut HashSet<String>, cid: &str) {
    set.retain(|existing| !existing.eq_ignore_ascii_case(cid));
}

/// Render the Ad Launcher tab inside the unified Ads modal.
/// Returns `true` when the modal should close (when clicking Close).
pub(super) fn render_ad_launcher_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
    next_tab: &mut ActiveModal,
) -> bool {
    sess.prune_finished_campaigns();

    if modals.launcher_timeout_mins == 0 {
        modals.launcher_timeout_mins = 180;
    }
    if modals.launcher_interval_mins == 0 {
        modals.launcher_interval_mins = 10;
    }

    let mut close_clicked = false;
    let mut actions: Vec<LauncherAction> = Vec::new();

    // ─── TOP FEEDBACK BANNERS (ERROR / NOTICE) ──────────────────────────
    if let Some(err_msg) = modals.launcher_error.clone() {
        let mut dismiss = false;
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(
                palette.danger.r(),
                palette.danger.g(),
                palette.danger.b(),
                30,
            ))
            .stroke(Stroke::new(1.0_f32, palette.danger))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::symmetric(10, 6),
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("⚠ {err_msg}"))
                                .small()
                                .strong()
                                .color(palette.danger),
                        )
                        .wrap(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            modals.launcher_error = None;
        }
        ui.add_space(6.0);
    } else if let Some(notice_msg) = modals.launcher_notice.clone() {
        let green = Color32::from_rgb(72, 196, 120);
        let mut dismiss = false;
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(72, 196, 120, 26))
            .stroke(Stroke::new(1.0_f32, green))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(crate::theme::density_margin(
                ui.ctx(),
                egui::Margin::symmetric(10, 6),
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("✓ {notice_msg}"))
                                .small()
                                .strong()
                                .color(green),
                        )
                        .wrap(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            modals.launcher_notice = None;
        }
        ui.add_space(6.0);
    }

    // ─── TWO-COLUMN BODY (CAMPAIGNS LIST + BUILDER) ─────────────────────
    let total_w = ui.available_width();
    let content_h = crate::modals::surface::body_height_before_actions(ui).max(120.0);
    let left_w = (total_w * 0.35).clamp(230.0, 340.0);
    let gap = 12.0_f32;

    let mut matching_ads_count = 0usize;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        ui.allocate_ui_with_layout(
            Vec2::new(left_w, content_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                campaigns::render_campaigns_panel(ui, modals, sess, palette, &mut actions);
            },
        );

        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), content_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                matching_ads_count = builder::render_campaign_builder(
                    ui,
                    modals,
                    sess,
                    palette,
                    next_tab,
                    &mut actions,
                );
            },
        );
    });

    ui.separator();

    // ─── BOTTOM ACTION BAR ──────────────────────────────────────────────
    let can_start = matching_ads_count > 0 && !modals.launcher_channels.is_empty();
    let has_name = !modals.launcher_name.trim().is_empty();
    let editing_saved = modals.launcher_campaign_id.is_some();

    ui.allocate_ui_with_layout(
        Vec2::new(total_w, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
        let save_lbl = if editing_saved {
            "💾 Update Campaign"
        } else {
            "💾 Save Campaign"
        };
        if ui
            .add_enabled(
                has_name,
                egui::Button::new(RichText::new(save_lbl).strong())
                    .corner_radius(CornerRadius::same(6)),
            )
            .on_disabled_hover_text("Enter a campaign name to save.")
            .clicked()
        {
            actions.push(LauncherAction::SaveBuilder { as_new: false });
        }
        if editing_saved
            && ui
                .add_enabled(
                    has_name,
                    egui::Button::new("Save as New").corner_radius(CornerRadius::same(6)),
                )
                .on_disabled_hover_text("Enter a campaign name to save a copy.")
                .clicked()
        {
            actions.push(LauncherAction::SaveBuilder { as_new: true });
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let start_btn = egui::Button::new(
                RichText::new("▶ Start Campaign")
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(palette.accent)
            .corner_radius(CornerRadius::same(6));
            if ui
                .add_enabled(can_start, start_btn)
                .on_disabled_hover_text(
                    "Select at least 1 enabled ad and 1 target channel to start.",
                )
                .clicked()
            {
                actions.push(LauncherAction::StartBuilder);
            }
            if ui.button("Close").clicked() {
                close_clicked = true;
            }
        });
    });

    // ─── APPLY DEFERRED ACTIONS ─────────────────────────────────────────
    for action in actions {
        apply_action(action, modals, sess);
    }

    close_clicked
}

fn apply_action(action: LauncherAction, modals: &mut ModalStates, sess: &mut ChatSession) {
    match action {
        LauncherAction::NewDraft => {
            modals.launcher_campaign_id = None;
            modals.launcher_name.clear();
            modals.launcher_use_specific_ads = false;
            modals.launcher_ad_ids.clear();
            modals.launcher_tags.clear();
            modals.launcher_channels.clear();
            modals.launcher_random = false;
            modals.launcher_timeout_mins = 180;
            modals.launcher_interval_mins = 10;
            modals.launcher_error = None;
            modals.launcher_notice = None;
        }
        LauncherAction::LoadSaved(id) => {
            if let Some(saved) = sess
                .char_settings
                .ad_campaigns
                .iter()
                .find(|c| c.id == id)
                .cloned()
            {
                modals.launcher_campaign_id = Some(saved.id);
                modals.launcher_name = saved.name;
                modals.launcher_use_specific_ads = saved.use_specific_ads;
                modals.launcher_tags = saved.tags.into_iter().collect();
                modals.launcher_ad_ids = saved.ad_ids.into_iter().collect();
                modals.launcher_channels = saved.channels.into_iter().collect();
                modals.launcher_random = saved.random_order;
                modals.launcher_timeout_mins = saved.timeout_mins.max(30);
                modals.launcher_interval_mins = saved.interval_mins.max(10);
                modals.launcher_error = None;
                modals.launcher_notice = None;
            }
        }
        LauncherAction::DeleteSaved(id) => {
            sess.delete_ad_campaign(&id);
            if modals.launcher_campaign_id.as_deref() == Some(id.as_str()) {
                modals.launcher_campaign_id = None;
            }
            modals.launcher_error = None;
            modals.launcher_notice = Some("Deleted saved campaign.".into());
        }
        LauncherAction::StartSaved(id) => {
            modals.launcher_error = None;
            modals.launcher_notice = None;
            let name = sess
                .char_settings
                .ad_campaigns
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Campaign".into());
            match sess.launch_saved_ad_campaign(&id) {
                Ok(camp_id) => {
                    let count = sess
                        .active_campaigns
                        .iter()
                        .find(|c| c.id == camp_id)
                        .map(|c| c.channel_ids.len())
                        .unwrap_or(0);
                    modals.launcher_notice = Some(format!(
                        "Started \"{name}\" in {count} channel{}.",
                        if count == 1 { "" } else { "s" }
                    ));
                }
                Err(err) => {
                    modals.launcher_error = Some(err.to_string());
                }
            }
        }
        LauncherAction::StopCampaign(camp_id) => {
            sess.stop_ad_campaign(&camp_id);
            modals.launcher_error = None;
            modals.launcher_notice = Some("Stopped campaign.".into());
        }
        LauncherAction::RenewCampaign(camp_id) => {
            sess.renew_ad_campaign(&camp_id);
            modals.launcher_error = None;
            modals.launcher_notice = Some("Renewed campaign for +3h.".into());
        }
        LauncherAction::StopAll => {
            sess.stop_all_ads();
            modals.launcher_error = None;
            modals.launcher_notice = Some("Stopped all ad campaigns.".into());
        }
        LauncherAction::SaveBuilder { as_new } => {
            let trimmed = modals.launcher_name.trim().to_string();
            if trimmed.is_empty() {
                modals.launcher_error = Some("Enter a campaign name before saving.".into());
                return;
            }
            let mut tags: Vec<String> = modals.launcher_tags.iter().cloned().collect();
            tags.sort_by_key(|t| t.to_lowercase());
            let mut ad_ids: Vec<String> = sess
                .char_settings
                .ads
                .iter()
                .filter(|a| modals.launcher_ad_ids.contains(&a.id))
                .map(|a| a.id.clone())
                .collect();
            ad_ids.dedup();
            let mut channels: Vec<String> = modals.launcher_channels.iter().cloned().collect();
            channels.sort_by_key(|c| c.to_lowercase());

            let id = if as_new {
                String::new()
            } else {
                modals.launcher_campaign_id.clone().unwrap_or_default()
            };
            let saved_id = sess.save_ad_campaign(SavedAdCampaign {
                id,
                name: trimmed.clone(),
                use_specific_ads: modals.launcher_use_specific_ads,
                tags,
                ad_ids,
                channels,
                random_order: modals.launcher_random,
                timeout_mins: modals.launcher_timeout_mins,
                interval_mins: modals.launcher_interval_mins,
            });
            modals.launcher_campaign_id = Some(saved_id);
            modals.launcher_name = trimmed.clone();
            modals.launcher_error = None;
            modals.launcher_notice = Some(format!("Saved campaign \"{trimmed}\"."));
        }
        LauncherAction::StartBuilder => {
            modals.launcher_error = None;
            modals.launcher_notice = None;
            let tags: Vec<String> = modals.launcher_tags.iter().cloned().collect();
            let ad_ids: Vec<String> = modals.launcher_ad_ids.iter().cloned().collect();
            let channels: Vec<String> = modals.launcher_channels.iter().cloned().collect();
            let res = sess.launch_ad_campaign(AdCampaignLaunch {
                name: modals.launcher_name.clone(),
                preset_id: modals.launcher_campaign_id.clone(),
                use_specific_ads: modals.launcher_use_specific_ads,
                selected_tags: tags,
                selected_ad_ids: ad_ids,
                target_channel_ids: channels,
                random_order: modals.launcher_random,
                timeout_mins: modals.launcher_timeout_mins,
                interval_mins: modals.launcher_interval_mins,
            });
            match res {
                Ok(camp_id) => {
                    let (name, count) = sess
                        .active_campaigns
                        .iter()
                        .find(|c| c.id == camp_id)
                        .map(|c| (c.name.clone(), c.channel_ids.len()))
                        .unwrap_or_else(|| ("Campaign".into(), 0));
                    modals.launcher_notice = Some(format!(
                        "Started \"{name}\" in {count} channel{}.",
                        if count == 1 { "" } else { "s" }
                    ));
                }
                Err(err) => {
                    modals.launcher_error = Some(err.to_string());
                }
            }
        }
    }
}
