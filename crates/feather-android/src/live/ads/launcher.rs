//! Ad Center Launcher: saved presets, selection, channel targeting and timing.
use super::{first_readable_line, muted_label, ReviewSnapshot};
use crate::{
    chat::{MUTED, PANEL},
    input::{Field, Prompt},
    live::{widgets, Live},
    rich::{bold, CORAL, SKY, TEXT},
};
use egui::{FontId, RichText, ScrollArea, Ui};
use fchat_core::{channel_conv_key, ChatSession};
use fchat_storage::SavedAdCampaign;
use std::collections::{BTreeSet, HashSet};

impl Live {
    pub(super) fn ads_launcher(&mut self, ui: &mut Ui, chat: &mut ChatSession) -> Option<Field> {
        if let Some(review) = self.ads.review.clone() {
            return self.ads_review(ui, chat, review);
        }

        if let Some(del_preset) = self.ads.delete_preset_id.clone() {
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(10.0)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Delete saved campaign preset?")
                            .font(bold(15.0))
                            .color(TEXT),
                    );
                    muted_label(ui, "Any currently running campaign will continue until stopped.");
                    ui.columns(2, |cols| {
                        if widgets::tab(&mut cols[0], "Confirm delete", true) {
                            match chat.try_delete_ad_campaign(&del_preset) {
                                Ok(()) => {
                                    if self.ads.preset_id.as_deref() == Some(del_preset.as_str()) {
                                        self.ads.preset_id = None;
                                    }
                                    self.ads.delete_preset_id = None;
                                    self.ads.notice = "Deleted saved preset.".into();
                                }
                                Err(err) => {
                                    self.ads.error = format!("Could not delete preset: {err}");
                                }
                            }
                            cols[0].ctx().request_repaint();
                        }
                        if widgets::tab(&mut cols[1], "Cancel", false) {
                            self.ads.delete_preset_id = None;
                            cols[1].ctx().request_repaint();
                        }
                    });
                });
            return None;
        }

        let name_field = if self.ads.editing_name {
            Some(Prompt::CampaignName(self.ads.campaign_name.clone()).place(ui))
        } else {
            None
        };

        ScrollArea::vertical()
            .id_salt("ads-launcher-body")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // 1. Saved Presets
                ui.label(RichText::new("Saved presets").font(bold(14.0)).color(TEXT));
                if chat.char_settings.ad_campaigns.is_empty() {
                    muted_label(ui, "No saved presets yet.");
                } else {
                    let presets = chat.char_settings.ad_campaigns.clone();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for preset in presets {
                            let selected = self.ads.preset_id.as_deref() == Some(preset.id.as_str());
                            let label = if preset.name.is_empty() {
                                "Unnamed preset"
                            } else {
                                &preset.name
                            };
                            if widgets::pill(ui, label, selected) {
                                self.ads.preset_id = Some(preset.id);
                                self.ads.campaign_name = preset.name;
                                self.ads.use_specific_ads = preset.use_specific_ads;
                                self.ads.selected_tags = preset.tags;
                                self.ads.selected_ad_ids = preset.ad_ids;
                                self.ads.selected_channels = preset.channels;
                                self.ads.random_order = preset.random_order;
                                self.ads.timeout_mins = preset.timeout_mins.clamp(30, 180);
                                self.ads.interval_mins = preset.interval_mins.clamp(10, 60);
                                self.ads.clear_transient_notice();
                                ui.ctx().request_repaint();
                            }
                        }
                    });
                }

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let name_label = if self.ads.campaign_name.trim().is_empty() {
                        "Set name…"
                    } else {
                        self.ads.campaign_name.trim()
                    };
                    if widgets::pill(ui, &format!("Name: {name_label}"), self.ads.editing_name) {
                        self.ads.editing_name = !self.ads.editing_name;
                    }
                    let save_label = if self.ads.preset_id.is_some() {
                        "Update preset"
                    } else {
                        "Save preset"
                    };
                    if widgets::pill(ui, save_label, false) {
                        let preset = SavedAdCampaign {
                            id: self.ads.preset_id.clone().unwrap_or_default(),
                            name: self.ads.campaign_name.trim().to_string(),
                            use_specific_ads: self.ads.use_specific_ads,
                            tags: self.ads.selected_tags.clone(),
                            ad_ids: self.ads.selected_ad_ids.clone(),
                            channels: self.ads.selected_channels.clone(),
                            random_order: self.ads.random_order,
                            timeout_mins: self.ads.timeout_mins,
                            interval_mins: self.ads.interval_mins,
                        };
                        match chat.try_save_ad_campaign(preset) {
                            Ok(id) => {
                                self.ads.preset_id = Some(id);
                                self.ads.error.clear();
                                self.ads.notice = "Saved campaign preset.".into();
                            }
                            Err(err) => {
                                self.ads.error = format!("Save failed (working copy kept): {err}");
                            }
                        }
                    }
                    if let Some(pid) = self.ads.preset_id.clone() {
                        if widgets::pill(ui, "New preset", false) {
                            self.ads.preset_id = None;
                        }
                        if widgets::pill(ui, "Delete preset", false) {
                            self.ads.delete_preset_id = Some(pid);
                        }
                    }
                });

                ui.add_space(6.0);

                // 2. Ad Selection
                ui.label(RichText::new("Ad selection").font(bold(14.0)).color(TEXT));
                ui.columns(2, |cols| {
                    if widgets::tab(&mut cols[0], "By tags", !self.ads.use_specific_ads) {
                        self.ads.use_specific_ads = false;
                    }
                    if widgets::tab(&mut cols[1], "Specific ads", self.ads.use_specific_ads) {
                        self.ads.use_specific_ads = true;
                    }
                });

                if !self.ads.use_specific_ads {
                    let all_tags: BTreeSet<String> = chat
                        .char_settings
                        .ads
                        .iter()
                        .flat_map(|a| a.tags.iter().cloned())
                        .collect();
                    if all_tags.is_empty() {
                        muted_label(ui, "No tags defined. Empty selection includes all enabled ads.");
                    } else {
                        muted_label(ui, "Tap tags to filter (empty = all enabled ads):");
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for tag in all_tags {
                                let active = self
                                    .ads
                                    .selected_tags
                                    .iter()
                                    .any(|t| t.eq_ignore_ascii_case(&tag));
                                if widgets::pill(ui, &tag, active) {
                                    if active {
                                        self.ads
                                            .selected_tags
                                            .retain(|t| !t.eq_ignore_ascii_case(&tag));
                                    } else {
                                        self.ads.selected_tags.push(tag);
                                    }
                                }
                            }
                        });
                    }
                } else {
                    let known_ids: HashSet<&str> = chat
                        .char_settings
                        .ads
                        .iter()
                        .map(|a| a.id.as_str())
                        .collect();
                    let missing: Vec<String> = self
                        .ads
                        .selected_ad_ids
                        .iter()
                        .filter(|id| !known_ids.contains(id.as_str()))
                        .cloned()
                        .collect();
                    if !missing.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "{} missing ad reference(s) in this preset (deleted from library).",
                                missing.len()
                            ))
                            .font(FontId::proportional(12.5))
                            .color(CORAL),
                        );
                    }
                    for entry in chat.char_settings.ads.clone() {
                        let selected = self.ads.selected_ad_ids.iter().any(|id| id == &entry.id);
                        let label = if entry.disabled {
                            format!("[Disabled] {}", first_readable_line(&entry.content))
                        } else {
                            first_readable_line(&entry.content)
                        };
                        if widgets::tab(ui, &label, selected) {
                            if selected {
                                self.ads.selected_ad_ids.retain(|id| id != &entry.id);
                            } else {
                                self.ads.selected_ad_ids.push(entry.id);
                            }
                        }
                    }
                }

                let resolved = chat.resolve_campaign_items(
                    self.ads.use_specific_ads,
                    &self.ads.selected_tags,
                    &self.ads.selected_ad_ids,
                );
                let invalid_reasons: Vec<String> = resolved
                    .iter()
                    .enumerate()
                    .filter_map(|(i, item)| {
                        chat.validate_ad_body(&item.content)
                            .err()
                            .map(|err| format!("Ad #{}: {err}", i + 1))
                    })
                    .collect();
                ui.label(
                    RichText::new(format!("Resolved eligible ads: {}", resolved.len()))
                        .font(FontId::proportional(13.0))
                        .color(if resolved.is_empty() { CORAL } else { SKY }),
                );
                for reason in &invalid_reasons {
                    ui.label(
                        RichText::new(reason)
                            .font(FontId::proportional(12.5))
                            .color(CORAL),
                    );
                }

                ui.add_space(6.0);

                // 3. Destinations
                ui.label(RichText::new("Destinations").font(bold(14.0)).color(TEXT));
                let mut joined_eligible = Vec::new();
                let mut seen_keys = HashSet::new();
                for conv in &chat.channel_convs {
                    if !seen_keys.insert(conv.key.clone()) {
                        continue;
                    }
                    if chat.channel_allows_ads_now(&conv.key).is_ok() {
                        if let Some(cid) = &conv.channel_id {
                            let occupied_by = chat
                                .channel_active_campaign_name(cid)
                                .map(str::to_string);
                            joined_eligible.push((cid.clone(), conv.name.clone(), occupied_by));
                        }
                    }
                }
                let eligible_keys: HashSet<String> = joined_eligible
                    .iter()
                    .map(|(cid, _, _)| channel_conv_key(cid))
                    .collect();
                let unavailable_targets: Vec<String> = self
                    .ads
                    .selected_channels
                    .iter()
                    .filter(|cid| !eligible_keys.contains(&channel_conv_key(cid)))
                    .cloned()
                    .collect();
                if !unavailable_targets.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "Unavailable preset target(s): {}",
                            unavailable_targets.join(", ")
                        ))
                        .font(FontId::proportional(12.5))
                        .color(CORAL),
                    );
                }
                if joined_eligible.is_empty() {
                    muted_label(ui, "No joined ad-capable channels with confirmed mode.");
                } else {
                    for (cid, title, occupied_by) in &joined_eligible {
                        let key = channel_conv_key(cid);
                        let selected = self
                            .ads
                            .selected_channels
                            .iter()
                            .any(|c| channel_conv_key(c) == key);
                        let label = match occupied_by {
                            Some(camp) => format!("#{title} (in use: {camp})"),
                            None => format!("#{title}"),
                        };
                        if widgets::tab(ui, &label, selected) {
                            if selected {
                                self.ads
                                    .selected_channels
                                    .retain(|c| channel_conv_key(c) != key);
                            } else {
                                self.ads.selected_channels.push(cid.clone());
                            }
                        }
                    }
                }

                ui.add_space(6.0);

                // 4. Timing
                ui.label(RichText::new("Timing").font(bold(14.0)).color(TEXT));
                ui.columns(2, |cols| {
                    if widgets::tab(&mut cols[0], "In order", !self.ads.random_order) {
                        self.ads.random_order = false;
                    }
                    if widgets::tab(&mut cols[1], "Random", self.ads.random_order) {
                        self.ads.random_order = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Duration:").font(FontId::proportional(13.0)).color(MUTED));
                    for mins in [30u64, 60, 120, 180] {
                        if widgets::pill(ui, &format!("{mins}m"), self.ads.timeout_mins == mins) {
                            self.ads.timeout_mins = mins;
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Min interval:")
                            .font(FontId::proportional(13.0))
                            .color(MUTED),
                    );
                    for mins in [10u64, 15, 30, 60] {
                        if widgets::pill(ui, &format!("{mins}m"), self.ads.interval_mins == mins) {
                            self.ads.interval_mins = mins;
                        }
                    }
                });
                muted_label(
                    ui,
                    "Effective intervals can be longer due to server flood limits, channel rules, random variance and account-wide pacing.",
                );

                ui.add_space(8.0);
                let eligible_selected: Vec<String> = self
                    .ads
                    .selected_channels
                    .iter()
                    .filter(|cid| eligible_keys.contains(&channel_conv_key(cid)))
                    .cloned()
                    .collect();
                let can_review = !resolved.is_empty()
                    && invalid_reasons.is_empty()
                    && !eligible_selected.is_empty();
                ui.add_enabled_ui(can_review, |ui| {
                    if widgets::tab(ui, "Review & Launch", true) {
                        self.ads.review = Some(ReviewSnapshot {
                            name: self.ads.campaign_name.clone(),
                            preset_id: self.ads.preset_id.clone(),
                            use_specific_ads: self.ads.use_specific_ads,
                            selected_tags: self.ads.selected_tags.clone(),
                            selected_ad_ids: self.ads.selected_ad_ids.clone(),
                            items: resolved,
                            channel_ids: eligible_selected,
                            random_order: self.ads.random_order,
                            timeout_mins: self.ads.timeout_mins,
                            interval_mins: self.ads.interval_mins,
                            diff_warning: None,
                            launching: false,
                        });
                        self.ads.editing_name = false;
                        self.ads.clear_transient_notice();
                        ui.ctx().request_repaint();
                    }
                });
            });

        name_field
    }
}
