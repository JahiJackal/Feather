use crate::bbcode_render::{render_bbcode, BBCodeRenderCtx};
use crate::media::{add_avatar_image, ImageCache};
use crate::modals::{ActiveModal, ModalAction, ModalStates};
use crate::theme::{status_glyph, ThemePalette};
use egui::{RichText, ScrollArea, Vec2};
use fchat_bbcode::BBCodeParser;
use fchat_core::{ChatSession, ConversationKind};
use fchat_protocol::{ClientCommand, Gender, Status};
use fchat_storage::GeneralSettings;
use std::collections::HashSet;

#[allow(clippy::too_many_arguments)]
pub(super) fn show_user_menu(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    profiles: &crate::profile::cache::ProfileCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let target = modals.user_menu_target.clone();
    let ch = sess.get_character_cloned(&target);
    let active_chan = if sess.active_conversation().kind == ConversationKind::Channel {
        sess.active_conversation().channel_id.clone()
    } else {
        None
    };
    let can_mod = active_chan
        .as_deref()
        .map(|cid| sess.is_op_in_channel(cid, &sess.own_character))
        .unwrap_or(false);

    // Position the context menu right at the click point, clamped inside the viewport
    let screen = ctx.screen_rect();
    let menu_w = 240.0_f32;
    let est_h = if can_mod { 390.0_f32 } else { 290.0_f32 };
    let raw_pos = modals.user_menu_pos.unwrap_or_else(|| screen.center());
    let clamped_pos = egui::pos2(
        raw_pos
            .x
            .min((screen.max.x - menu_w - 12.0).max(screen.min.x + 6.0)),
        raw_pos
            .y
            .min((screen.max.y - est_h - 12.0).max(screen.min.y + 6.0)),
    );

    let area_resp = egui::Area::new(modals.widget_id("feather_user_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(clamped_pos)
        .show(ctx, |ui| {
            let compact = general.is_compact_ui();
            egui::Frame::popup(ui.style())
                .fill(palette.panel_bg)
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .corner_radius(if compact { 4.0 } else { 6.0 })
                .inner_margin(crate::theme::density_margin(ctx, egui::Margin::same(8)))
                .show(ui, |ui| {
                    ui.set_width(menu_w);
                    ui.horizontal(|ui| {
                        let av_sz = if compact { 30.0 } else { 40.0 };
                        if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), &target) {
                            let av = add_avatar_image(
                                ui,
                                &tex,
                                sz,
                                av_sz,
                                if compact { 4.0 } else { 5.0 },
                                egui::Sense::click(),
                            )
                            .on_hover_text("Click to view profile");
                            if av.clicked() {
                                actions.push(ModalAction::OpenProfile(target.clone()));
                            }
                        }
                        ui.vertical(|ui| {
                            let gender = ch.as_ref().map(|c| c.effective_gender()).unwrap_or(Gender::None);
                            let status = ch.as_ref().map(|c| c.status).unwrap_or(Status::Offline);
                            ui.label(
                                RichText::new(&target)
                                    .strong()
                                    .color(palette.character_name_color(
                                        gender,
                                        images.effective_name_color_override(&target),
                                        general.colorblind_mode,
                                        general.show_custom_name_colors,
                                    )),
                            );
                            if general.use_status_symbols {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    crate::status_icon::add_status_indicator(
                                        ui,
                                        12.0,
                                        status,
                                        palette.status_color(status),
                                        true,
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} • {}",
                                            status.display_name(),
                                            gender.as_str()
                                        ))
                                        .small()
                                        .color(palette.status_color(status)),
                                    );
                                });
                            } else {
                                ui.label(
                                    RichText::new(format!(
                                        "{} {} • {}",
                                        status_glyph(status),
                                        status.display_name(),
                                        gender.as_str()
                                    ))
                                    .small()
                                    .color(palette.status_color(status)),
                                );
                            }
                        });
                    });

                    if let Some(c) = &ch {
                        if !c.status_text.is_empty() {
                            ui.separator();
                            ScrollArea::vertical().max_height(56.0).show(ui, |ui| {
                                let parser = BBCodeParser::chat();
                                let nodes = parser.parse(&c.status_text);
                                let chars = sess.characters_read();
                                let mut rctx = BBCodeRenderCtx {
                                    palette,
                                    colorblind: general.colorblind_mode,
                                    show_gender_markers: general.show_gender_markers,
                                    animated_eicons: general.animated_eicons,
                                    base_font_size: general.font_size * 0.88,
                                    characters: &chars,
                                    images,
                                    revealed_spoilers,
                                    scope_id: &format!("umenu:{target}"),
                                    hover_preview_links: true,
                                    allow_visualiser_embeds: false,
                                    inlines: None,
                                    underline_users: true,
                                    pinned_eicons: &general.pinned_eicons,
                                    eicon_categories: &general.eicon_categories,
                                    char_pinned_eicons: &sess.char_settings.favorite_eicons,
                                };
                                if let Some(act) = render_bbcode(ui, &nodes, &mut rctx) {
                                    actions.push(ModalAction::for_subject(act, &target));
                                }
                            });
                        }
                    }

                    ui.separator();
                    let btn_size = Vec2::new(ui.available_width(), 24.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;

                        if ui.add(egui::Button::new("💬 Open Private Message").min_size(btn_size)).clicked() {
                            let key = sess.ensure_private_conversation(&target);
                            sess.select_conversation(&key);
                            modals.return_to_modal = None;
                            modals.active = ActiveModal::None;
                        }
                        if ui.add(egui::Button::new("📄 View Profile").min_size(btn_size)).clicked() {
                            actions.push(ModalAction::OpenProfile(target.clone()));
                        }
                        let cached_prof = profiles.get(&target.to_lowercase());
                        let is_self = target.eq_ignore_ascii_case(&sess.own_character)
                            || cached_prof.is_some_and(|p| p.is_self);
                        let prevent_bookmarks = cached_prof.is_some_and(|p| p.prevent_bookmarks);
                        let is_bm = ch.as_ref().map(|c| c.is_bookmarked).unwrap_or(false);
                        if (is_bm || (!is_self && !prevent_bookmarks))
                            && ui
                                .add(
                                    egui::Button::new(if is_bm {
                                        "★ Remove Bookmark"
                                    } else {
                                        "☆ Add Bookmark"
                                    })
                                    .min_size(btn_size),
                                )
                                .clicked()
                        {
                            actions.push(ModalAction::ToggleBookmark {
                                name: target.clone(),
                                add: !is_bm,
                            });
                            modals.active = ActiveModal::None;
                        }
                        if ui.add(egui::Button::new("📋 Copy Name").min_size(btn_size)).clicked() {
                            ui.ctx().copy_text(target.clone());
                            modals.active = ActiveModal::None;
                        }
                        let is_ign = sess.is_ignored(&target);
                        if ui
                            .add(
                                egui::Button::new(if is_ign { "✓ Unignore Character" } else { "🚫 Ignore Character" })
                                    .min_size(btn_size),
                            )
                            .clicked()
                        {
                            if is_ign {
                                sess.send_protocol(ClientCommand::IgnDelete { character: target.clone() });
                            } else {
                                sess.send_protocol(ClientCommand::IgnAdd { character: target.clone() });
                            }
                            modals.active = ActiveModal::None;
                        }
                        {
                            let cur_prefix = general.character_prefix(&target);
                            let prefix_btn_lbl = match cur_prefix {
                                Some(p) => format!("🏷 Edit Mark ({p})"),
                                None => "🏷 Mark this user...".to_string(),
                            };
                            if ui
                                .add(egui::Button::new(prefix_btn_lbl).min_size(btn_size))
                                .on_hover_text(
                                    "Add or edit a bold prefix mark shown on this character's name everywhere across all your characters",
                                )
                                .clicked()
                            {
                                modals.prefix_target = target.clone();
                                modals.prefix_input = cur_prefix.unwrap_or("").to_string();
                                modals.prefix_focus_requested = true;
                                modals.active = ActiveModal::EditCharacterPrefix;
                            }
                        }
                        if !target.eq_ignore_ascii_case(&sess.own_character) {
                            let is_vanished = general.is_vanished(&target);
                            let vanish_lbl = if is_vanished {
                                RichText::new("👁 Unvanish this user")
                                    .color(palette.vanished_name_color())
                            } else {
                                RichText::new("◌ Vanish this user")
                                    .color(palette.vanished_name_color())
                            };
                            if ui
                                .add(egui::Button::new(vanish_lbl).min_size(btn_size))
                                .on_hover_text(if is_vanished {
                                    "Restore this user's ads, search results, and online list visibility"
                                } else {
                                    "Hide their ads, online list entries, and search results without blocking them"
                                })
                                .clicked()
                            {
                                if is_vanished {
                                    general.unvanish_user(&target);
                                    actions.push(ModalAction::SaveGeneralSettings);
                                    modals.active = ActiveModal::None;
                                } else {
                                    modals.vanish_target = target.clone();
                                    modals.active = ActiveModal::ConfirmVanish;
                                }
                            }
                        }
                        let is_hidden = sess.char_settings.hidden_users.iter().any(|u| u.eq_ignore_ascii_case(&target));
                        if ui
                            .add(
                                egui::Button::new(if is_hidden { "👁 Unhide Ads" } else { "👁 Hide Ads" })
                                    .min_size(btn_size),
                            )
                            .clicked()
                        {
                            if is_hidden {
                                sess.char_settings.hidden_users.retain(|u| !u.eq_ignore_ascii_case(&target));
                            } else {
                                sess.char_settings.hidden_users.push(target.clone());
                            }
                            sess.save_char_settings();
                            modals.active = ActiveModal::None;
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("⚠ Report Character").color(palette.warning))
                                    .min_size(btn_size),
                            )
                            .clicked()
                        {
                            modals.report_user = target.clone();
                            modals.active = ActiveModal::ReportDialog;
                        }

                        if can_mod {
                            if let Some(cid) = active_chan {
                                ui.separator();
                                ui.label(RichText::new("Channel Moderation").small().strong().color(palette.warning));
                                if ui.add(egui::Button::new("Kick from Channel").min_size(btn_size)).clicked() {
                                    sess.send_protocol(ClientCommand::Cku { channel: cid.clone(), character: target.clone() });
                                    modals.active = ActiveModal::None;
                                }
                                if ui.add(egui::Button::new(RichText::new("Ban from Channel").color(palette.danger)).min_size(btn_size)).clicked() {
                                    sess.send_protocol(ClientCommand::Cbu { channel: cid.clone(), character: target.clone() });
                                    modals.active = ActiveModal::None;
                                }
                                ui.horizontal(|ui| {
                                    if modals.user_menu_timeout_mins == 0 {
                                        modals.user_menu_timeout_mins = 15;
                                    }
                                    ui.add(egui::DragValue::new(&mut modals.user_menu_timeout_mins).range(1..=90).suffix("m"));
                                    if ui.add(egui::Button::new("Timeout").min_size(Vec2::new(ui.available_width(), 24.0))).clicked() {
                                        sess.send_protocol(ClientCommand::Ctu {
                                            channel: cid.clone(),
                                            character: target.clone(),
                                            length: modals.user_menu_timeout_mins,
                                        });
                                        modals.active = ActiveModal::None;
                                    }
                                });
                            }
                        }
                    });
                });
        })
        .response;

    // Dismiss popup when clicking anywhere outside it (after the frame it was opened on)
    let cur_frame = ctx.cumulative_pass_nr();
    if cur_frame > modals.user_menu_opened_frame && ctx.input(|i| i.pointer.any_pressed()) {
        let clicked_outside = ctx
            .pointer_interact_pos()
            .map(|p| !area_resp.rect.contains(p))
            .unwrap_or(true);
        if clicked_outside {
            modals.dismiss();
        }
    }
}
