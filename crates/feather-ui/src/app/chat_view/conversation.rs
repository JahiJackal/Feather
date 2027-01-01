use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::modals::ActiveModal;
use egui::RichText;
use fchat_core::ConversationKind;

impl ChatView<'_> {
    pub(super) fn conversation(&mut self) {
        let ctx = self.ctx;
        let palette = self.palette;
        let compact = self.general.is_compact_ui();
        // ─── MAIN CONVERSATION AREA ─────────────────────────────────────
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette.body_bg)
                    .inner_margin(egui::Margin::same(if compact { 4 } else { 10 })),
            )
            .show(ctx, |ui| {
                ui.push_id(self.modals.tab_id, |ui| {
                    self.feed_cache.begin_view(
                        &self.sess.own_character,
                        &self.sess.selected_key,
                        self.general,
                    );
                    self.header(ui);
                    self.shared_visualiser(ui);
                    self.message_list(ui);
                })
            });
    }

    fn message_list(&mut self, ui: &mut egui::Ui) {
        let ctx = self.ctx;
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let modals = &mut *self.modals;
        let feed_cache = &mut *self.feed_cache;
        let actions = &mut self.actions;
        let ChatUi {
            chat_toolbar,
            show_find_bar,
            find_query,
            expanded_ads,
            revealed_spoilers,
            collapsed_embeds,
            ..
        } = &mut *self.chat_ui;

        let compact = general.is_compact_ui();
        let conv_kind = sess.active_conversation().kind;
        // Optional Inline Find Bar (`Ctrl+F`)
        if *show_find_bar {
            ui.add_space(if compact { 2.0 } else { 4.0 });
            ui.horizontal(|ui| {
                ui.label("Find:");
                ui.add(egui::TextEdit::singleline(find_query).desired_width(240.0));
                if ui.small_button("×").clicked() {
                    *show_find_bar = false;
                    find_query.clear();
                }
            });
        }

        // Auto-Posting Ads Banner
        if conv_kind == ConversationKind::Channel && sess.active_conversation().ad_runner.active {
            ui.add_space(4.0);
            let conv_key = sess.active_conversation().key.clone();
            let rem = sess
                .active_conversation()
                .ad_runner
                .remaining_next_auto_secs()
                .unwrap_or(0);
            let camp_prefix = sess
                .active_conversation()
                .ad_runner
                .campaign_name
                .as_deref()
                .filter(|n| !n.is_empty())
                .map(|n| format!("[{n}] "))
                .unwrap_or_default();
            let preview = sess
                .active_conversation()
                .ad_runner
                .current_ad()
                .unwrap_or("")
                .chars()
                .take(80)
                .collect::<String>();
            egui::Frame::new()
                .fill(palette.highlight_bg)
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "📢 {camp_prefix}Auto-Ads active (next in {}m {}s): {preview}...",
                                rem / 60,
                                rem % 60
                            ))
                            .small(),
                        );
                        if ui.small_button("Skip").clicked() {
                            sess.active_conversation_mut().ad_runner.skip_current();
                        }
                        if ui.small_button("Renew +3h").clicked() {
                            sess.active_conversation_mut().ad_runner.renew();
                        }
                        if ui.small_button("Stop").clicked() {
                            sess.stop_channel_ads(&conv_key);
                        }
                    });
                });
        }

        ui.add_space(if compact { 2.0 } else { 4.0 });

        // Message List Area (leaves exact room at bottom for toolbar + auto-expanding input up to 3x)
        let base_input_h = if compact { 56.0_f32 } else { 74.0_f32 };
        let max_input_h = base_input_h * 3.0;
        let draft_text = sess.active_conversation().entered_text();
        let input_scroll_reserve = ui.spacing().scroll.bar_width
            + ui.spacing().scroll.bar_inner_margin
            + ui.spacing().scroll.bar_outer_margin
            + 4.0;
        let draft_wrap_w = (ui.available_width() - 16.0 - input_scroll_reserve).max(120.0);
        let measured_text_h = if draft_text.is_empty() {
            0.0
        } else {
            ui.painter()
                .layout(
                    draft_text.to_string(),
                    egui::FontId::proportional(general.font_size),
                    palette.text_primary,
                    draft_wrap_w,
                )
                .size()
                .y
        };
        let target_input_h =
            (measured_text_h + if compact { 18.0 } else { 28.0 }).clamp(base_input_h, max_input_h);
        let input_box_h = ctx.animate_value_with_time(
            modals.widget_id(("chat_input_box_h", &sess.selected_key)),
            target_input_h,
            0.08,
        );

        let bottom_reserved = if compact { 38.0 } else { 54.0 }
            + input_box_h
            + if chat_toolbar.preview { 64.0 } else { 0.0 }
            + if chat_toolbar.picking_color() {
                68.0
            } else {
                0.0
            };
        // Allow a short feed on compact windows while keeping the composer reachable.
        let stage_open = sess
            .active_conversation()
            .sharing
            .as_ref()
            .is_some_and(|s| {
                s.phase() == fchat_core::shared_visualiser::Phase::Active && !s.collapsed
            });
        let feed_height =
            (ui.available_height() - bottom_reserved).max(if stage_open { 32. } else { 120. });

        let modal_open = modals.active != ActiveModal::None || modals.media_lightbox_url.is_some();
        use crate::chat::feed::HistoryAction;
        match crate::chat::feed::show(
            ui,
            feed_cache,
            sess,
            general,
            palette,
            images,
            feed_height,
            find_query,
            modal_open,
            expanded_ads,
            revealed_spoilers,
            collapsed_embeds,
            actions,
        ) {
            HistoryAction::Load if sess.load_older_messages() => ctx.request_repaint(),
            HistoryAction::Release => sess.active_conversation_mut().release_history(),
            _ => {}
        }
        if let Some(info) = sess.active_conversation().info_text.clone() {
            ui.horizontal(|ui| {
                ui.colored_label(palette.accent_hover, info);
                if ui.small_button("×").clicked() {
                    sess.active_conversation_mut().info_text = None;
                }
            });
        }
        if let Some(err) = sess.active_conversation().error_text.clone() {
            ui.horizontal(|ui| {
                ui.colored_label(palette.danger, err);
                if ui.small_button("×").clicked() {
                    sess.active_conversation_mut().error_text = None;
                }
            });
        }

        self.composer(ui, base_input_h, input_scroll_reserve, modal_open);
    }
}
