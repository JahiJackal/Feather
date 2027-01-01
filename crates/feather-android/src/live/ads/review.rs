//! Frozen campaign review & atomic launch confirmation.
use super::{muted_label, AdsTab, ReviewSnapshot};
use crate::{
    chat::{MUTED, PANEL},
    input::Field,
    live::{widgets, Live},
    rich::{bold, CORAL, SKY, TEXT},
};
use egui::{FontId, RichText, ScrollArea, Ui};
use fchat_core::{channel_conv_key, AdSnapshotItem, ChatSession};
use std::time::Instant;

impl Live {
    pub(super) fn ads_review(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        review: ReviewSnapshot,
    ) -> Option<Field> {
        let mut confirm_clicked = false;
        let mut cancel_clicked = false;

        ScrollArea::vertical()
            .id_salt("ads-review-panel")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Review campaign before launch")
                        .font(bold(16.0))
                        .color(TEXT),
                );
                let display_name = if review.name.trim().is_empty() {
                    "(auto-named)"
                } else {
                    review.name.trim()
                };
                ui.label(
                    RichText::new(format!(
                        "Character: {} · Campaign: {display_name}",
                        chat.own_character
                    ))
                    .font(FontId::proportional(13.5))
                    .color(SKY),
                );
                ui.label(
                    RichText::new(format!(
                        "Order: {} · Interval: {}m+ · Duration: {}m",
                        if review.random_order { "Random" } else { "In order" },
                        review.interval_mins,
                        review.timeout_mins
                    ))
                    .font(FontId::proportional(13.0))
                    .color(MUTED),
                );
                muted_label(
                    ui,
                    "Rotations continue in the background while connected. Signing out or stopping the service releases runners.",
                );

                if let Some(diff) = &review.diff_warning {
                    egui::Frame::new()
                        .fill(PANEL)
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(diff)
                                    .font(FontId::proportional(13.0))
                                    .color(CORAL),
                            );
                        });
                }

                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Destinations ({})", review.channel_ids.len()))
                        .font(bold(14.0))
                        .color(TEXT),
                );
                for cid in &review.channel_ids {
                    let title = chat
                        .conversation(&channel_conv_key(cid))
                        .map(|c| c.name.as_str())
                        .unwrap_or(cid.as_str());
                    ui.label(
                        RichText::new(format!("• #{title} ({cid})"))
                            .font(FontId::proportional(13.0))
                            .color(TEXT),
                    );
                }

                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Ads ({})", review.items.len()))
                        .font(bold(14.0))
                        .color(TEXT),
                );
                for (i, item) in review.items.iter().enumerate() {
                    egui::Frame::new()
                        .fill(PANEL)
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Ad #{}", i + 1))
                                    .font(bold(12.5))
                                    .color(SKY),
                            );
                            ui.label(
                                RichText::new(&item.content)
                                    .font(FontId::proportional(13.0))
                                    .color(TEXT),
                            );
                        });
                }

                ui.add_space(8.0);
                ui.columns(2, |cols| {
                    let enabled = !review.launching && review.diff_warning.is_none();
                    cols[0].add_enabled_ui(enabled, |ui| {
                        if widgets::tab(ui, "Confirm launch", true) {
                            confirm_clicked = true;
                        }
                    });
                    if widgets::tab(&mut cols[1], "Back to edit", false) {
                        cancel_clicked = true;
                    }
                });
            });

        if cancel_clicked {
            self.ads.review = None;
            ui.ctx().request_repaint();
            return None;
        }
        if confirm_clicked {
            if let Some(cur) = &mut self.ads.review {
                if cur.launching {
                    return None;
                }
                cur.launching = true;
            }
            if let Some(diff) = verify_review_snapshot(chat, &review) {
                if let Some(cur) = &mut self.ads.review {
                    cur.diff_warning = Some(diff);
                    cur.launching = false;
                }
                ui.ctx().request_repaint();
                return None;
            }
            match chat.launch_ad_campaign_snapshot_at(
                Instant::now(),
                review.name,
                review.preset_id,
                review.items,
                review.channel_ids,
                review.random_order,
                review.timeout_mins,
                review.interval_mins,
            ) {
                Ok(_) => {
                    self.ads.review = None;
                    self.ads.tab = AdsTab::Running;
                    self.ads.error.clear();
                    self.ads.notice = "Campaign started.".into();
                }
                Err(err) => {
                    self.ads.error = err.to_string();
                    if let Some(cur) = &mut self.ads.review {
                        cur.launching = false;
                    }
                }
            }
            ui.ctx().request_repaint();
        }
        None
    }
}

/// Re-resolve the frozen review snapshot against the live session right before launch.
/// Returns `Some(explanation)` if anything changed since review, requiring a fresh review.
pub(crate) fn verify_review_snapshot(
    chat: &ChatSession,
    review: &ReviewSnapshot,
) -> Option<String> {
    let current_items: Vec<AdSnapshotItem> = chat.resolve_campaign_items(
        review.use_specific_ads,
        &review.selected_tags,
        &review.selected_ad_ids,
    );
    if current_items != review.items {
        return Some(
            "Saved ads changed since this review was opened (edited, enabled/disabled, or tag match changed). Go back to review the updated ads before launching."
                .into(),
        );
    }
    for cid in &review.channel_ids {
        let key = channel_conv_key(cid);
        if let Err(reason) = chat.channel_allows_ads_now(&key) {
            return Some(format!(
                "Destination {cid} is no longer eligible ({reason}). Review destinations again."
            ));
        }
        if let Some(owner) = chat.channel_active_campaign_name(&key) {
            return Some(format!(
                "Destination {cid} is now in use by {owner}. Review destinations again."
            ));
        }
    }
    None
}
