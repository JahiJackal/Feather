use super::ChatView;
use crate::icons::{paint_icon, IconKind};
use crate::media::add_avatar_image;
use crate::modals::{ActiveModal, ModalAction};
use crate::theme::status_glyph;
use egui::{Color32, RichText, Sense, Vec2};
use fchat_core::ConnectionStatus;

impl ChatView<'_> {
    pub(super) fn account(&mut self, ui: &mut egui::Ui) {
        let sess = &mut *self.sess;
        let general = &mut *self.general;
        let palette = self.palette;
        let images = &mut *self.images;
        let modals = &mut *self.modals;
        let actions = &mut self.actions;
        let compact = general.is_compact_ui();
        let own_av_sz = if compact { 34.0 } else { 52.0 };
        let av_rad = if compact { 4.0 } else { 6.0 };
        // Own Character Header (`#sidebarUserInfo` — clean borderless Horizon style)
        ui.horizontal(|ui| {
            if general.show_avatars {
                if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), &sess.own_character) {
                    let resp = add_avatar_image(ui, &tex, sz, own_av_sz, av_rad, Sense::click())
                        .on_hover_text("View Own Profile");
                    if resp.clicked() {
                        actions.push(ModalAction::OpenProfile(sess.own_character.clone()));
                    }
                } else {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(own_av_sz), Sense::hover());
                    ui.painter().rect_filled(rect, av_rad, palette.panel_bg);
                }
            }

            // Combined borderless clickable Name + Status block (soft hover fill like Horizon)
            let conn_suffix = match &sess.status {
                ConnectionStatus::Connected => "",
                ConnectionStatus::Connecting => " (Connecting...)",
                ConnectionStatus::Reconnecting { .. } => " (Reconnecting...)",
                ConnectionStatus::FatalError(_) => " (Error)",
                ConnectionStatus::Disconnected => " (Offline)",
            };
            let status_card_id = ui.id().with("own_status_card");
            let prev_hovered = ui
                .ctx()
                .data(|d| d.get_temp::<bool>(status_card_id).unwrap_or(false));
            let card_fill = if prev_hovered {
                palette.panel_bg
            } else {
                Color32::TRANSPARENT
            };

            let status_resp = egui::Frame::new()
                .fill(card_fill)
                .corner_radius(if compact { 4.0 } else { 6.0 })
                .inner_margin(if compact {
                    egui::Margin::symmetric(5, 2)
                } else {
                    egui::Margin::symmetric(8, 6)
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(if compact { 28.0 } else { 40.0 });
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{}{}", sess.own_character, conn_suffix))
                                    .strong()
                                    .size((general.font_size + if compact { 0.0 } else { 1.0 }).min(18.0))
                                    .color(palette.text_primary),
                            )
                            .truncate(),
                        );
                        ui.add_space(if compact { 0.0 } else { 2.0 });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if general.use_status_symbols {
                                crate::status_icon::add_status_indicator(
                                    ui,
                                    12.0,
                                    sess.own_status,
                                    palette.status_color(sess.own_status),
                                    true,
                                );
                            } else {
                                ui.colored_label(
                                    palette.status_color(sess.own_status),
                                    RichText::new(status_glyph(sess.own_status)).small(),
                                );
                            }
                            ui.label(
                                RichText::new(sess.own_status.display_name())
                                    .small()
                                    .color(palette.text_muted),
                            );
                        });
                    });
                })
                .response
                .interact(Sense::click())
                .on_hover_text("Click to change status or status message");

            ui.ctx()
                .data_mut(|d| d.insert_temp(status_card_id, status_resp.hovered()));
            if status_resp.clicked() {
                modals.status_draft = sess.own_status;
                modals.status_msg_draft = sess.own_status_msg.clone();
                modals.active = ActiveModal::StatusSwitcher;
            }
        });

        // Horizon-style borderless 4-quarter action bar with crisp Lucide-style vector icons
        ui.add_space(if compact { 1.5 } else { 4.0 });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let total_w = ui.available_width();
            let cell_w = (total_w / 4.0).max(24.0);
            let cell_h = if compact { 24.0_f32 } else { 34.0_f32 };
            let active_campaigns = sess.active_ad_campaign_count();
            let ads_active = active_campaigns > 0;
            let ads_tooltip = match active_campaigns {
                0 => "Ad Launcher / Ad Center".to_string(),
                1 => "Ad Launcher (1 Active Campaign)".to_string(),
                n => format!("Ad Launcher ({n} Active Campaigns)"),
            };

            let items: [(IconKind, &str, Color32, Color32); 4] = [
                (
                    IconKind::Search,
                    "Character Search",
                    palette.text_muted,
                    palette.text_primary,
                ),
                (
                    IconKind::Megaphone,
                    ads_tooltip.as_str(),
                    if ads_active {
                        palette.success
                    } else {
                        palette.text_muted
                    },
                    if ads_active {
                        palette.success
                    } else {
                        palette.text_primary
                    },
                ),
                (
                    IconKind::Settings,
                    "Settings",
                    palette.text_muted,
                    palette.text_primary,
                ),
                (
                    IconKind::LogOut,
                    "Logout Character",
                    palette.text_muted,
                    palette.danger,
                ),
            ];

            for (idx, (icon, tooltip, rest_col, hover_col)) in items.iter().enumerate() {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                let resp = resp.on_hover_text(*tooltip);
                if resp.is_pointer_button_down_on() {
                    ui.painter()
                        .rect_filled(rect.shrink(2.0), 6.0, palette.accent);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect.shrink(2.0), 6.0, palette.button_hover_bg());
                }
                let icon_col = if resp.is_pointer_button_down_on() {
                    Color32::WHITE
                } else if resp.hovered() {
                    *hover_col
                } else {
                    *rest_col
                };
                paint_icon(
                    ui.painter(),
                    rect.center(),
                    if compact { 14.5 } else { 17.5 },
                    *icon,
                    icon_col,
                );
                // Small green dot indicator when automated ads are running
                if idx == 1 && ads_active {
                    ui.painter().circle_filled(
                        egui::pos2(rect.center().x + 9.0, rect.center().y - 7.0),
                        3.0,
                        palette.success,
                    );
                }
                if resp.clicked() {
                    match idx {
                        0 => modals.active = ActiveModal::CharacterSearch,
                        1 => modals.active = ActiveModal::AdLauncher,
                        2 => modals.open_settings(general),
                        3 => modals.active = ActiveModal::ConfirmLogout,
                        _ => {}
                    }
                }
            }
        });

        // Horizon-style Notifications & Notes row directly below the 4 action buttons
        ui.add_space(if compact { 1.0 } else { 2.0 });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let total_w = ui.available_width();
            let cell_w = (total_w / 2.0).max(48.0);
            let cell_h = if compact { 22.0_f32 } else { 30.0_f32 };

            let notif_shines = general
                .site_notifications_should_shine(&sess.account, sess.unread_notifications_count);
            let notes_shines =
                general.site_notes_should_shine(&sess.account, sess.unread_notes_count);

            let pager_items: [(IconKind, usize, bool, &str, &str); 2] = [
                (
                    IconKind::Bell,
                    sess.unread_notifications_count,
                    notif_shines,
                    "F-List Notifications (messages.php)",
                    "https://www.f-list.net/messages.php",
                ),
                (
                    IconKind::Mail,
                    sess.unread_notes_count,
                    notes_shines,
                    "F-List Notes (read_notes.php)",
                    "https://www.f-list.net/read_notes.php",
                ),
            ];

            for (idx, (icon, count, shines, tooltip, url)) in pager_items.iter().enumerate() {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::click());
                let full_tip = if *count > 0 {
                    format!("{tooltip} — {count} unread")
                } else {
                    tooltip.to_string()
                };
                let resp = resp.on_hover_text(full_tip);

                let has_unread = *shines;
                if resp.is_pointer_button_down_on() {
                    ui.painter()
                        .rect_filled(rect.shrink(2.0), 6.0, palette.accent);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect.shrink(2.0), 6.0, palette.button_hover_bg());
                }

                let icon_col = if resp.is_pointer_button_down_on() {
                    Color32::WHITE
                } else if has_unread {
                    palette.warning
                } else if resp.hovered() {
                    palette.text_primary
                } else {
                    palette.text_muted
                };

                // Center the icon + pill badge pair inside this half of the sidebar
                let count_str = count.to_string();
                let badge_font = egui::FontId::proportional(11.0);
                let galley = ui.painter().layout_no_wrap(
                    count_str,
                    badge_font,
                    if has_unread || resp.is_pointer_button_down_on() {
                        Color32::WHITE
                    } else {
                        palette.text_muted
                    },
                );
                let icon_sz = if compact { 13.0_f32 } else { 15.5_f32 };
                let gap = if compact { 4.0_f32 } else { 6.0_f32 };
                let pill_w = (galley.size().x + if compact { 7.0 } else { 10.0 }).max(if compact {
                    15.0
                } else {
                    18.0
                });
                let pill_h = (galley.size().y + if compact { 2.0 } else { 3.0 }).max(if compact {
                    13.0
                } else {
                    15.0
                });
                let group_w = icon_sz + gap + pill_w;
                let start_x = rect.center().x - group_w * 0.5;

                paint_icon(
                    ui.painter(),
                    egui::pos2(start_x + icon_sz * 0.5, rect.center().y),
                    icon_sz,
                    *icon,
                    icon_col,
                );

                let pill_rect = egui::Rect::from_center_size(
                    egui::pos2(start_x + icon_sz + gap + pill_w * 0.5, rect.center().y),
                    Vec2::new(pill_w, pill_h),
                );
                let pill_fill = if resp.is_pointer_button_down_on() {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 45)
                } else if has_unread {
                    palette.accent
                } else {
                    palette.panel_bg
                };
                ui.painter().rect_filled(pill_rect, pill_h * 0.5, pill_fill);
                let text_pos = egui::pos2(
                    pill_rect.center().x - galley.size().x * 0.5,
                    pill_rect.center().y - galley.size().y * 0.5,
                );
                ui.painter().galley(text_pos, galley, Color32::WHITE);

                if resp.clicked() {
                    if idx == 0 {
                        general.acknowledge_site_notifications(&sess.account, *count);
                    } else {
                        general.acknowledge_site_notes(&sess.account, *count);
                    }
                    actions.push(ModalAction::OpenUrl((*url).to_string()));
                }
                resp.context_menu(|ui| {
                    if ui.button("↻ Refresh F-List counts").clicked() {
                        actions.push(ModalAction::RefreshSiteCounts);
                        ui.close_menu();
                    }
                });
            }
        });

        ui.add_space(if compact { 2.0 } else { 4.0 });
        ui.separator();
    }
}
