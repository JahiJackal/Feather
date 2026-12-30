use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::bbcode::editor::{completion, eicon, view_selector, Action, Input};
use crate::bbcode_render::BBCodeRenderCtx;
use crate::icons::{toolbar_glyph_button, toolbar_icon_button, IconKind};
use crate::modals::{ActiveModal, ModalAction};
use crate::uploader::ImageUploadManager;
use egui::{Color32, RichText, ScrollArea, Stroke, Vec2};
use fchat_bbcode::{BBCodeNode, BBCodeParser};
use fchat_core::{Conversation, ConversationKind};
use fchat_protocol::ChannelMode;

const AD_EICON_LIMIT: usize = 5;

fn excess_ad_eicons(conv: &Conversation) -> Option<usize> {
    if conv.kind != ConversationKind::Channel || !conv.is_sending_ads {
        return None;
    }
    let count = BBCodeParser::chat()
        .source_tags(conv.entered_text())
        .into_iter()
        .filter(|tag| matches!(tag.leaf, Some(BBCodeNode::EIcon(_))))
        .count();
    (count > AD_EICON_LIMIT).then_some(count)
}

impl ChatView<'_> {
    pub(super) fn composer(
        &mut self,
        ui: &mut egui::Ui,
        base_input_h: f32,
        input_scroll_reserve: f32,
        modal_open: bool,
    ) {
        let ctx = self.ctx;
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let modals = &mut *self.modals;
        let feed_cache = &mut *self.feed_cache;
        let actions = &mut self.actions;
        let ChatUi {
            show_bbcode_toolbar,
            chat_toolbar,
            revealed_spoilers,
            ..
        } = &mut *self.chat_ui;
        let conv_key = sess.selected_key.clone();
        let conv_kind = sess.active_conversation().kind;

        // BBCode Keyboard Shortcuts, Ctrl+D Color Autocomplete, & Icon Formatting Toolbar
        let text_edit_id = eicon::chat_id(modals, &conv_key);
        crate::chat::scroll_anchor::apply_pending_input_focus(
            ctx,
            &sess.own_character,
            &conv_key,
            conv_kind,
            modal_open,
            text_edit_id,
        );
        let mut input_changed = false;
        let mut formatting = if modal_open {
            None
        } else {
            chat_toolbar.begin(ui, text_edit_id, palette, false)
        };

        let is_sending_ads =
            conv_kind == ConversationKind::Channel && sess.active_conversation().is_sending_ads;
        let max_bytes = match conv_kind {
            ConversationKind::Channel if is_sending_ads => sess.vars.lfrp_max,
            ConversationKind::Channel => sess.vars.chat_max,
            ConversationKind::Private => sess.vars.priv_max,
            ConversationKind::Console => 4096,
        };
        let mut send_clicked = false;

        // Formatting controls stay on the left. The view selector, Chat/Ad switch and optional Send share the right side.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let rest = palette.text_muted;
            let hov_bg = palette.button_hover_bg();
            let hov_fg = palette.text_primary;

            if toolbar_glyph_button(
                ui,
                RichText::new("Aa")
                    .strong()
                    .size(12.5)
                    .color(if *show_bbcode_toolbar {
                        palette.accent_hover
                    } else {
                        rest
                    }),
                "Toggle BBCode Formatting Icons",
                hov_bg,
                None,
            )
            .clicked()
            {
                *show_bbcode_toolbar = !*show_bbcode_toolbar;
            }

            if *show_bbcode_toolbar {
                formatting = chat_toolbar.buttons(ui, text_edit_id, sess.active_conversation().entered_text(), palette).or(formatting);
                if toolbar_icon_button(
                    ui,
                    IconKind::HelpCircle,
                    "Slash Commands Help",
                    false,
                    rest,
                    hov_bg,
                    palette.accent,
                    hov_fg,
                )
                .clicked()
                {
                    modals.active = ActiveModal::CommandHelp;
                }
                if general.image_uploader.enabled && conv_kind != ConversationKind::Console {
                    if toolbar_icon_button(
                        ui,
                        IconKind::ImageUpload,
                        &format!(
                            "Upload an image or video via {} (drop files or paste images)",
                            ImageUploadManager::active_provider_label(&general.image_uploader)
                        ),
                        false,
                        rest,
                        hov_bg,
                        palette.accent,
                        hov_fg,
                    )
                    .clicked()
                    {
                        actions.push(ModalAction::PickImageToUpload(conv_key.clone()));
                    }
                }
                if conv_kind == ConversationKind::Private
                    && sess
                        .active_conversation()
                        .partner
                        .as_deref()
                        .is_some_and(|name| self.profiles.has_feather_metadata(name))
                {
                    ui.separator();
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Shaky")
                                    .small()
                                    .strong()
                                    .color(palette.accent_hover),
                            )
                            .frame(false)
                            .min_size(Vec2::new(0., 26.)),
                        )
                        .on_hover_text(
                            "Shake text (Feather)\nThis profile uses Feather metadata. Other clients may show italics.",
                        )
                        .clicked()
                    {
                        formatting = Some(Action::Wrap("[i=shaky]", "[/i]"));
                    }
                }
            }

            let compact = general.is_compact_ui();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
                let btn_h = if compact { 20.0 } else { 24.0 };
                if general.show_send_button {
                    let can_send = !sess.active_conversation().entered_text().trim().is_empty();
                    let send_tip = send_button_tooltip(
                        general.enter_send,
                        conv_kind == ConversationKind::Console,
                        is_sending_ads,
                    );
                    send_clicked = ui
                        .add_enabled(
                            can_send,
                            egui::Button::new(
                                RichText::new("Send")
                                    .small()
                                    .strong()
                                    .color(if can_send {
                                        Color32::WHITE
                                    } else {
                                        palette.text_muted
                                    }),
                            )
                            .fill(if can_send {
                                palette.accent
                            } else {
                                palette.panel_bg
                            })
                            .min_size(Vec2::new(if compact { 42.0 } else { 50.0 }, btn_h)),
                        )
                        .on_hover_text(send_tip)
                        .on_disabled_hover_text(send_tip)
                        .clicked();
                }

                if *show_bbcode_toolbar {
                    view_selector(ui, text_edit_id, palette);
                }

                if conv_kind == ConversationKind::Channel {
                    let server_mode = sess
                        .active_conversation()
                        .channel_id
                        .as_deref()
                        .and_then(|id| sess.channels.get(&id.to_lowercase()))
                        .map(|c| c.mode)
                        .unwrap_or(ChannelMode::Both);
                    if server_mode == ChannelMode::Both {
                        let cd = sess
                            .active_conversation()
                            .ad_runner
                            .remaining_manual_cooldown_secs();
                        let lbl = if is_sending_ads {
                            if cd > 0 {
                                format!("Ad ({}m{}s)", cd / 60, cd % 60)
                            } else {
                                "Ad".into()
                            }
                        } else {
                            "Chat".into()
                        };
                        let pill_fill = if is_sending_ads {
                            palette.highlight_bg
                        } else {
                            palette.panel_bg
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lbl).small().strong())
                                    .fill(pill_fill)
                                    .min_size(Vec2::new(if compact { 38.0 } else { 46.0 }, btn_h)),
                            )
                            .on_hover_text("Toggle Chat vs RP Ad sending")
                            .clicked()
                        {
                            let c = sess.active_conversation_mut();
                            c.is_sending_ads = !c.is_sending_ads;
                        }
                    }
                }
            });
        });

        if let Some(action) = formatting {
            let result = chat_toolbar.apply(
                ctx,
                text_edit_id,
                sess.active_conversation_mut().entered_text_mut(),
                action,
            );
            input_changed = result.changed;
            if result.open_picker {
                eicon::open(modals);
            }
        }

        if chat_toolbar.preview {
            let preview = feed_cache.preview(sess.active_conversation().entered_text());
            egui::Frame::new()
                .fill(palette.panel_bg)
                .inner_margin(egui::Margin::symmetric(8, 4))
                .corner_radius(4.0)
                .show(ui, |ui| {
                    ScrollArea::vertical().max_height(52.0).show(ui, |ui| {
                        let chars = sess.characters_read();
                        let mut rctx = BBCodeRenderCtx {
                            palette,
                            colorblind: general.colorblind_mode,
                            show_gender_markers: general.show_gender_markers,
                            animated_eicons: general.animated_eicons,
                            base_font_size: general.font_size,
                            characters: &chars,
                            images,
                            revealed_spoilers,
                            scope_id: "bbcode_preview",
                            hover_preview_links: true,
                            allow_visualiser_embeds: false,
                            inlines: None,
                            underline_users: true,
                            pinned_eicons: &general.pinned_eicons,
                            eicon_categories: &general.eicon_categories,
                            char_pinned_eicons: &sess.char_settings.favorite_eicons,
                        };
                        let _ = preview.render(ui, &mut rctx);
                    });
                });
        }

        input_changed |= self.uploads(ui, text_edit_id, &conv_key);
        let images = &mut *self.images;
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let chat_toolbar = &self.chat_ui.chat_toolbar;
        let submit_by_key = !modal_open
            && self.modals.active == ActiveModal::None
            && !chat_toolbar.picking_color()
            && ui.memory(|m| m.has_focus(text_edit_id))
            && consume_submit_enter(ui, general.enter_send);

        let input_fill = if is_sending_ads {
            palette.highlight_bg
        } else {
            palette.input_bg
        };
        let compact = general.is_compact_ui();
        let rem_h = ui.available_height().max(base_input_h);
        let pad_v = if compact { 8.0 } else { 14.0 };
        let min_inner_h = if compact { 42.0 } else { 56.0 };

        let mut menu_paste = false;
        let input_frame = egui::Frame::new()
            .fill(input_fill)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(if compact { 4.5 } else { 7.0 })
            .inner_margin(if compact {
                egui::Margin::symmetric(5, 3)
            } else {
                egui::Margin::symmetric(8, 6)
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height((rem_h - pad_v).max(min_inner_h));
                // Lock inner text width before ScrollArea so scrollbar visibility never shifts
                // wrap_width and causes sudden visual line breaks while typing.
                let input_inner_w = (ui.available_width() - input_scroll_reserve).max(120.0);
                ScrollArea::vertical()
                    .id_salt(format!("chat_input_scroll:{conv_key}"))
                    .max_height((rem_h - pad_v).max(min_inner_h))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let buf = sess.active_conversation_mut().entered_text_mut();
                        let (mut output, paste_without_text) = Input::Chat {
                            size: Vec2::new(
                                input_inner_w,
                                (rem_h - pad_v - 2.0).max(min_inner_h - 2.0),
                            ),
                            console: conv_kind == ConversationKind::Console,
                            sending_ads: is_sending_ads,
                        }
                        .show_with_paste(ui, text_edit_id, buf, general, palette, images);
                        if !modal_open && !chat_toolbar.picking_color() {
                            if let Some(choice) = completion::show(
                                &output,
                                sess.active_conversation().entered_text(),
                                Some(sess),
                                general,
                                images,
                                true,
                            ) {
                                choice.apply(
                                    &mut output.response,
                                    sess.active_conversation_mut().entered_text_mut(),
                                );
                            }
                        }
                        let resp = output.response;
                        menu_paste = paste_without_text;
                        if resp.changed() {
                            input_changed = true;
                        }
                    });
            });

        // Non-clickable character/byte limit counter painted at the bottom-right inside the text input
        let cur_bytes = sess.active_conversation().entered_text().len();
        let counter_color = if cur_bytes > max_bytes {
            palette.danger
        } else {
            Color32::from_rgba_unmultiplied(
                palette.text_muted.r(),
                palette.text_muted.g(),
                palette.text_muted.b(),
                190,
            )
        };
        let counter_galley = ui.painter().layout_no_wrap(
            format!("{cur_bytes} / {max_bytes}"),
            egui::FontId::proportional(11.0),
            counter_color,
        );
        let pad = Vec2::new(6.0, 2.0);
        let pill_sz = counter_galley.size() + pad * 2.0;
        let frame_rect = input_frame.response.rect;
        let pill_rect = egui::Rect::from_min_size(
            egui::pos2(
                frame_rect.max.x - pill_sz.x - 8.0,
                frame_rect.max.y - pill_sz.y - 5.0,
            ),
            pill_sz,
        );
        let pill_bg =
            Color32::from_rgba_unmultiplied(input_fill.r(), input_fill.g(), input_fill.b(), 215);
        ui.painter().rect_filled(pill_rect, 4.0, pill_bg);
        ui.painter()
            .galley(pill_rect.min + pad, counter_galley, counter_color);

        if let Some(count) = excess_ad_eicons(sess.active_conversation()) {
            let warning = ui.painter().layout_no_wrap(
                format!("{count} eicons · Max {AD_EICON_LIMIT}"),
                egui::FontId::proportional(12.0),
                Color32::BLACK,
            );
            let rect = egui::Rect::from_center_size(
                pill_rect.left_center() - Vec2::new(6.0 + pad.x + warning.size().x / 2.0, 0.0),
                warning.size() + pad * 2.0,
            );
            ui.painter()
                .rect_filled(rect, 4.0, Color32::from_rgb(255, 220, 80));
            ui.painter().galley(rect.min + pad, warning, Color32::BLACK);
        }

        if input_changed && conv_kind == ConversationKind::Private {
            sess.notify_pm_input_changed(&conv_key);
        }
        if input_changed && sess.active_conversation().entered_text().is_empty() {
            sess.flush_drafts();
        }
        if submit_by_key || send_clicked {
            sess.send_input(&conv_key, general);
            if send_clicked {
                ctx.memory_mut(|m| m.request_focus(text_edit_id));
            }
        }
        self.paste_image(text_edit_id, &conv_key, menu_paste);
    }
}

pub(crate) fn enter_submits(enter_send: bool, modifiers: egui::Modifiers) -> bool {
    let command_or_ctrl = modifiers.matches_exact(egui::Modifiers::COMMAND)
        || modifiers.matches_exact(egui::Modifiers::CTRL);
    if enter_send {
        modifiers.matches_exact(egui::Modifiers::NONE) || command_or_ctrl
    } else {
        modifiers.matches_exact(egui::Modifiers::SHIFT) || command_or_ctrl
    }
}

fn consume_submit_enter(ui: &mut egui::Ui, enter_send: bool) -> bool {
    ui.input_mut(|i| {
        let mut consumed = false;
        i.events.retain(|event| {
            let is_submit = matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if enter_submits(enter_send, *modifiers)
            );
            if is_submit {
                consumed = true;
            }
            !is_submit
        });
        consumed
    })
}

fn send_button_tooltip(enter_send: bool, console: bool, sending_ads: bool) -> &'static str {
    match (enter_send, console, sending_ads) {
        (true, true, _) => "Run command (Enter)",
        (false, true, _) => "Run command (Shift+Enter or Ctrl+Enter)",
        (true, false, true) => "Post RP ad (Enter · Shift+Enter for newline)",
        (false, false, true) => "Post RP ad (Shift+Enter or Ctrl+Enter · Enter for newline)",
        (true, false, false) => "Send message (Enter · Shift+Enter for newline)",
        (false, false, false) => "Send message (Shift+Enter or Ctrl+Enter · Enter for newline)",
    }
}

#[cfg(test)]
mod tests;
