//! Channel ad status strip, running banner and explicit command toggle.
use super::{widgets, Live, Screen};
use crate::{
    chat::{MUTED, PANEL},
    rich::{bold, CORAL, SKY},
};
use egui::{FontId, RichText, Ui};
use fchat_bbcode::format_eicon_message;
use fchat_core::{count_eicons_in_text, ChatSession};
use fchat_protocol::ChannelMode;

pub(super) fn format_duration_short(secs: u64) -> String {
    if secs >= 3600 {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        format!("{h}h {m}m")
    } else if secs >= 60 {
        let m = secs / 60;
        let s = secs % 60;
        if m >= 10 {
            format!("{m}m")
        } else {
            format!("{m}m {s}s")
        }
    } else {
        format!("{secs}s")
    }
}

pub(super) fn room_mode(chat: &ChatSession, key: &str) -> ChannelMode {
    let Some(conv) = chat.conversation(key) else {
        return ChannelMode::Both;
    };
    if let Some(mode) = conv.authoritative_mode {
        return mode;
    }
    if let Some(cid) = conv.channel_id.as_deref() {
        if let Some(ch) = chat.channels.get(&cid.to_lowercase()) {
            return ch.mode;
        }
    }
    ChannelMode::Both
}

impl Live {
    /// Running campaign banner for the currently viewed channel, if auto-posting is active.
    pub(super) fn channel_running_banner(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        key: &str,
    ) {
        let Some(conv) = chat.conversation(key) else {
            return;
        };
        if !conv.ad_runner.active {
            return;
        }
        let name = conv
            .ad_runner
            .campaign_name
            .clone()
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Active Campaign".into());
        let rem_dur = conv
            .ad_runner
            .remaining_duration_secs()
            .map(format_duration_short)
            .unwrap_or_else(|| "—".into());
        let next_due = conv
            .ad_runner
            .remaining_next_auto_secs()
            .map(|s| {
                if s == 0 {
                    "due now".into()
                } else {
                    format!("next in {}", format_duration_short(s))
                }
            })
            .unwrap_or_else(|| "—".into());

        let mut stop_here = false;
        let mut renew_here = false;
        let mut open_running = false;
        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(10.0)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Campaign: {name}"))
                            .font(bold(13.0))
                            .color(SKY),
                    );
                    ui.label(
                        RichText::new(format!("· {rem_dur} left · {next_due}"))
                            .font(FontId::proportional(12.5))
                            .color(MUTED),
                    );
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::pill(ui, "Stop here", false) {
                        stop_here = true;
                    }
                    if widgets::pill(ui, "Reset 3h", false) {
                        renew_here = true;
                    }
                    if widgets::pill(ui, "Manage", false) {
                        open_running = true;
                    }
                });
            });
        if stop_here {
            chat.stop_channel_ads(key);
            self.notice = "Stopped auto-posting in this channel.".into();
            ui.ctx().request_repaint();
        } else if renew_here {
            chat.renew_channel_ads(key);
            self.notice = "Reset remaining campaign time to 3 hours for this channel.".into();
            ui.ctx().request_repaint();
        } else if open_running {
            self.open_ads(chat, super::ads::AdsTab::Running);
            ui.ctx().request_repaint();
        }
    }

    /// Minimal status strip above the composer when writing an ad (byte counter,
    /// cooldown/eicon warnings and explicit `/cmd` toggle). Silent in normal chat mode.
    pub(super) fn channel_composer_bar(&mut self, ui: &mut Ui, chat: &mut ChatSession, key: &str) {
        let Some(conv) = chat.conversation(key) else {
            return;
        };
        if !conv.is_sending_ads {
            let bytes = format_eicon_message(&conv.entered_chat).len();
            if bytes > chat.vars.chat_max {
                ui.label(
                    RichText::new(format!("{bytes} / {} B", chat.vars.chat_max))
                        .font(FontId::proportional(12.0))
                        .color(CORAL),
                );
            }
            return;
        }

        let active_runner = conv.ad_runner.active;
        let cooldown = conv.ad_runner.remaining_manual_cooldown_secs();
        let formatted_bytes = format_eicon_message(&conv.entered_ad).len();
        let max_bytes = chat.vars.lfrp_max;
        let eicon_count = count_eicons_in_text(&conv.entered_ad);
        let mut toggle_cmd = false;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if widgets::pill(
                ui,
                if self.channel_cmd_open { "Cancel" } else { "/cmd" },
                self.channel_cmd_open,
            ) {
                toggle_cmd = true;
            }
            if active_runner {
                ui.label(
                    RichText::new("Auto-posting active")
                        .font(FontId::proportional(12.0))
                        .color(SKY),
                );
            } else if cooldown > 0 {
                ui.label(
                    RichText::new(format!("Cooldown: {}", format_duration_short(cooldown)))
                        .font(FontId::proportional(12.0))
                        .color(MUTED),
                );
            }
            if formatted_bytes > 0 {
                ui.label(
                    RichText::new(format!("{formatted_bytes}/{max_bytes} B"))
                        .font(FontId::proportional(12.0))
                        .color(if formatted_bytes > max_bytes {
                            CORAL
                        } else {
                            MUTED
                        }),
                );
            }
            if eicon_count > 5 {
                ui.label(
                    RichText::new(format!("{eicon_count} eicons (>5)"))
                        .font(FontId::proportional(12.0))
                        .color(CORAL),
                );
            }
        });

        if toggle_cmd {
            self.channel_cmd_open = !self.channel_cmd_open;
            if !self.channel_cmd_open {
                self.channel_cmd.clear();
            }
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn open_ads(&mut self, chat: &ChatSession, tab: super::ads::AdsTab) {
        self.push_nav(chat);
        self.ads.tab = tab;
        self.ads.clear_transient_notice();
        self.screen = Screen::Ads;
    }
}
