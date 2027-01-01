//! Ad Center Running tab: active campaign details, renewal and scoped stop confirmations.
use super::{muted_label, StopScope};
use crate::{
    chat::{MUTED, PANEL},
    live::{feed_ads::format_duration_short, widgets, Live},
    rich::{bold, CORAL, SKY, TEXT},
};
use egui::{FontId, RichText, ScrollArea, Ui};
use fchat_core::{channel_conv_key, ChatSession};

impl Live {
    pub(super) fn ads_running(&mut self, ui: &mut Ui, chat: &mut ChatSession) {
        chat.prune_finished_campaigns();

        if let Some(scope) = self.ads.stop_confirm.clone() {
            let prompt = match &scope {
                StopScope::Channel { title, .. } => {
                    format!("Stop auto-posting only in #{title}?")
                }
                StopScope::Campaign { name, .. } => {
                    format!("Stop campaign \"{name}\" in all of its channels?")
                }
                StopScope::AllForCharacter => format!(
                    "Stop all running ad campaigns for {}? Other connected characters are unaffected.",
                    chat.own_character
                ),
            };
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(10.0)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.label(RichText::new(prompt).font(bold(14.0)).color(CORAL));
                    ui.columns(2, |cols| {
                        if widgets::tab(&mut cols[0], "Confirm stop", true) {
                            match &scope {
                                StopScope::Channel { key, title } => {
                                    chat.stop_channel_ads(key);
                                    self.ads.notice = format!("Stopped auto-posting in #{title}.");
                                }
                                StopScope::Campaign { id, name } => {
                                    chat.stop_ad_campaign(id);
                                    self.ads.notice = format!("Stopped campaign \"{name}\".");
                                }
                                StopScope::AllForCharacter => {
                                    chat.stop_all_ads();
                                    self.ads.notice = format!(
                                        "Stopped all ad campaigns for {}.",
                                        chat.own_character
                                    );
                                }
                            }
                            self.ads.stop_confirm = None;
                            cols[0].ctx().request_repaint();
                        }
                        if widgets::tab(&mut cols[1], "Cancel", false) {
                            self.ads.stop_confirm = None;
                            cols[1].ctx().request_repaint();
                        }
                    });
                });
            return;
        }

        let count = chat.active_ad_campaign_count();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{count} running campaign(s) for {}",
                    chat.own_character
                ))
                .font(bold(14.0))
                .color(TEXT),
            );
            if count > 0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::pill(ui, "Stop all", false) {
                        self.ads.stop_confirm = Some(StopScope::AllForCharacter);
                        ui.ctx().request_repaint();
                    }
                });
            }
        });

        if chat.active_campaigns.is_empty() {
            muted_label(
                ui,
                "No ad campaigns are running for this character. Launch one from the Launcher tab.",
            );
            return;
        }

        let campaigns = chat.active_campaigns.clone();
        let mut renew_id: Option<String> = None;

        ScrollArea::vertical()
            .id_salt("ads-running-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for camp in campaigns {
                    egui::Frame::new()
                        .fill(PANEL)
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().max(1.0));
                            ui.label(RichText::new(&camp.name).font(bold(15.0)).color(SKY));
                            ui.label(
                                RichText::new(format!(
                                    "{} ad(s) · {} · {}m+ interval",
                                    camp.ad_count,
                                    if camp.random_order { "Random" } else { "In order" },
                                    camp.interval_mins
                                ))
                                .font(FontId::proportional(12.5))
                                .color(MUTED),
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                if widgets::pill(ui, "Reset to 3h", false) {
                                    renew_id = Some(camp.id.clone());
                                }
                                if widgets::pill(ui, "Stop campaign", false) {
                                    self.ads.stop_confirm = Some(StopScope::Campaign {
                                        id: camp.id.clone(),
                                        name: camp.name.clone(),
                                    });
                                }
                            });
                            ui.add_space(4.0);
                            for cid in &camp.channel_ids {
                                let key = channel_conv_key(cid);
                                let (title, rem_dur, next_due) = chat
                                    .conversation(&key)
                                    .map(|c| {
                                        (
                                            c.name.clone(),
                                            c.ad_runner
                                                .remaining_duration_secs()
                                                .map(format_duration_short)
                                                .unwrap_or_else(|| "—".into()),
                                            c.ad_runner
                                                .remaining_next_auto_secs()
                                                .map(|s| {
                                                    if s == 0 {
                                                        "due".into()
                                                    } else {
                                                        format!("next in {}", format_duration_short(s))
                                                    }
                                                })
                                                .unwrap_or_else(|| "—".into()),
                                        )
                                    })
                                    .unwrap_or_else(|| (cid.clone(), "—".into(), "—".into()));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("#{title} · {rem_dur} left · {next_due}"))
                                            .font(FontId::proportional(12.5))
                                            .color(TEXT),
                                    );
                                    if widgets::pill(ui, "Stop channel", false) {
                                        self.ads.stop_confirm = Some(StopScope::Channel {
                                            key,
                                            title,
                                        });
                                    }
                                });
                            }
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(id) = renew_id {
            chat.renew_ad_campaign(&id);
            self.ads.notice = "Reset remaining campaign time to 3 hours.".into();
            ui.ctx().request_repaint();
        }
    }
}
