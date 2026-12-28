use crate::bbcode_render::{render_bbcode, BBCodeRenderCtx};
use crate::media::ImageCache;
use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::theme::ThemePalette;
use chrono::Local;
use egui::{RichText, ScrollArea, Vec2};
use fchat_bbcode::BBCodeParser;
use fchat_core::{channel_conv_key, ChatSession};
use fchat_storage::GeneralSettings;
use std::collections::{HashMap, HashSet};

#[allow(clippy::too_many_arguments)]
pub(super) fn show_user_ads(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let target = modals.user_ads_target.clone();
    let ads = sess.ads_by_character(&target);
    let mut jump_to_chan: Option<String> = None;
    let mut open = true;

    show_centered_modal(
        ctx,
        "user_ads",
        format!("RP Ads by {target}"),
        [660.0, 500.0],
        palette,
        &mut open,
        |ui| {
            if ads.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(format!(
                        "No RP ads have been seen from {target} in your joined channels this session."
                    ))
                    .color(palette.text_muted),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "{} ad{} seen this session (newest first):",
                        ads.len(),
                        if ads.len() == 1 { "" } else { "s" }
                    ))
                    .small()
                    .color(palette.text_muted),
                );
                ui.separator();
                let parser = BBCodeParser::chat().with_disallowed(general.disallowed_tags.clone());
                ScrollArea::vertical().show(ui, |ui| {
                    for (idx, ad) in ads.iter().enumerate() {
                        let ts = ad.time.with_timezone(&Local).format("%H:%M:%S").to_string();
                        egui::Frame::new()
                            .fill(palette.ad_bg)
                            .stroke(egui::Stroke::new(1.0_f32, palette.border))
                            .corner_radius(5.0)
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    for (ch_idx, (chan_id, chan_name)) in
                                        ad.channels.iter().enumerate()
                                    {
                                        if ch_idx > 0 {
                                            ui.label(
                                                RichText::new(",")
                                                    .small()
                                                    .color(palette.text_muted),
                                            );
                                        }
                                        if ui
                                            .link(
                                                RichText::new(chan_name)
                                                    .strong()
                                                    .color(palette.accent_hover),
                                            )
                                            .on_hover_text("Jump to channel")
                                            .clicked()
                                        {
                                            jump_to_chan = Some(chan_id.clone());
                                        }
                                    }
                                    ui.label(
                                        RichText::new(format!("• {ts}"))
                                            .small()
                                            .color(palette.text_muted),
                                    );
                                });
                                ui.add_space(4.0);
                                let nodes = parser.parse(&ad.text);
                                let scope = format!("uad:{target}:{idx}");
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
                                    scope_id: &scope,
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
                        ui.add_space(6.0);
                    }
                });
            }
        },
    );

    if let Some(cid) = jump_to_chan {
        let key = channel_conv_key(&cid);
        sess.select_conversation(&key);
        modals.active = ActiveModal::None;
        return;
    }

    if !open {
        modals.active = ActiveModal::None;
    }
}

pub(super) fn show_shared_channels(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    palette: &ThemePalette,
) {
    let target = modals.shared_channels_target.clone();
    let shared = sess.shared_channels_with(&target);
    let mut jump_to_chan: Option<String> = None;
    let mut open = true;

    show_centered_modal(
        ctx,
        "shared_channels",
        format!("Shared Channels with {target}"),
        [440.0, 380.0],
        palette,
        &mut open,
        |ui| {
            if shared.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(format!(
                        "You do not currently share any joined channels with {target}."
                    ))
                    .color(palette.text_muted),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "Sharing {} channel{}:",
                        shared.len(),
                        if shared.len() == 1 { "" } else { "s" }
                    ))
                    .small()
                    .color(palette.text_muted),
                );
                ui.separator();
                ScrollArea::vertical().show(ui, |ui| {
                    for (cid, name, count) in shared {
                        let icon = if cid.starts_with("adh-") { "#" } else { "★" };
                        let btn = egui::Button::new(format!("{icon} {name}  ({count})"))
                            .min_size(Vec2::new(ui.available_width(), 28.0));
                        if ui.add(btn).clicked() {
                            jump_to_chan = Some(cid);
                        }
                    }
                });
            }
        },
    );

    if let Some(cid) = jump_to_chan {
        let key = channel_conv_key(&cid);
        sess.select_conversation(&key);
        modals.active = ActiveModal::None;
        return;
    }

    if !open {
        modals.active = ActiveModal::None;
    }
}

pub(super) fn show_user_memo(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    memos: &HashMap<String, (u64, String)>,
    loading_memos: &HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let target = modals.memo_target.clone();
    let low = target.to_lowercase();
    let cached = memos.get(&low).cloned();
    let is_loading = loading_memos.contains(&low);

    if cached.is_none() && !is_loading && modals.memo_error.is_none() && !target.is_empty() {
        actions.push(ModalAction::FetchMemo(target.clone()));
    }

    if let Some((_, ref note)) = cached {
        if modals.memo_loaded_for != low {
            modals.memo_draft = note.clone();
            modals.memo_loaded_for = low.clone();
        }
    }

    let mut open = true;
    let mut close_now = false;

    show_centered_modal(
        ctx,
        "user_memo",
        format!("Memo — {target}"),
        [480.0, 300.0],
        palette,
        &mut open,
        |ui| {
            if let Some((target_id, _)) = cached {
                ui.label(
                    RichText::new("Private F-List memo (synced to your account):")
                        .small()
                        .color(palette.text_muted),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("memo_draft_scroll")
                    .max_height(180.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = ui.available_width();
                        ui.add(
                            egui::TextEdit::multiline(&mut modals.memo_draft)
                                .desired_rows(7)
                                .desired_width(w)
                                .hint_text("Write a note about this character..."),
                        );
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("💾 Save Memo").clicked() {
                        actions.push(ModalAction::SaveMemo {
                            target_name: target.clone(),
                            target_id,
                            note: modals.memo_draft.clone(),
                        });
                        close_now = true;
                    }
                    if !modals.memo_draft.is_empty() && ui.button("Clear").clicked() {
                        modals.memo_draft.clear();
                    }
                    if ui.button("Cancel").clicked() {
                        close_now = true;
                    }
                });
            } else if let Some(err) = modals.memo_error.clone() {
                ui.colored_label(palette.danger, format!("Failed to load memo: {err}"));
                ui.add_space(6.0);
                if ui.button("Retry").clicked() {
                    modals.memo_error = None;
                    actions.push(ModalAction::FetchMemo(target.clone()));
                }
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Loading memo for {target}..."));
                });
            }
        },
    );

    if !open || close_now {
        modals.active = ActiveModal::None;
    }
}
