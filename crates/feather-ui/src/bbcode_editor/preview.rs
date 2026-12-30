//! Live Standard-mode BBCode preview pane for Profile and Guestbook modes.

use super::{BbcodeEditorState, EditorTarget};
use crate::bbcode_render::BBCodeRenderCtx;
use crate::fonts::bold_font_family;
use crate::media::{add_avatar_image, ImageCache};
use crate::modals::surface::inset_frame;
use crate::modals::ModalAction;
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::{CornerRadius, RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_core::ChatSession;
use fchat_protocol::CharacterProfile;
use std::collections::{HashMap, HashSet};

const PREVIEW_SCOPE_ID: &str = "bbcode_editor_preview";

#[allow(clippy::too_many_arguments)]
pub(super) fn show_preview_pane(
    ui: &mut egui::Ui,
    ed: &mut BbcodeEditorState,
    session: Option<&ChatSession>,
    own_profile: Option<&CharacterProfile>,
    general: &Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let rem_h = ui.available_height().max(100.0);
    let spoiler_prefix = format!("{PREVIEW_SCOPE_ID}:");
    let has_revealed_spoilers = revealed_spoilers
        .iter()
        .any(|s| s.starts_with(&spoiler_prefix));

    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((rem_h - 22.0).max(80.0));

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("LIVE PREVIEW · {}", ed.target.preview_subtitle()))
                        .size(10.5)
                        .family(bold_font_family())
                        .color(palette.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if has_revealed_spoilers
                        && ui
                            .small_button("Hide Spoilers")
                            .on_hover_text("Re-conceal revealed [spoiler] blocks in the preview")
                            .clicked()
                    {
                        revealed_spoilers.retain(|s| !s.starts_with(&spoiler_prefix));
                    }
                });
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);

            let scroll = ui.spacing().scroll;
            let scroll_reserve =
                scroll.bar_width + scroll.bar_inner_margin + scroll.bar_outer_margin + 4.0;
            let preview_h = ui.available_height().max(80.0);
            let preview_w = (ui.available_width() - scroll_reserve).max(160.0);

            let empty_chars = HashMap::new();
            let chars_guard = session.map(|s| s.characters_read());
            let chars_ref = chars_guard.as_deref().unwrap_or(&empty_chars);
            let target = ed.target;
            let is_empty = ed.draft.trim().is_empty();
            let own_name = session.map(|s| s.own_character.as_str());
            let char_pins = session
                .map(|s| s.char_settings.favorite_eicons.as_slice())
                .unwrap_or(&[]);

            ScrollArea::vertical()
                .id_salt("bbcode_editor_preview_scroll")
                .max_height(preview_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(preview_w);
                    if is_empty {
                        ui.add_space(16.0);
                        ui.label(
                            RichText::new(match target {
                                EditorTarget::Profile => {
                                    "Start typing on the left to preview your formatted profile..."
                                }
                                EditorTarget::Guestbook => {
                                    "Start typing on the left to preview your guestbook post..."
                                }
                            })
                            .family(crate::fonts::italic_font_family())
                            .color(palette.text_muted),
                        );
                        return;
                    }

                    let prepared = ed.prepared_preview();
                    let mut render_body = |ui: &mut egui::Ui, images: &mut ImageCache| {
                        let mut rctx = BBCodeRenderCtx {
                            palette,
                            colorblind: general.colorblind_mode,
                            show_gender_markers: general.show_gender_markers,
                            animated_eicons: general.animated_eicons,
                            base_font_size: general.font_size,
                            characters: chars_ref,
                            images,
                            revealed_spoilers,
                            scope_id: PREVIEW_SCOPE_ID,
                            hover_preview_links: true,
                            allow_visualiser_embeds: true,
                            inlines: own_profile.map(|p| &p.inlines),
                            underline_users: true,
                            pinned_eicons: &general.pinned_eicons,
                            eicon_categories: &general.eicon_categories,
                            char_pinned_eicons: char_pins,
                        };
                        if let Some(act) = prepared.render(ui, &mut rctx) {
                            actions.push(act.into());
                        }
                    };

                    match target {
                        EditorTarget::Profile => {
                            egui::Frame::new()
                                .fill(palette.panel_bg)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width((preview_w - 26.0).max(120.0));
                                    render_body(ui, images);
                                });
                        }
                        EditorTarget::Guestbook => {
                            egui::Frame::new()
                                .fill(palette.panel_bg)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(7))
                                .inner_margin(egui::Margin::same(12))
                                .show(ui, |ui| {
                                    ui.set_width((preview_w - 26.0).max(120.0));
                                    show_guestbook_preview_header(ui, own_name, palette, images);
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.add_space(4.0);
                                    render_body(ui, images);
                                });
                        }
                    }
                });
        });
}

fn show_guestbook_preview_header(
    ui: &mut egui::Ui,
    own_name: Option<&str>,
    palette: &ThemePalette,
    images: &mut ImageCache,
) {
    let display_name = own_name.unwrap_or("Your Character");
    ui.horizontal(|ui| {
        if let Some(name) = own_name {
            if let Some((tex, sz)) = images.get_or_load_avatar(ui.ctx(), name) {
                add_avatar_image(ui, &tex, sz, 36.0, 5.0, Sense::hover());
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                ui.painter().rect_filled(rect, 5.0, palette.sidebar_bg);
            }
        } else {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
            ui.painter().rect_filled(rect, 5.0, palette.sidebar_bg);
        }
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.label(
                RichText::new(display_name)
                    .family(bold_font_family())
                    .color(palette.text_primary),
            );
            ui.label(
                RichText::new("posted just now")
                    .small()
                    .color(palette.text_muted),
            );
        });
    });
}
