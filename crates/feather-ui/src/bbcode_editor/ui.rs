//! Centered modal UI for the Profile & Guestbook BBCode Editor tool.

use super::preview::show_preview_pane;
use super::works_ui::{show_saved_works_sidebar, show_works_bar};
use super::{EditorTarget, PROFILE_CHAR_LIMIT};
use crate::bbcode::editor::{eicon, Input};
use crate::fonts::bold_font_family;
use crate::media::ImageCache;
use crate::modals::surface::{body_height_before_actions, primary_button};
use crate::modals::{show_centered_modal, ModalAction, ModalStates};
use crate::profile::cache::ProfileCache;
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::{Color32, CornerRadius, Id, RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_core::ChatSession;
use std::collections::HashSet;

#[allow(clippy::too_many_arguments)]
pub fn show_bbcode_editor_modal(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    session: Option<&ChatSession>,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
    profiles: &ProfileCache,
    loading_profiles: &HashSet<String>,
    revealed_spoilers: &mut HashSet<String>,
    actions: &mut Vec<ModalAction>,
) {
    let now_secs = ctx.input(|i| i.time);
    modals.bbcode_editor.ensure_loaded();
    let own_char = session.map(|s| s.own_character.clone());
    let own_key = own_char.as_deref().map(str::to_lowercase);
    let own_profile = own_key.as_deref().and_then(|k| profiles.get(k));
    let loading_own_profile = own_key
        .as_deref()
        .is_some_and(|k| loading_profiles.contains(k));

    // Complete a pending "Load My Profile" request as soon as the profile arrives.
    if modals.bbcode_editor.pending_profile_load {
        if let Some(prof) = own_profile {
            modals
                .bbcode_editor
                .replace_draft(prof.description.clone());
            modals.bbcode_editor.pending_profile_load = false;
            modals.bbcode_editor.set_status(
                format!("Loaded profile description for {}", prof.name),
                false,
                now_secs + 3.5,
            );
        } else if !loading_own_profile {
            modals.bbcode_editor.pending_profile_load = false;
            modals.bbcode_editor.set_status(
                "Could not load profile description.",
                true,
                now_secs + 3.5,
            );
        }
    }

    let edit_id = Id::new(eicon::BBCODE_EDITOR_INPUT_ID);
    let mut open = true;
    let mut open_picker_req = false;

    show_centered_modal(
        ctx,
        "bbcode_editor_modal",
        "BBCode Editor",
        [1180.0, 780.0],
        palette,
        &mut open,
        |ui| {
            // Top bars: Profile/Guestbook mode + Preview toggle, then Saved Works controls
            show_mode_bar(ui, &mut modals.bbcode_editor, palette);
            ui.add_space(4.0);
            show_works_bar(ui, edit_id, &mut modals.bbcode_editor, now_secs, palette);
            ui.add_space(6.0);

            let body_h = (body_height_before_actions(ui) - 6.0).max(180.0);
            let total_w = ui.available_width().floor();
            let show_saved = modals.bbcode_editor.show_saved_panel;
            let show_preview = modals.bbcode_editor.toolbar.preview;
            let gap = 12.0_f32;

            let (body_rect, _) =
                ui.allocate_exact_size(Vec2::new(total_w, body_h), Sense::hover());

            let saved_w = if show_saved {
                (total_w * 0.24).clamp(200.0, 270.0).floor()
            } else {
                0.0
            };
            let work_x = if show_saved {
                body_rect.left() + saved_w + gap
            } else {
                body_rect.left()
            };
            let work_w = (body_rect.right() - work_x).max(200.0);
            let left_w = if show_preview {
                ((work_w - gap) * 0.5).floor().max(180.0)
            } else {
                work_w
            };

            // Optional left Saved Works drawer
            if show_saved {
                let saved_rect = egui::Rect::from_min_max(
                    body_rect.min,
                    egui::pos2(body_rect.left() + saved_w, body_rect.bottom()),
                );
                let mut saved_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(saved_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                saved_ui.set_clip_rect(saved_rect.expand(1.0));
                show_saved_works_sidebar(
                    &mut saved_ui,
                    edit_id,
                    &mut modals.bbcode_editor,
                    now_secs,
                    palette,
                );
            }

            let left_rect = egui::Rect::from_min_max(
                egui::pos2(work_x, body_rect.top()),
                egui::pos2(work_x + left_w, body_rect.bottom()),
            );

            // Left column: extended Standard BBCode toolbar + multiline editor
            let mut left_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            left_ui.set_clip_rect(left_rect.expand(1.0));
            open_picker_req = show_editor_pane(
                &mut left_ui,
                edit_id,
                &mut modals.bbcode_editor,
                session,
                general,
                palette,
                images,
            );

            // Right column: live Standard BBCode preview (Profile or Guestbook)
            if show_preview {
                let right_rect = egui::Rect::from_min_max(
                    egui::pos2(left_rect.right() + gap, body_rect.top()),
                    body_rect.max,
                );
                let mut right_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(right_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                right_ui.set_clip_rect(right_rect.expand(1.0));
                show_preview_pane(
                    &mut right_ui,
                    &mut modals.bbcode_editor,
                    session,
                    own_profile,
                    general,
                    palette,
                    images,
                    revealed_spoilers,
                    actions,
                );
            }

            ui.separator();
            show_action_bar(
                ui,
                edit_id,
                &mut modals.bbcode_editor,
                own_char.as_deref(),
                own_profile.map(|p| (p.name.as_str(), p.description.as_str())),
                loading_own_profile,
                now_secs,
                palette,
                actions,
            );
        },
    );

    if open_picker_req {
        eicon::open(modals);
    } else if !open {
        modals.dismiss();
    }
}

fn show_mode_bar(
    ui: &mut egui::Ui,
    ed: &mut super::BbcodeEditorState,
    palette: &ThemePalette,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            RichText::new("Mode:")
                .small()
                .strong()
                .color(palette.text_muted),
        );
        for target in EditorTarget::ALL {
            let active = ed.target == target;
            let btn = egui::Button::new(
                RichText::new(target.label())
                    .small()
                    .family(if active {
                        bold_font_family()
                    } else {
                        egui::FontFamily::Proportional
                    })
                    .color(if active {
                        Color32::WHITE
                    } else {
                        palette.text_primary
                    }),
            )
            .fill(if active {
                palette.accent
            } else {
                palette.panel_bg
            })
            .stroke(Stroke::new(
                1.0_f32,
                if active {
                    palette.accent_hover
                } else {
                    palette.border
                },
            ))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(82.0, 24.0));
            if ui
                .add(btn)
                .on_hover_text(match target {
                    EditorTarget::Profile => {
                        "Preview as an F-List profile description (50,000 character limit)"
                    }
                    EditorTarget::Guestbook => "Preview as an F-List guestbook post",
                })
                .clicked()
            {
                ed.target = target;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let preview_on = ed.toolbar.preview;
            let preview_btn = egui::Button::new(
                RichText::new(if preview_on {
                    "Hide Preview"
                } else {
                    "Show Preview"
                })
                .small()
                .color(if preview_on {
                    palette.accent_hover
                } else {
                    palette.text_muted
                }),
            )
            .fill(palette.panel_bg)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(92.0, 24.0));
            if ui
                .add(preview_btn)
                .on_hover_text("Toggle live BBCode preview (Ctrl+Shift+P)")
                .clicked()
            {
                ed.toolbar.preview = !ed.toolbar.preview;
            }

            let char_count = ed.draft.chars().count();
            let byte_count = ed.draft.len();
            let (counter_text, counter_col) = match ed.target {
                EditorTarget::Profile => {
                    let col = if char_count > PROFILE_CHAR_LIMIT {
                        palette.danger
                    } else if char_count > PROFILE_CHAR_LIMIT * 9 / 10 {
                        palette.warning
                    } else {
                        palette.text_muted
                    };
                    (
                        format!("{char_count} / {PROFILE_CHAR_LIMIT} chars · {byte_count} bytes"),
                        col,
                    )
                }
                EditorTarget::Guestbook => (
                    format!("{char_count} chars · {byte_count} bytes"),
                    palette.text_muted,
                ),
            };
            ui.label(RichText::new(counter_text).small().color(counter_col));
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn show_editor_pane(
    ui: &mut egui::Ui,
    edit_id: Id,
    ed: &mut super::BbcodeEditorState,
    session: Option<&ChatSession>,
    general: &mut Preferences,
    palette: &ThemePalette,
    images: &mut ImageCache,
) -> bool {
    let outcome = ed
        .toolbar
        .modal_standard(ui, edit_id, &mut ed.draft, palette);
    ui.add_space(4.0);

    let scroll = ui.spacing().scroll;
    let scroll_reserve = scroll.bar_width + scroll.bar_inner_margin + scroll.bar_outer_margin + 4.0;
    let rem_h = ui.available_height().max(100.0);

    egui::Frame::new()
        .fill(palette.input_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let inner_h = (rem_h - 14.0).max(80.0);
            ui.set_width(ui.available_width());
            ui.set_min_height(inner_h);
            let inner_w = (ui.available_width() - scroll_reserve).max(140.0);
            ScrollArea::vertical()
                .id_salt("bbcode_editor_input_scroll")
                .max_height(inner_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Input::Standard {
                        size: Vec2::new(inner_w, (inner_h - 2.0).max(76.0)),
                        hint: ed.target.input_hint(),
                    }
                    .show(ui, edit_id, &mut ed.draft, general, palette, session, images);
                });
        });

    outcome.open_picker
}

#[allow(clippy::too_many_arguments)]
fn show_action_bar(
    ui: &mut egui::Ui,
    edit_id: Id,
    ed: &mut super::BbcodeEditorState,
    own_char: Option<&str>,
    own_profile: Option<(&str, &str)>,
    loading_own_profile: bool,
    now_secs: f64,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let w = ui.available_width();
    let h = ui.spacing().interact_size.y.max(28.0);
    ui.allocate_ui_with_layout(
        Vec2::new(w, h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let can_copy = !ed.draft.is_empty();
            if ui
                .add_enabled(can_copy, primary_button("Copy BBCode", palette.accent))
                .on_hover_text("Copy the raw BBCode to your clipboard")
                .clicked()
            {
                ui.ctx().copy_text(ed.draft.clone());
                ed.set_status("✓ Copied BBCode to clipboard", false, now_secs + 2.5);
            }

            if let Some(char_name) = own_char {
                let busy = ed.pending_profile_load && loading_own_profile;
                let label = if busy {
                    "Loading Profile..."
                } else {
                    "Load My Profile"
                };
                if ui
                    .add_enabled(!busy, egui::Button::new(label))
                    .on_hover_text(format!(
                        "Load {char_name}'s current F-List profile description into the editor"
                    ))
                    .clicked()
                {
                    if let Some((name, desc)) = own_profile {
                        ed.replace_draft(desc.to_owned());
                        ed.set_status(
                            format!("Loaded profile description for {name}"),
                            false,
                            now_secs + 3.5,
                        );
                        ui.memory_mut(|m| m.request_focus(edit_id));
                    } else {
                        ed.pending_profile_load = true;
                        actions.push(ModalAction::FetchProfile(char_name.to_owned()));
                    }
                }
            }

            if ui
                .add_enabled(!ed.draft.is_empty(), egui::Button::new("Clear"))
                .on_hover_text("Clear editor text (can be restored)")
                .clicked()
            {
                ed.replace_draft(String::new());
                ed.set_status("Editor cleared", false, now_secs + 3.0);
                ui.memory_mut(|m| m.request_focus(edit_id));
            }

            if ed.undo_draft.is_some()
                && ui
                    .button("Restore")
                    .on_hover_text("Restore the previous draft")
                    .clicked()
            {
                ed.restore_undo();
                ed.set_status("Restored previous draft", false, now_secs + 2.5);
                ui.memory_mut(|m| m.request_focus(edit_id));
            }

            if let Some((msg, is_err)) = ed.active_status(now_secs) {
                let col = if is_err {
                    palette.danger
                } else {
                    palette.success
                };
                ui.add(egui::Label::new(RichText::new(msg).small().color(col)).truncate());
            }
        },
    );
}
