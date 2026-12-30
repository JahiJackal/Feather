use super::{channels, LauncherAction};
use crate::fonts::bold_font_family;
use crate::modals::{ActiveModal, ModalStates};
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, Vec2};
use fchat_core::ChatSession;
use fchat_storage::AdEntry;

/// Produce a compact plain-text single-line preview of an ad's BBCode body.
fn ad_plain_preview(content: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut prev_space = true;
    for ch in content.chars() {
        match ch {
            '[' => in_tag = true,
            ']' if in_tag => in_tag = false,
            _ if in_tag => {}
            c if c.is_whitespace() => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            c => {
                out.push(c);
                prev_space = false;
            }
        }
        if out.chars().count() >= max_chars + 1 {
            break;
        }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return content
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(max_chars)
            .collect();
    }
    let count = trimmed.chars().count();
    if count > max_chars {
        let mut s: String = trimmed.chars().take(max_chars).collect();
        s.push('…');
        s
    } else {
        trimmed.to_string()
    }
}

/// Render the right-hand Campaign Builder panel.
/// Returns the number of currently matching enabled ads.
pub(super) fn render_campaign_builder(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    sess: &ChatSession,
    palette: &ThemePalette,
    next_tab: &mut ActiveModal,
    actions: &mut Vec<LauncherAction>,
) -> usize {
    let mut matching_ads_count = 0usize;
    let green = Color32::from_rgb(72, 196, 120);

    egui::Frame::new()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::same(10),
        ))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());

            ScrollArea::vertical()
                .id_salt("ad_launcher_body_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // ─── CAMPAIGN NAME ──────────────────────────────────
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Campaign Name:")
                                .family(bold_font_family())
                                .color(palette.text_primary),
                        );
                        let name_w = (ui.available_width()
                            - if modals.launcher_campaign_id.is_some() {
                                92.0
                            } else {
                                4.0
                            })
                        .max(120.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut modals.launcher_name)
                                .hint_text("e.g. Fantasy RP, Late Night...")
                                .desired_width(name_w),
                        );
                        if modals.launcher_campaign_id.is_some()
                            && ui
                                .small_button("New Draft")
                                .on_hover_text("Start configuring a separate campaign")
                                .clicked()
                        {
                            actions.push(LauncherAction::NewDraft);
                        }
                    });
                    ui.add_space(8.0);

                    // ─── CARD 1: SELECT ADS (BY TAGS OR SPECIFIC ADS) ───
                    let enabled_ads: Vec<&AdEntry> = sess
                        .char_settings
                        .ads
                        .iter()
                        .filter(|a| !a.disabled && !a.content.trim().is_empty())
                        .collect();

                    let mut all_tags: Vec<String> = enabled_ads
                        .iter()
                        .flat_map(|a| a.tags.iter().cloned())
                        .collect();
                    all_tags.sort_by_key(|t| t.to_lowercase());
                    all_tags.dedup();

                    matching_ads_count = if modals.launcher_use_specific_ads {
                        enabled_ads
                            .iter()
                            .filter(|a| modals.launcher_ad_ids.contains(&a.id))
                            .count()
                    } else if modals.launcher_tags.is_empty() {
                        enabled_ads.len()
                    } else {
                        enabled_ads
                            .iter()
                            .filter(|a| a.tags.iter().any(|t| modals.launcher_tags.contains(t)))
                            .count()
                    };

                    render_ads_card(
                        ui,
                        modals,
                        palette,
                        &enabled_ads,
                        &all_tags,
                        matching_ads_count,
                        next_tab,
                    );

                    ui.add_space(8.0);

                    // ─── CARD 2: SELECT TARGET CHANNELS ─────────────────
                    channels::render_channels_card(ui, modals, sess, palette, green);

                    ui.add_space(8.0);

                    // ─── CARD 3: SCHEDULE & ROTATION ────────────────────
                    egui::Frame::new()
                        .fill(palette.sidebar_bg)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::same(10),
        ))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("3. Schedule & Rotation")
                                    .family(bold_font_family())
                                    .color(palette.text_primary),
                            );
                            ui.add_space(4.0);
                            ui.checkbox(
                                &mut modals.launcher_random,
                                "Randomize ad rotation order",
                            );
                            ui.add_space(4.0);
                            let slider_w = (ui.available_width() * 0.38).clamp(80.0, 180.0);
                            ui.spacing_mut().slider_width = slider_w;
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Campaign duration:");
                                ui.add(
                                    egui::Slider::new(&mut modals.launcher_timeout_mins, 30..=180)
                                        .suffix(" min"),
                                );
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Min post interval:");
                                ui.add(
                                    egui::Slider::new(&mut modals.launcher_interval_mins, 10..=60)
                                        .suffix(" min"),
                                );
                            });
                        });
                });
        });

    matching_ads_count
}

fn render_ads_card(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    palette: &ThemePalette,
    enabled_ads: &[&AdEntry],
    all_tags: &[String],
    matching_ads_count: usize,
    next_tab: &mut ActiveModal,
) {
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(crate::theme::density_margin(
            ui.ctx(),
            egui::Margin::same(10),
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("1. Select Ads")
                        .family(bold_font_family())
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(format!(
                        "({matching_ads_count} matching ad{})",
                        if matching_ads_count == 1 { "" } else { "s" }
                    ))
                    .small()
                    .color(if matching_ads_count > 0 {
                        palette.accent_hover
                    } else {
                        palette.warning
                    }),
                );

                ui.add_space(6.0);
                for (label, specific) in [("By Tags", false), ("Specific Ads", true)] {
                    let active = modals.launcher_use_specific_ads == specific;
                    let btn = egui::Button::new(RichText::new(label).small().color(if active {
                        Color32::WHITE
                    } else {
                        palette.text_primary
                    }))
                    .fill(if active {
                        palette.accent
                    } else {
                        palette.panel_bg
                    })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if active {
                            palette.accent
                        } else {
                            palette.border
                        },
                    ))
                    .corner_radius(CornerRadius::same(4));
                    if ui.add(btn).clicked() {
                        modals.launcher_use_specific_ads = specific;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if modals.launcher_use_specific_ads {
                        if !modals.launcher_ad_ids.is_empty() && ui.small_button("None").clicked() {
                            modals.launcher_ad_ids.clear();
                        }
                        if !enabled_ads.is_empty() && ui.small_button("All").clicked() {
                            modals.launcher_ad_ids =
                                enabled_ads.iter().map(|a| a.id.clone()).collect();
                        }
                    } else {
                        if !modals.launcher_tags.is_empty() && ui.small_button("Clear").clicked() {
                            modals.launcher_tags.clear();
                        }
                        if !all_tags.is_empty() && ui.small_button("All").clicked() {
                            modals.launcher_tags = all_tags.iter().cloned().collect();
                        }
                    }
                });
            });

            if enabled_ads.is_empty() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("No enabled ads yet.")
                            .family(crate::fonts::italic_font_family())
                            .color(palette.text_muted),
                    );
                    if ui.small_button("Create ads in Ad Center →").clicked() {
                        *next_tab = ActiveModal::AdCenter;
                    }
                });
                return;
            }

            if modals.launcher_use_specific_ads {
                ui.label(
                    RichText::new("Pick the exact ads to rotate in this campaign.")
                        .small()
                        .color(palette.text_muted),
                );
                ui.add_space(4.0);
                ScrollArea::vertical()
                    .id_salt("ad_launcher_specific_ads_scroll")
                    .max_height(130.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for ad in enabled_ads {
                            let mut checked = modals.launcher_ad_ids.contains(&ad.id);
                            let preview = ad_plain_preview(&ad.content, 72);
                            let tag_prefix = if ad.tags.is_empty() {
                                String::new()
                            } else {
                                format!("[{}] ", ad.tags.join(", "))
                            };
                            let label = format!("{tag_prefix}{preview}");
                            let resp = ui.checkbox(&mut checked, label);
                            if resp.changed() {
                                if checked {
                                    modals.launcher_ad_ids.insert(ad.id.clone());
                                } else {
                                    modals.launcher_ad_ids.remove(&ad.id);
                                }
                            }
                            resp.on_hover_text(&ad.content);
                        }
                    });
            } else {
                ui.label(
                    RichText::new("Leave empty to rotate through all enabled ads.")
                        .small()
                        .color(palette.text_muted),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for t in all_tags {
                        let sel = modals.launcher_tags.contains(t);
                        let fill = if sel {
                            palette.accent
                        } else {
                            palette.panel_bg
                        };
                        let fg = if sel {
                            Color32::WHITE
                        } else {
                            palette.text_primary
                        };
                        let stroke = if sel {
                            Stroke::new(1.0_f32, palette.accent)
                        } else {
                            Stroke::new(1.0_f32, palette.border)
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(t).small().color(fg))
                                    .fill(fill)
                                    .stroke(stroke)
                                    .corner_radius(CornerRadius::same(12)),
                            )
                            .clicked()
                        {
                            if sel {
                                modals.launcher_tags.remove(t);
                            } else {
                                modals.launcher_tags.insert(t.clone());
                            }
                        }
                    }
                });
            }
        });
}
