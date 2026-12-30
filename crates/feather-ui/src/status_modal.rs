//! Modernized Status Switcher modal: full BBCode formatting toolbar & shortcuts,
//! live BBCode preview, pinned statuses, and rendered BBCode status history.

use crate::settings::preferences::Preferences;
use crate::bbcode::editor::eicon;
use crate::bbcode_render::{render_bbcode, BBCodeRenderCtx};
use crate::fonts::bold_font_family;
use crate::media::ImageCache;
use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::theme::{status_glyph, ThemePalette};
use egui::{Color32, RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_bbcode::BBCodeParser;
use fchat_core::ChatSession;
use fchat_protocol::{ClientCommand, Status};
use fchat_storage::GeneralSettings;
use std::collections::HashSet;

#[allow(clippy::too_many_arguments)]
pub fn show_status_switcher(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.72).clamp(620.0, 780.0);
    let modal_h = (screen.height() * 0.80).clamp(540.0, 700.0);

    let mut open = true;

    show_centered_modal(
        ctx,
        "change_status",
        "Change Status",
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui| {
            let st_edit_id = modals.widget_id(eicon::STATUS_INPUT_ID);
            // 1. Modern Status Selector Pill Bar
            ui.label(
                RichText::new("Status")
                    .small()
                    .strong()
                    .color(palette.text_muted),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for st in Status::USER_SELECTABLE {
                    let selected = modals.status_draft == st;
                    let st_col = palette.status_color(st);
                    let fill = if selected {
                        Color32::from_rgba_unmultiplied(st_col.r(), st_col.g(), st_col.b(), 42)
                    } else {
                        palette.panel_bg
                    };
                    let stroke = Stroke::new(
                        if selected { 1.6_f32 } else { 1.0_f32 },
                        if selected { st_col } else { palette.border },
                    );
                    let btn = if general.use_status_symbols {
                        let lbl = st.display_name();
                        let font = egui::FontId::new(
                            13.0,
                            if selected {
                                bold_font_family()
                            } else {
                                egui::FontFamily::Proportional
                            },
                        );
                        let text_col = if selected { st_col } else { palette.text_primary };
                        let galley = ui.painter().layout_no_wrap(lbl.to_string(), font, text_col);
                        let w = (12.0 + 14.0 + 6.0 + galley.size().x + 12.0).max(92.0);
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
                        ui.painter().rect(
                            rect,
                            4.0,
                            fill,
                            stroke,
                            egui::StrokeKind::Inside,
                        );
                        let icon_center = egui::pos2(rect.min.x + 16.0, rect.center().y);
                        crate::status_icon::paint_status_indicator(
                            ui.painter(),
                            icon_center,
                            4.6,
                            st,
                            st_col,
                            None,
                            true,
                        );
                        let text_pos = egui::pos2(
                            rect.min.x + 28.0,
                            rect.center().y - galley.size().y * 0.5,
                        );
                        ui.painter().galley(text_pos, galley, text_col);
                        resp
                    } else {
                        ui.add(
                            egui::Button::new(
                                RichText::new(format!("{}  {}", status_glyph(st), st.display_name()))
                                    .family(if selected {
                                        bold_font_family()
                                    } else {
                                        egui::FontFamily::Proportional
                                    })
                                    .color(if selected { st_col } else { palette.text_primary }),
                            )
                            .fill(fill)
                            .stroke(stroke)
                            .min_size(Vec2::new(92.0, 30.0)),
                        )
                    };
                    if btn.clicked() {
                        modals.status_draft = st;
                    }
                }
            });

            ui.add_space(10.0);

            let result = modals.character.status_toolbar.modal(
                ui, st_edit_id, &mut modals.character.status_msg_draft, palette,
            );
            if result.open_picker {
                eicon::open(modals);
            }
            let mut submit_status = result.submit;
            let show_preview = modals.status_toolbar.preview;

            let te_resp = crate::bbcode::editor::Input::Status.show(
                ui, st_edit_id, &mut modals.status_msg_draft, general, palette, Some(sess), images,
            );
            let byte_len = modals.status_msg_draft.len();
            let over_limit = byte_len > 255;
            let counter_col = if over_limit {
                palette.danger
            } else if byte_len > 220 {
                palette.warning
            } else {
                Color32::from_rgba_unmultiplied(
                    palette.text_muted.r(),
                    palette.text_muted.g(),
                    palette.text_muted.b(),
                    195,
                )
            };
            let counter_galley = ui.painter().layout_no_wrap(
                format!("{byte_len} / 255"),
                egui::FontId::proportional(11.0),
                counter_col,
            );
            let counter_pos = egui::pos2(
                te_resp.rect.max.x - counter_galley.size().x - 8.0,
                te_resp.rect.max.y - counter_galley.size().y - 5.0,
            );
            ui.painter()
                .galley(counter_pos, counter_galley, counter_col);

            // 7. Live BBCode Preview
            let bb_parser = BBCodeParser::chat().with_disallowed(general.disallowed_tags.clone());
            if show_preview && !modals.status_msg_draft.trim().is_empty() {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(if general.is_compact_ui() { 4.0 } else { 6.0 })
                    .inner_margin(crate::theme::density_margin(
                        ui.ctx(),
                        egui::Margin::symmetric(10, 6),
                    ))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Preview")
                                .size(10.5)
                                .strong()
                                .color(palette.text_muted),
                        );
                        ui.add_space(2.0);
                        let nodes = bb_parser.parse(&modals.status_msg_draft);
                        let chars = sess.characters_read();
                        let mut rctx = BBCodeRenderCtx {
                            palette,
                            colorblind: general.colorblind_mode,
                            show_gender_markers: general.show_gender_markers,
                            animated_eicons: general.animated_eicons,
                            base_font_size: (general.font_size * 0.94).max(12.0),
                            characters: &chars,
                            images,
                            revealed_spoilers,
                            scope_id: "status_draft_preview",
                            hover_preview_links: true,
                            allow_visualiser_embeds: false,
                            inlines: None,
                            underline_users: false,
                            pinned_eicons: &general.pinned_eicons,
                            eicon_categories: &general.eicon_categories,
                            char_pinned_eicons: &sess.char_settings.favorite_eicons,
                        };
                        if let Some(act) = render_bbcode(ui, &nodes, &mut rctx) {
                            actions.push(act.into());
                        }
                    });
            }

            // 8. Action Buttons Row
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let can_submit = !over_limit;
                let update_btn = ui.add_enabled(
                    can_submit,
                    egui::Button::new(
                        RichText::new("Update Status")
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(if can_submit {
                        palette.accent
                    } else {
                        palette.panel_bg
                    })
                    .min_size(Vec2::new(130.0, 30.0)),
                );
                if update_btn.clicked() {
                    submit_status = true;
                }

                if ui.button("Clear Message").clicked() {
                    modals.status_msg_draft.clear();
                }

                let draft_trimmed = modals.status_msg_draft.trim();
                let is_draft_pinned = !draft_trimmed.is_empty()
                    && sess
                        .char_settings
                        .status_pins
                        .iter()
                        .any(|p| p == &modals.status_msg_draft);
                if !draft_trimmed.is_empty()
                    && ui
                        .button(if is_draft_pinned {
                            "📌 Unpin Draft"
                        } else {
                            "📌 Pin Draft"
                        })
                        .clicked()
                {
                    if is_draft_pinned {
                        sess.char_settings
                            .status_pins
                            .retain(|p| p != &modals.status_msg_draft);
                    } else {
                        sess.char_settings
                            .status_pins
                            .insert(0, modals.status_msg_draft.clone());
                    }
                    sess.save_char_settings();
                }

                if over_limit {
                    ui.label(
                        RichText::new("Status exceeds 255 byte limit")
                            .small()
                            .color(palette.danger),
                    );
                }
            });

            if submit_status && !over_limit {
                sess.send_protocol(ClientCommand::Sta {
                    status: modals.status_draft,
                    statusmsg: modals.status_msg_draft.clone(),
                });
                if !modals.status_msg_draft.trim().is_empty() {
                    sess.record_eicons(&modals.status_msg_draft);
                    sess.char_settings
                        .status_history
                        .retain(|h| h != &modals.status_msg_draft);
                    sess.char_settings
                        .status_history
                        .insert(0, modals.status_msg_draft.clone());
                    sess.char_settings.status_history.truncate(25);
                    sess.save_char_settings();
                }
                modals.active = ActiveModal::None;
                return;
            }

            // 9. Pinned & Recent Status Messages (rendered with full BBCode)
            let has_pins = !sess.char_settings.status_pins.is_empty();
            let has_hist = !sess.char_settings.status_history.is_empty();
            if has_pins || has_hist {
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                let scroll_reserve = ui.spacing().scroll.bar_width
                    + ui.spacing().scroll.bar_inner_margin
                    + ui.spacing().scroll.bar_outer_margin
                    + 6.0;
                let list_w = (ui.available_width() - scroll_reserve).max(260.0);
                let list_h = ui.available_height().max(120.0);

                let pins_snap = sess.char_settings.status_pins.clone();
                let hist_snap: Vec<String> = sess
                    .char_settings
                    .status_history
                    .iter()
                    .filter(|h| !pins_snap.contains(*h))
                    .cloned()
                    .collect();

                let mut pick_status: Option<String> = None;
                let mut toggle_pin_status: Option<String> = None;
                let mut remove_history_status: Option<String> = None;

                ScrollArea::vertical()
                    .id_salt("status_history_scroll")
                    .max_height(list_h)
                    .show(ui, |ui| {
                        ui.set_width(list_w);
                        ui.spacing_mut().item_spacing.y = 5.0;

                        if !pins_snap.is_empty() {
                            ui.label(
                                RichText::new(format!("PINNED STATUSES ({})", pins_snap.len()))
                                    .size(11.0)
                                    .strong()
                                    .color(palette.accent_hover),
                            );
                            for (idx, entry) in pins_snap.iter().enumerate() {
                                render_status_history_card(
                                    ui,
                                    &format!("st_pin:{idx}"),
                                    entry,
                                    true,
                                    &bb_parser,
                                    sess,
                                    general,
                                    palette,
                                    images,
                                    revealed_spoilers,
                                    actions,
                                    &mut pick_status,
                                    &mut toggle_pin_status,
                                    &mut remove_history_status,
                                );
                            }
                            if !hist_snap.is_empty() {
                                ui.add_space(6.0);
                            }
                        }

                        if !hist_snap.is_empty() {
                            ui.label(
                                RichText::new(format!("RECENT STATUSES ({})", hist_snap.len()))
                                    .size(11.0)
                                    .strong()
                                    .color(palette.text_muted),
                            );
                            for (idx, entry) in hist_snap.iter().enumerate() {
                                render_status_history_card(
                                    ui,
                                    &format!("st_hist:{idx}"),
                                    entry,
                                    false,
                                    &bb_parser,
                                    sess,
                                    general,
                                    palette,
                                    images,
                                    revealed_spoilers,
                                    actions,
                                    &mut pick_status,
                                    &mut toggle_pin_status,
                                    &mut remove_history_status,
                                );
                            }
                        }
                    });

                if let Some(chosen) = pick_status {
                    modals.status_msg_draft = chosen;
                }
                if let Some(target) = toggle_pin_status {
                    if sess.char_settings.status_pins.contains(&target) {
                        sess.char_settings.status_pins.retain(|p| p != &target);
                    } else {
                        sess.char_settings.status_pins.insert(0, target);
                    }
                    sess.save_char_settings();
                }
                if let Some(target) = remove_history_status {
                    sess.char_settings.status_history.retain(|h| h != &target);
                    sess.char_settings.status_pins.retain(|p| p != &target);
                    sess.save_char_settings();
                }
            }
        },
    );

    if !open {
        modals.active = ActiveModal::None;
    }
}

#[allow(clippy::too_many_arguments)]
fn render_status_history_card(
    ui: &mut egui::Ui,
    scope_id: &str,
    entry: &str,
    is_pinned: bool,
    bb_parser: &BBCodeParser,
    sess: &ChatSession,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
    pick_status: &mut Option<String>,
    toggle_pin_status: &mut Option<String>,
    remove_history_status: &mut Option<String>,
) {
    let card_id = ui.make_persistent_id(("status_hist_card", scope_id));
    let was_hov = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(card_id).unwrap_or(false));

    let mut sub_clicked = false;
    let frame_resp = egui::Frame::new()
        .fill(if was_hov {
            palette.sidebar_bg
        } else {
            palette.panel_bg
        })
        .stroke(Stroke::new(
            1.0_f32,
            if was_hov {
                palette.accent_hover
            } else {
                palette.border
            },
        ))
        .corner_radius(6.0)
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::symmetric(10, 7),
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                // Reserve right side for Pin + Delete buttons so BBCode wraps cleanly inside the left
                let content_w = (ui.available_width() - 60.0).max(140.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(content_w, 0.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        let nodes = bb_parser.parse(entry);
                        let chars = sess.characters_read();
                        let mut rctx = BBCodeRenderCtx {
                            palette,
                            colorblind: general.colorblind_mode,
                            show_gender_markers: general.show_gender_markers,
                            animated_eicons: general.animated_eicons,
                            base_font_size: (general.font_size * 0.92).max(11.5),
                            characters: &chars,
                            images,
                            revealed_spoilers,
                            scope_id,
                            hover_preview_links: true,
                            allow_visualiser_embeds: false,
                            inlines: None,
                            underline_users: false,
                            pinned_eicons: &general.pinned_eicons,
                            eicon_categories: &general.eicon_categories,
                            char_pinned_eicons: &sess.char_settings.favorite_eicons,
                        };
                        if let Some(act) = render_bbcode(ui, &nodes, &mut rctx) {
                            actions.push(act.into());
                            sub_clicked = true;
                        }
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    if ui
                        .small_button("×")
                        .on_hover_text("Remove from history")
                        .clicked()
                    {
                        *remove_history_status = Some(entry.to_string());
                        sub_clicked = true;
                    }
                    if ui
                        .small_button(RichText::new("📌").color(if is_pinned {
                            palette.accent_hover
                        } else {
                            palette.text_muted
                        }))
                        .on_hover_text(if is_pinned {
                            "Unpin status"
                        } else {
                            "Pin status"
                        })
                        .clicked()
                    {
                        *toggle_pin_status = Some(entry.to_string());
                        sub_clicked = true;
                    }
                });
            });
        });

    let card_resp = frame_resp
        .response
        .interact(Sense::click())
        .on_hover_text("Click to load into status editor");
    ui.ctx()
        .data_mut(|d| d.insert_temp(card_id, card_resp.hovered()));
    if card_resp.clicked() && !sub_clicked {
        *pick_status = Some(entry.to_string());
    }
}
