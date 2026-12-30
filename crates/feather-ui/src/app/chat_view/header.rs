use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::bbcode_render::BBCodeRenderCtx;
use crate::icons::{header_icon_button, IconKind};
use crate::modals::ActiveModal;
use egui::{RichText, ScrollArea, Stroke};
use fchat_core::ConversationKind;
use fchat_protocol::ChannelMode;

impl ChatView<'_> {
    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette;
        let compact = self.general.is_compact_ui();
        // Conversation Header (always full-width across Console, DM, and Channel)
        egui::Frame::new()
            .fill(palette.panel_bg)
            .corner_radius(if compact { 4.0 } else { 6.0 })
            .inner_margin(if compact {
                egui::Margin::symmetric(6, 3)
            } else {
                egui::Margin::symmetric(10, 6)
            })
            .stroke(Stroke::new(1.0_f32, palette.border))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| match self.sess.active_conversation().kind {
                    ConversationKind::Console => self.console_header(ui),
                    ConversationKind::Private => self.dm_header(ui),
                    ConversationKind::Channel => self.channel_header(ui),
                });

                self.description(ui);
            });
    }

    fn console_header(&mut self, ui: &mut egui::Ui) {
        let sess = &mut *self.sess;
        let palette = self.palette;
        let modals = &mut *self.modals;

        ui.heading("🏠 Console");
        ui.label(
            RichText::new(format!("({} online)", sess.online_count))
                .small()
                .color(palette.text_muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if header_icon_button(
                ui,
                IconKind::ScrollLogs,
                None,
                false,
                None,
                palette.text_muted,
                palette.text_primary,
                palette.sidebar_bg,
                palette.accent,
                "Open Console Logs",
            )
            .clicked()
            {
                modals
                    .log_viewer
                    .open_for(sess.own_character.clone(), sess.selected_key.clone());
                modals.active = ActiveModal::LogViewer;
            }
        });
    }

    fn channel_header(&mut self, ui: &mut egui::Ui) {
        let sess = &mut *self.sess;
        let palette = self.palette;
        let modals = &mut *self.modals;
        let ChatUi { show_find_bar, .. } = &mut *self.chat_ui;

        let conv_name = &sess.active_conversation().name;
        let conv_chan_id = sess.active_conversation().channel_id.clone();
        let is_priv = conv_chan_id
            .as_deref()
            .map(|s| s.starts_with("adh-"))
            .unwrap_or(false);
        ui.heading(format!("{} {}", if is_priv { "#" } else { "★" }, conv_name));
        ui.add_space(4.0);
        let desc_open = sess.active_conversation().show_description;
        if header_icon_button(
            ui,
            if desc_open {
                IconKind::ChevronUp
            } else {
                IconKind::ChevronDown
            },
            None,
            desc_open,
            None,
            palette.text_muted,
            palette.text_primary,
            palette.sidebar_bg,
            palette.accent,
            if desc_open {
                "Hide Channel Description"
            } else {
                "Show Channel Description"
            },
        )
        .clicked()
        {
            let c = sess.active_conversation_mut();
            c.show_description = !c.show_description;
        }
        if let Some(cid) = &conv_chan_id {
            if sess.is_op_in_channel(cid, &sess.own_character)
                && header_icon_button(
                    ui,
                    IconKind::Sliders,
                    None,
                    false,
                    None,
                    palette.text_muted,
                    palette.text_primary,
                    palette.sidebar_bg,
                    palette.accent,
                    "Manage Channel (Description, Mode, Moderation)",
                )
                .clicked()
            {
                modals.active = ActiveModal::ManageChannel;
            }
        }
        if header_icon_button(
            ui,
            IconKind::ScrollLogs,
            None,
            false,
            None,
            palette.text_muted,
            palette.text_primary,
            palette.sidebar_bg,
            palette.accent,
            "Open Channel Logs",
        )
        .clicked()
        {
            modals
                .log_viewer
                .open_for(sess.own_character.clone(), sess.selected_key.clone());
            modals.active = ActiveModal::LogViewer;
        }
        let chan_muted = sess
            .char_settings
            .conversation_settings
            .get(&sess.selected_key)
            .map(|s| s.muted)
            .unwrap_or(false);
        let chan_set_tip = if chan_muted {
            "Channel settings (Muted)"
        } else {
            "Channel settings (mute, logging, notifications, highlights)"
        };
        if header_icon_button(
            ui,
            IconKind::Settings,
            None,
            false,
            if chan_muted {
                Some(palette.warning)
            } else {
                None
            },
            if chan_muted {
                palette.warning
            } else {
                palette.text_muted
            },
            palette.text_primary,
            palette.sidebar_bg,
            palette.accent,
            chan_set_tip,
        )
        .clicked()
        {
            modals.conv_settings_key.clear();
            modals.active = ActiveModal::ConversationSettings;
        }
        if header_icon_button(
            ui,
            IconKind::AlertTriangle,
            None,
            false,
            None,
            palette.text_muted,
            palette.danger,
            palette.sidebar_bg,
            palette.danger,
            "Report to Staff",
        )
        .clicked()
        {
            modals.active = ActiveModal::ReportDialog;
        }

        // Right-aligned View Mode & Find Controls
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if header_icon_button(
                ui,
                IconKind::Search,
                None,
                *show_find_bar,
                None,
                palette.text_muted,
                palette.text_primary,
                palette.sidebar_bg,
                palette.accent,
                "Find in Conversation (Ctrl+F)",
            )
            .clicked()
            {
                *show_find_bar = !*show_find_bar;
            }
            let server_mode = conv_chan_id
                .as_deref()
                .and_then(|id| sess.channels.get(&id.to_lowercase()))
                .map(|c| c.mode)
                .unwrap_or(ChannelMode::Both);
            if server_mode == ChannelMode::Both {
                let mut cur = sess.active_conversation().view_mode;
                let mut changed = false;
                for (m, lbl) in [
                    (ChannelMode::Both, "Both"),
                    (ChannelMode::Ads, "Ads"),
                    (ChannelMode::Chat, "Chat"),
                ] {
                    if ui.selectable_value(&mut cur, m, lbl).changed() {
                        changed = true;
                    }
                }
                if changed {
                    sess.active_conversation_mut().view_mode = cur;
                    sess.char_settings
                        .channel_modes
                        .insert(sess.selected_key.clone(), cur);
                    sess.save_char_settings();
                }
            }
        });
    }

    fn description(&mut self, ui: &mut egui::Ui) {
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let feed_cache = &mut *self.feed_cache;
        let actions = &mut self.actions;
        let ChatUi {
            revealed_spoilers, ..
        } = &mut *self.chat_ui;
        let conv_kind = sess.active_conversation().kind;
        let conv_chan_id = sess.active_conversation().channel_id.clone();
        // Expandable Channel Description Panel
        if conv_kind == ConversationKind::Channel && sess.active_conversation().show_description {
            if let Some(cid) = &conv_chan_id {
                if let Some(desc) = sess
                    .channels
                    .get(&cid.to_lowercase())
                    .map(|c| c.description.as_str())
                {
                    ui.separator();
                    ScrollArea::vertical()
                        .max_height(150.0)
                        .drag_to_scroll(false)
                        .show(ui, |ui| {
                            let description = feed_cache.header(desc);
                            let chars = sess.characters_read();
                            let mut rctx = BBCodeRenderCtx {
                                palette,
                                colorblind: general.colorblind_mode,
                                show_gender_markers: general.show_gender_markers,
                                animated_eicons: general.animated_eicons,
                                base_font_size: general.font_size * 0.92,
                                characters: &chars,
                                images,
                                revealed_spoilers,
                                scope_id: &format!("desc:{cid}"),
                                hover_preview_links: true,
                                allow_visualiser_embeds: false,
                                inlines: None,
                                underline_users: true,
                                pinned_eicons: &general.pinned_eicons,
                                eicon_categories: &general.eicon_categories,
                                char_pinned_eicons: &sess.char_settings.favorite_eicons,
                            };
                            if let Some(act) = description.render(ui, &mut rctx) {
                                actions.push(act.into());
                            }
                        });
                }
            }
        }
    }
}
