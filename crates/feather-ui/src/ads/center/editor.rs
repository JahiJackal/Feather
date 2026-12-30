use super::*;
use crate::bbcode::editor::eicon;

const AD_SAVED_UNTIL_ID: &str = "ad_center_saved_until";

fn parse_tags(raw: &str) -> Vec<String> {
    let mut tags: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if tags.is_empty() {
        tags.push("default".into());
    }
    tags
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    sess: &mut ChatSession,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
    bb_parser: &BBCodeParser,
) {
    let ctx = ui.ctx().clone();
    let mut saved_until = ctx.data(|d| {
        d.get_temp::<f64>(modals.widget_id(AD_SAVED_UNTIL_ID))
            .unwrap_or(0.0)
    });
    let now_secs = ctx.input(|i| i.time);

    let Some(edit_id) = modals.ad_edit_id.clone() else {
        ui.add_space(24.0);
        ui.label(
            RichText::new("Select an ad on the left or click '+ New Ad' to start editing.")
                .color(palette.text_muted),
        );
        return;
    };

    let ad_edit_id = modals.widget_id(eicon::AD_INPUT_ID);

    // 1. Tags input row
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Tags:")
                .family(bold_font_family())
                .color(palette.text_primary),
        );
        ui.add(
            egui::TextEdit::singleline(&mut modals.ad_edit_tags)
                .hint_text("default, fantasy, sci-fi...")
                .desired_width(ui.available_width()),
        );
    });
    ui.add_space(6.0);

    // 2. BBCode Formatting Toolbar, Color Picker & Keyboard Shortcuts
    let result = modals.character.ad_toolbar.modal(
        ui,
        ad_edit_id,
        &mut modals.character.ad_edit_content,
        palette,
    );
    if result.open_picker {
        eicon::open(modals);
    }
    let mut save_now = result.submit;
    let show_preview = modals.ad_toolbar.preview;

    // 4. Multiline BBCode editor with spellcheck & context menu
    crate::bbcode::editor::Input::Ad {
        preview: show_preview,
    }
    .show(
        ui,
        ad_edit_id,
        &mut modals.ad_edit_content,
        general,
        palette,
        Some(sess),
        images,
    );

    // Byte counter + unsaved status
    let max_bytes = sess.vars.lfrp_max.max(1);
    let cur_bytes = modals.ad_edit_content.len();
    let over_limit = cur_bytes > max_bytes;
    let is_dirty = sess
        .char_settings
        .ads
        .iter()
        .find(|a| a.id == edit_id)
        .map(|a| a.content != modals.ad_edit_content || a.tags != parse_tags(&modals.ad_edit_tags))
        .unwrap_or(false);

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let cnt_col = if over_limit {
            palette.danger
        } else if cur_bytes * 10 > max_bytes * 8 {
            palette.warning
        } else {
            palette.text_muted
        };
        ui.label(
            RichText::new(format!("{cur_bytes} / {max_bytes} bytes"))
                .small()
                .color(cnt_col),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_enabled(
                    !over_limit,
                    egui::Button::new(RichText::new("💾 Save Ad").strong().color(Color32::WHITE))
                        .fill(palette.accent)
                        .corner_radius(CornerRadius::same(6)),
                )
                .clicked()
            {
                save_now = true;
            }
            if is_dirty && ui.button("Revert").clicked() {
                if let Some(ad) = sess.char_settings.ads.iter().find(|a| a.id == edit_id) {
                    modals.ad_edit_tags = ad.tags.join(", ");
                    modals.ad_edit_content = ad.content.clone();
                }
            }
            let status = if is_dirty {
                Some(RichText::new("• Unsaved changes").color(palette.warning))
            } else if now_secs < saved_until {
                Some(RichText::new("✓ Saved").color(Color32::from_rgb(72, 196, 120)))
            } else {
                None
            };
            if let Some(status) = status {
                ui.add(egui::Label::new(status.small()).truncate());
            }
        });
    });

    if save_now && !over_limit {
        if let Some(ad) = sess.char_settings.ads.iter_mut().find(|a| a.id == edit_id) {
            ad.tags = parse_tags(&modals.ad_edit_tags);
            ad.content = modals.ad_edit_content.clone();
            sess.save_char_settings();
            saved_until = now_secs + 3.0;
        }
    }

    // 5. Live BBCode Preview Card
    if show_preview {
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(palette.ad_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("LIVE PREVIEW")
                        .size(10.0)
                        .family(bold_font_family())
                        .color(palette.text_muted),
                );
                ui.add_space(3.0);
                ScrollArea::vertical()
                    .id_salt("ad_center_live_preview")
                    .max_height((ui.available_height()).clamp(90.0, 200.0))
                    .show(ui, |ui| {
                        if modals.ad_edit_content.trim().is_empty() {
                            ui.label(
                                RichText::new("Start typing above to preview your formatted ad...")
                                    .small()
                                    .family(crate::fonts::italic_font_family())
                                    .color(palette.text_muted),
                            );
                        } else {
                            let chars = sess.characters_read();
                            let nodes = bb_parser.parse(&modals.ad_edit_content);
                            let mut rctx = BBCodeRenderCtx {
                                palette,
                                colorblind: general.colorblind_mode,
                                show_gender_markers: general.show_gender_markers,
                                animated_eicons: general.animated_eicons,
                                base_font_size: general.font_size,
                                characters: &chars,
                                images,
                                revealed_spoilers,
                                scope_id: "ad_center_preview",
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
                        }
                    });
            });
    }
    ctx.data_mut(|d| d.insert_temp(modals.widget_id(AD_SAVED_UNTIL_ID), saved_until));
}
