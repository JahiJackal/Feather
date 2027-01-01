use super::ChatView;
use crate::app::tabs::ChatUi;
use crate::bbcode_render::BBCodeRenderCtx;
use crate::hover_card::check_character_hover;
use crate::icons::{header_icon_button, IconKind};
use crate::media::add_avatar_image;
use crate::modals::{ActiveModal, ModalAction};
use crate::theme::status_glyph;
use egui::{RichText, Sense};
use fchat_protocol::{Gender, Status};

impl ChatView<'_> {
    pub(super) fn dm_header(&mut self, ui: &mut egui::Ui) {
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let modals = &mut *self.modals;
        let memos = self.memos;
        let feed_cache = &mut *self.feed_cache;
        let actions = &mut self.actions;
        let ChatUi {
            revealed_spoilers, ..
        } = &mut *self.chat_ui;
        let compact = general.is_compact_ui();
        if let Some(partner) = &sess.active_conversation().partner.clone() {
            if general.show_avatars {
                let av_sz = if compact { 32.0 } else { 44.0 };
                let av_rad = if compact { 4.0 } else { 5.0 };
                let av = if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), partner) {
                    add_avatar_image(ui, &tex, sz, av_sz, av_rad, Sense::click())
                } else {
                    // Reserve exact slot while loading from disk/network so header height
                    // and status wrap width never jump 1-2 frames after opening the DM.
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::Vec2::splat(av_sz), Sense::click());
                    ui.painter().rect_filled(rect, av_rad, palette.sidebar_bg);
                    resp
                };
                check_character_hover(ui, &av, partner);
                if av.clicked() {
                    actions.push(ModalAction::OpenProfile(partner.clone()));
                } else if av.secondary_clicked() {
                    actions.push(ModalAction::OpenUserMenu(partner.clone()));
                }
            }
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                let status_open = sess.active_conversation().show_status;
                ui.horizontal(|ui| {
                    let (gender, st) = sess
                        .with_character(partner, |c| (c.effective_gender(), c.status))
                        .unwrap_or((Gender::None, Status::Offline));
                    if general.use_status_symbols {
                        crate::status_icon::add_status_indicator(
                            ui,
                            14.0,
                            st,
                            palette.status_color(st),
                            true,
                        );
                    } else {
                        ui.colored_label(palette.status_color(st), status_glyph(st));
                    }
                    let partner_vanished = general.is_vanished(partner);
                    let partner_col = if partner_vanished {
                        palette.vanished_name_color()
                    } else {
                        palette.character_name_color(
                            gender,
                            images.effective_name_color_override(partner),
                            general.colorblind_mode,
                            general.show_custom_name_colors,
                        )
                    };
                    let heading_sz = if compact {
                        (general.font_size + 2.0).max(15.0)
                    } else {
                        (general.font_size + 4.0).max(17.0)
                    };
                    let name_resp = crate::emoji::render::add_character_name_with_emojis(
                        ui,
                        "",
                        partner,
                        "",
                        partner_vanished,
                        general.character_prefix(partner),
                        partner_col,
                        heading_sz,
                        false,
                        false,
                        Sense::click(),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                    check_character_hover(ui, &name_resp, partner);
                    if name_resp.clicked() {
                        actions.push(ModalAction::OpenProfile(partner.clone()));
                    } else if name_resp.secondary_clicked() {
                        actions.push(ModalAction::OpenUserMenu(partner.clone()));
                    }

                    // Right-aligned DM action buttons (visual order L->R: Logs, Ads, Channels, Memo, Settings, Report)
                    let is_muted = sess
                        .char_settings
                        .conversation_settings
                        .get(&sess.selected_key)
                        .map(|s| s.muted)
                        .unwrap_or(false);
                    let ad_count = sess.ad_count_by_character(partner);
                    let shared_count = sess.shared_channels_with(partner).len();
                    let memo_text = memos
                        .get(&partner.to_lowercase())
                        .map(|(_, m)| m.as_str())
                        .filter(|m| !m.is_empty());

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if header_icon_button(
                            ui,
                            if status_open {
                                IconKind::ChevronDown
                            } else {
                                IconKind::ChevronUp
                            },
                            None,
                            status_open,
                            None,
                            palette.text_muted,
                            palette.text_primary,
                            palette.sidebar_bg,
                            palette.accent,
                            if status_open {
                                "Collapse status"
                            } else {
                                "Expand status"
                            },
                        )
                        .clicked()
                        {
                            let c = sess.active_conversation_mut();
                            c.show_status = !c.show_status;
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
                            "Report this character / conversation to staff",
                        )
                        .clicked()
                        {
                            modals.report_user = partner.clone();
                            modals.active = ActiveModal::ReportDialog;
                        }
                        let set_tip = if is_muted {
                            "Conversation settings (Muted)"
                        } else {
                            "Conversation settings (mute, logging, notifications)"
                        };
                        if header_icon_button(
                            ui,
                            IconKind::Settings,
                            None,
                            false,
                            if is_muted {
                                Some(palette.warning)
                            } else {
                                None
                            },
                            if is_muted {
                                palette.warning
                            } else {
                                palette.text_muted
                            },
                            palette.text_primary,
                            palette.sidebar_bg,
                            palette.accent,
                            set_tip,
                        )
                        .clicked()
                        {
                            modals.conv_settings_key.clear();
                            modals.active = ActiveModal::ConversationSettings;
                        }
                        if header_icon_button(
                            ui,
                            IconKind::EditNote,
                            None,
                            false,
                            if memo_text.is_some() {
                                Some(palette.accent_hover)
                            } else {
                                None
                            },
                            if memo_text.is_some() {
                                palette.accent_hover
                            } else {
                                palette.text_muted
                            },
                            palette.text_primary,
                            palette.sidebar_bg,
                            palette.accent,
                            "View or edit private memo for this character",
                        )
                        .clicked()
                        {
                            modals.memo_target = partner.clone();
                            modals.memo_loaded_for.clear();
                            modals.memo_draft.clear();
                            modals.memo_error = None;
                            modals.active = ActiveModal::UserMemo;
                        }
                        let sharing = sess.active_conversation().sharing.is_some();
                        if (sharing || self.profiles.has_feather_metadata(partner))
                            && header_icon_button(
                                ui,
                                IconKind::Ruler,
                                None,
                                sharing,
                                None,
                                palette.text_muted,
                                palette.text_primary,
                                palette.sidebar_bg,
                                palette.accent,
                                "Shared Visualization",
                            )
                            .clicked()
                        {
                            if let Some(state) = sess.active_conversation_mut().sharing.as_mut() {
                                state.collapsed = !state.collapsed;
                            } else {
                                super::sharing::toggle_setup(
                                    ui,
                                    modals.widget_id(("shared_visualiser", &sess.selected_key)),
                                );
                            }
                        }
                        let ch_badge = (shared_count > 0).then(|| shared_count.to_string());
                        if header_icon_button(
                            ui,
                            IconKind::Hash,
                            ch_badge.as_deref(),
                            false,
                            None,
                            palette.text_muted,
                            palette.text_primary,
                            palette.sidebar_bg,
                            palette.accent,
                            "View channels you share with this character",
                        )
                        .clicked()
                        {
                            modals.shared_channels_target = partner.clone();
                            modals.active = ActiveModal::SharedChannels;
                        }
                        let ad_badge = (ad_count > 0).then(|| ad_count.to_string());
                        if header_icon_button(
                            ui,
                            IconKind::Megaphone,
                            ad_badge.as_deref(),
                            false,
                            None,
                            palette.text_muted,
                            palette.text_primary,
                            palette.sidebar_bg,
                            palette.accent,
                            "View RP ads posted by this character",
                        )
                        .clicked()
                        {
                            modals.user_ads_target = partner.clone();
                            modals.active = ActiveModal::UserAds;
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
                            "Open chat logs for this conversation",
                        )
                        .clicked()
                        {
                            modals
                                .log_viewer
                                .open_for(sess.own_character.clone(), sess.selected_key.clone());
                            modals.active = ActiveModal::LogViewer;
                        }
                    });
                });

                // Custom status directly below the name (full width, BBCode + hover preview).
                // Collapsible so a very long status message doesn't inflate the header.
                if status_open {
                    let chars = sess.characters_read();
                    if let Some(character) = chars.get(&partner.to_lowercase()) {
                        if !character.status_text.is_empty() {
                            let status = feed_cache.header(&character.status_text);
                            let mut rctx = BBCodeRenderCtx {
                                palette,
                                colorblind: general.colorblind_mode,
                                show_gender_markers: general.show_gender_markers,
                                animated_eicons: general.animated_eicons,
                                base_font_size: (general.font_size * 0.88).max(11.0),
                                characters: &chars,
                                images,
                                revealed_spoilers,
                                scope_id: &format!("pmstat:{partner}"),
                                hover_preview_links: true,
                                allow_visualiser_embeds: false,
                                inlines: None,
                                underline_users: true,
                                pinned_eicons: &general.pinned_eicons,
                                eicon_categories: &general.eicon_categories,
                                char_pinned_eicons: &sess.char_settings.favorite_eicons,
                            };
                            if let Some(act) = status.render(ui, &mut rctx) {
                                actions.push(act.into());
                            }
                        } else {
                            ui.label(
                                RichText::new(character.status.display_name())
                                    .small()
                                    .color(palette.text_muted),
                            );
                        }
                    }
                }

                // Show private memo right under custom status if present (matching Horizon)
                if let Some(note) = memos
                    .get(&partner.to_lowercase())
                    .map(|(_, m)| m.as_str())
                    .filter(|m| !m.is_empty())
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new("Memo:")
                                .small()
                                .strong()
                                .color(palette.accent_hover),
                        );
                        let memo_resp = ui
                            .add(
                                egui::Label::new(
                                    RichText::new(note).small().color(palette.text_primary),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_text("Click to edit memo");
                        if memo_resp.clicked() {
                            modals.memo_target = partner.clone();
                            modals.memo_loaded_for.clear();
                            modals.memo_draft.clear();
                            modals.memo_error = None;
                            modals.active = ActiveModal::UserMemo;
                        }
                    });
                }
            });
        }
    }
}
