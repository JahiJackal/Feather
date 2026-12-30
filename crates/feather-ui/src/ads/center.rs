//! Modernized Ad Center modal (`ActiveModal::AdCenter`):
//! - Left panel: filterable saved ad cards with full rendered BBCode, tag chips,
//!   Active/Disabled status pills, duplicate, and delete controls.
//! - Right panel: BBCode editor with full formatting toolbar, inline color picker,
//!   keyboard shortcuts, spellcheck + right-click menu, byte counter, and live BBCode preview.

use crate::bbcode_render::{render_bbcode, BBCodeRenderCtx};
use crate::fonts::bold_font_family;
use crate::media::ImageCache;
use crate::modals::{ModalAction, ModalStates};
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, Vec2};
use fchat_bbcode::{truncate_bbcode_safe, BBCodeParser};
use fchat_core::ChatSession;
use fchat_storage::AdEntry;
use std::collections::HashSet;
use uuid::Uuid;

const AD_FILTER_ID: &str = "ad_center_filter_text";

mod editor;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_ad_center_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let ctx = ui.ctx().clone();
    // Auto-select first ad if none is selected yet and ads exist
    if modals.ad_edit_id.is_none() {
        if let Some(first) = sess.char_settings.ads.first() {
            modals.ad_edit_id = Some(first.id.clone());
            modals.ad_edit_tags = first.tags.join(", ");
            modals.ad_edit_content = first.content.clone();
        }
    }

    let mut filter_text = ctx.data(|d| {
        d.get_temp::<String>(modals.widget_id(AD_FILTER_ID))
            .unwrap_or_default()
    });
    let bb_parser = BBCodeParser::chat().with_disallowed(general.disallowed_tags.clone());

    // ─── TOP ACTION BAR ─────────────────────────────────────────
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("+ New Ad").strong().color(Color32::WHITE))
                    .fill(palette.accent)
                    .corner_radius(CornerRadius::same(6)),
            )
            .clicked()
        {
            let id = Uuid::new_v4().to_string();
            sess.char_settings.ads.push(AdEntry {
                id: id.clone(),
                disabled: false,
                tags: vec!["default".into()],
                content: String::new(),
            });
            modals.ad_edit_id = Some(id);
            modals.ad_edit_tags = "default".into();
            modals.ad_edit_content.clear();
            sess.save_char_settings();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let active_count = sess.active_ad_campaign_count();
            if active_count > 0 {
                let green = Color32::from_rgb(72, 196, 120);
                let label = if active_count == 1 {
                    "● Campaign Active".to_string()
                } else {
                    format!("● {active_count} Campaigns Active")
                };
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(72, 196, 120, 32))
                    .stroke(Stroke::new(1.0_f32, green))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(label)
                                .small()
                                .family(bold_font_family())
                                .color(green),
                        );
                    });
            }
            let enabled_cnt = sess
                .char_settings
                .ads
                .iter()
                .filter(|a| !a.disabled)
                .count();
            ui.label(
                RichText::new(format!(
                    "{} saved • {} enabled",
                    sess.char_settings.ads.len(),
                    enabled_cnt
                ))
                .small()
                .color(palette.text_muted),
            );
        });
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);

    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let list_w = (total_w * 0.38).clamp(270.0, 390.0);
    let gap = 12.0_f32;

    ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // ─── LEFT: SAVED ADS LIST WITH RENDERED BBCODE ──────────
                ui.allocate_ui_with_layout(
                    Vec2::new(list_w, total_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        egui::Frame::new()
                            .fill(palette.sidebar_bg)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_min_size(ui.available_size());

                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut filter_text)
                                            .hint_text("Filter ads by tag or text...")
                                            .desired_width((ui.available_width() - 28.0).max(120.0)),
                                    );
                                    if !filter_text.is_empty() && ui.small_button("×").clicked() {
                                        filter_text.clear();
                                    }
                                });
                                ui.add_space(6.0);

                                let shared_state = sess.shared.clone();
                                let chars = shared_state.characters_read();
                                let fq = filter_text.trim().to_lowercase();
                                let mut select_ad: Option<(String, String, String)> = None;
                                let mut remove_idx: Option<usize> = None;
                                let mut duplicate_idx: Option<usize> = None;
                                let mut toggled_dirty = false;

                                ScrollArea::vertical()
                                    .id_salt("ad_center_saved_list")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if sess.char_settings.ads.is_empty() {
                                            ui.add_space(16.0);
                                            ui.label(
                                                RichText::new("No saved ads yet.\nClick '+ New Ad' to create one.")
                                                    .color(palette.text_muted),
                                            );
                                            return;
                                        }

                                        let mut shown = 0usize;
                                        for (idx, ad) in sess.char_settings.ads.iter_mut().enumerate() {
                                            if !fq.is_empty() {
                                                let tag_hit = ad
                                                    .tags
                                                    .iter()
                                                    .any(|t| t.to_lowercase().contains(&fq));
                                                let body_hit = ad.content.to_lowercase().contains(&fq);
                                                if !tag_hit && !body_hit {
                                                    continue;
                                                }
                                            }
                                            shown += 1;
                                            let selected =
                                                modals.ad_edit_id.as_deref() == Some(ad.id.as_str());
                                            let stroke = if selected {
                                                Stroke::new(2.0_f32, palette.accent)
                                            } else {
                                                Stroke::new(1.0_f32, palette.border)
                                            };
                                            let fill = if selected {
                                                palette.ad_bg
                                            } else {
                                                palette.panel_bg
                                            };

                                            let mut clicked_ctrl = false;
                                            let card_resp = egui::Frame::new()
                                                .fill(fill)
                                                .stroke(stroke)
                                                .corner_radius(CornerRadius::same(7))
                                                .inner_margin(egui::Margin::same(8))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());

                                                    // Header row: Active/Off toggle pill + tag chips + dup/delete
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                                        let (pill_lbl, pill_col) = if ad.disabled {
                                                            ("OFF", palette.text_muted)
                                                        } else {
                                                            ("ACTIVE", Color32::from_rgb(72, 196, 120))
                                                        };
                                                        let pill_btn = egui::Button::new(
                                                            RichText::new(pill_lbl)
                                                                .size(10.0)
                                                                .family(bold_font_family())
                                                                .color(pill_col),
                                                        )
                                                        .fill(Color32::from_rgba_unmultiplied(
                                                            pill_col.r(),
                                                            pill_col.g(),
                                                            pill_col.b(),
                                                            32,
                                                        ))
                                                        .stroke(Stroke::new(1.0_f32, pill_col))
                                                        .corner_radius(CornerRadius::same(4));
                                                        if ui
                                                            .add(pill_btn)
                                                            .on_hover_text("Toggle whether this ad is enabled for campaigns")
                                                            .clicked()
                                                        {
                                                            ad.disabled = !ad.disabled;
                                                            toggled_dirty = true;
                                                            clicked_ctrl = true;
                                                        }

                                                        for tag in &ad.tags {
                                                            egui::Frame::new()
                                                                .fill(palette.sidebar_bg)
                                                                .stroke(Stroke::new(1.0_f32, palette.border))
                                                                .corner_radius(CornerRadius::same(4))
                                                                .inner_margin(egui::Margin::symmetric(5, 1))
                                                                .show(ui, |ui| {
                                                                    ui.label(
                                                                        RichText::new(tag)
                                                                            .size(10.5)
                                                                            .color(palette.accent_hover),
                                                                    );
                                                                });
                                                        }

                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(egui::Align::Center),
                                                            |ui| {
                                                                if ui
                                                                    .small_button(
                                                                        RichText::new("×")
                                                                            .color(palette.danger),
                                                                    )
                                                                    .on_hover_text("Delete ad")
                                                                    .clicked()
                                                                {
                                                                    remove_idx = Some(idx);
                                                                    clicked_ctrl = true;
                                                                }
                                                                if ui
                                                                    .small_button("Dup")
                                                                    .on_hover_text("Duplicate ad")
                                                                    .clicked()
                                                                {
                                                                    duplicate_idx = Some(idx);
                                                                    clicked_ctrl = true;
                                                                }
                                                            },
                                                        );
                                                    });

                                                    ui.add_space(4.0);
                                                    if ad.content.trim().is_empty() {
                                                        ui.label(
                                                            RichText::new("(Empty ad — click to edit)")
                                                                .small()
                                                                .family(crate::fonts::italic_font_family())
                                                                .color(palette.text_muted),
                                                        );
                                                    } else {
                                                        // Render real BBCode preview (safely truncated for scannability)
                                                        let snippet = truncate_bbcode_safe(&ad.content, 200)
                                                            .unwrap_or_else(|| ad.content.clone());
                                                        let nodes = bb_parser.parse(&snippet);
                                                        let scope = format!("adcard:{}", ad.id);
                                                        let mut rctx = BBCodeRenderCtx {
                                                            palette,
                                                            colorblind: general.colorblind_mode,
                                                            show_gender_markers: general.show_gender_markers,
                                                            animated_eicons: general.animated_eicons,
                                                            base_font_size: (general.font_size * 0.88).max(11.0),
                                                            characters: &chars,
                                                            images,
                                                            revealed_spoilers,
                                                            scope_id: &scope,
                                                            hover_preview_links: false,
                                                            allow_visualiser_embeds: false,
                                                            inlines: None,
                                                            underline_users: false,
                                                            pinned_eicons: &general.pinned_eicons,
                                                            eicon_categories: &general.eicon_categories,
                                                            char_pinned_eicons: &sess.char_settings.favorite_eicons,
                                                        };
                                                        if let Some(act) = render_bbcode(ui, &nodes, &mut rctx) {
                                                            actions.push(act.into());
                                                            clicked_ctrl = true;
                                                        }
                                                    }
                                                })
                                                .response;

                                            // Select the ad when clicking anywhere on the card body without
                                            // registering an overlapping Sense::click() that would steal hits
                                            // from the ACTIVE/OFF, Dup, and Delete buttons.
                                            let card_clicked = !clicked_ctrl
                                                && ui.rect_contains_pointer(card_resp.rect)
                                                && ui.input(|i| i.pointer.primary_clicked());
                                            if card_clicked {
                                                select_ad = Some((
                                                    ad.id.clone(),
                                                    ad.tags.join(", "),
                                                    ad.content.clone(),
                                                ));
                                            }
                                            ui.add_space(6.0);
                                        }

                                        if shown == 0 {
                                            ui.label(
                                                RichText::new("No ads match your filter.")
                                                    .family(crate::fonts::italic_font_family())
                                                    .color(palette.text_muted),
                                            );
                                        }
                                    });

                                if toggled_dirty {
                                    sess.save_char_settings();
                                }
                                if let Some((id, tags, content)) = select_ad {
                                    modals.ad_edit_id = Some(id);
                                    modals.ad_edit_tags = tags;
                                    modals.ad_edit_content = content;
                                }
                                if let Some(idx) = duplicate_idx {
                                    if let Some(orig) = sess.char_settings.ads.get(idx).cloned() {
                                        let new_id = Uuid::new_v4().to_string();
                                        let mut copy = orig;
                                        copy.id = new_id.clone();
                                        modals.ad_edit_id = Some(new_id);
                                        modals.ad_edit_tags = copy.tags.join(", ");
                                        modals.ad_edit_content = copy.content.clone();
                                        sess.char_settings.ads.insert(idx + 1, copy);
                                        sess.save_char_settings();
                                    }
                                }
                                if let Some(idx) = remove_idx {
                                    let removed = sess.char_settings.ads.remove(idx);
                                    if modals.ad_edit_id.as_deref() == Some(removed.id.as_str()) {
                                        if let Some(next) = sess.char_settings.ads.first() {
                                            modals.ad_edit_id = Some(next.id.clone());
                                            modals.ad_edit_tags = next.tags.join(", ");
                                            modals.ad_edit_content = next.content.clone();
                                        } else {
                                            modals.ad_edit_id = None;
                                        }
                                    }
                                    sess.save_char_settings();
                                }
                            });
                    },
                );

                // ─── RIGHT: MODERN BBCODE AD EDITOR + LIVE PREVIEW ──────
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), total_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        egui::Frame::new()
                            .fill(palette.panel_bg)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_min_size(ui.available_size());

                                ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
                                ScrollArea::vertical()
                                    .id_salt("ad_center_editor")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        editor::render(
                                            ui, modals, sess, general, palette, images,
                                            revealed_spoilers, actions, &bb_parser,
                                        );
                                    });
                            });
                    },
                );
    });

    ctx.data_mut(|d| {
        d.insert_temp(modals.widget_id(AD_FILTER_ID), filter_text);
    });
}
