//! Saved Works title/save bar and collapsible previous-works drawer for the BBCode Editor.

use super::{BbcodeEditorState, EditorTarget};
use crate::fonts::bold_font_family;
use crate::modals::surface::inset_frame;
use crate::theme::ThemePalette;
use chrono::{Local, TimeZone};
use egui::{Color32, CornerRadius, Id, RichText, ScrollArea, Stroke, Vec2};
use fchat_bbcode::strip_bbcode_for_notification;

fn format_saved_time(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%b %-d, %H:%M").to_string())
        .unwrap_or_default()
}

pub(super) fn show_works_bar(
    ui: &mut egui::Ui,
    edit_id: Id,
    ed: &mut BbcodeEditorState,
    now_secs: f64,
    palette: &ThemePalette,
) {
    let has_active = ed.active_work_id.is_some();
    let is_dirty = ed.is_active_work_dirty();
    let can_save = ed.works_loaded && !ed.draft.trim().is_empty();
    let count = ed.saved_works.len();
    if let Some(error) = &ed.load_error {
        let retry = ui
            .horizontal(|ui| {
                let retry = ui.button("Retry").clicked();
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Saved Works unavailable. {error}"))
                            .color(palette.danger),
                    )
                    .truncate(),
                )
                .on_hover_text(error);
                retry
            })
            .inner;
        if retry {
            ed.load_from(&super::storage::works_path());
        }
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            RichText::new("Work:")
                .small()
                .strong()
                .color(palette.text_muted),
        );

        let title_w = (ui.available_width() * 0.28).clamp(120.0, 220.0);
        ui.add_sized(
            [title_w, 24.0],
            egui::TextEdit::singleline(&mut ed.title_input).hint_text("Untitled work..."),
        )
        .on_hover_text("Name for this saved profile or guestbook draft");

        let save_label = if has_active && is_dirty {
            "Save •"
        } else {
            "Save"
        };
        let save_tip = if has_active {
            "Update the currently loaded saved work"
        } else {
            "Save this draft to your local Saved Works list"
        };
        if ui
            .add_enabled(
                can_save,
                egui::Button::new(
                    RichText::new(save_label)
                        .small()
                        .strong()
                        .color(if can_save {
                            if is_dirty {
                                palette.warning
                            } else {
                                palette.text_primary
                            }
                        } else {
                            palette.text_muted
                        }),
                )
                .fill(palette.panel_bg)
                .stroke(Stroke::new(
                    1.0_f32,
                    if is_dirty {
                        palette.warning
                    } else {
                        palette.border
                    },
                ))
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(56.0, 24.0)),
            )
            .on_hover_text(save_tip)
            .clicked()
        {
            ed.save_work(false, now_secs);
            ui.memory_mut(|m| m.request_focus(edit_id));
        }

        if has_active
            && ui
                .add_enabled(
                    can_save,
                    egui::Button::new(RichText::new("Save as New").small())
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 24.0)),
                )
                .on_hover_text("Save a separate copy without overwriting the loaded work")
                .clicked()
        {
            ed.save_work(true, now_secs);
            ui.memory_mut(|m| m.request_focus(edit_id));
        }

        if (has_active || !ed.draft.is_empty())
            && ui
                .add(
                    egui::Button::new(RichText::new("New").small())
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 24.0)),
                )
                .on_hover_text("Start a fresh untitled draft (previous draft can be restored)")
                .clicked()
        {
            ed.start_new_work(now_secs);
            ui.memory_mut(|m| m.request_focus(edit_id));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let open = ed.show_saved_panel;
            let arrow = if open { "▴" } else { "▾" };
            let btn_lbl = format!("Saved Works ({count}) {arrow}");
            let toggle = egui::Button::new(
                RichText::new(btn_lbl)
                    .small()
                    .family(if open {
                        bold_font_family()
                    } else {
                        egui::FontFamily::Proportional
                    })
                    .color(if open {
                        Color32::WHITE
                    } else {
                        palette.text_primary
                    }),
            )
            .fill(if open {
                palette.accent
            } else {
                palette.panel_bg
            })
            .stroke(Stroke::new(
                1.0_f32,
                if open {
                    palette.accent_hover
                } else {
                    palette.border
                },
            ))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(118.0, 24.0));
            if ui
                .add(toggle)
                .on_hover_text("Show or hide your saved profile and guestbook works")
                .clicked()
            {
                ed.show_saved_panel = !ed.show_saved_panel;
            }
        });
    });
}

pub(super) fn show_saved_works_sidebar(
    ui: &mut egui::Ui,
    edit_id: Id,
    ed: &mut BbcodeEditorState,
    now_secs: f64,
    palette: &ThemePalette,
) {
    let rem_h = ui.available_height().max(100.0);
    let mut load_id: Option<String> = None;
    let mut delete_id: Option<String> = None;
    let mut ask_delete_id: Option<String> = None;
    let mut cancel_delete = false;

    inset_frame(palette)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((rem_h - 22.0).max(80.0));

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("SAVED WORKS ({})", ed.saved_works.len()))
                        .size(10.5)
                        .family(bold_font_family())
                        .color(palette.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("×")
                        .on_hover_text("Close Saved Works panel")
                        .clicked()
                    {
                        ed.show_saved_panel = false;
                    }
                });
            });
            ui.add_space(5.0);

            ui.horizontal(|ui| {
                let clear_reserve = if ed.saved_filter.is_empty() { 0.0 } else { 24.0 };
                ui.add(
                    egui::TextEdit::singleline(&mut ed.saved_filter)
                        .hint_text("Filter saved works...")
                        .desired_width((ui.available_width() - clear_reserve).max(90.0)),
                );
                if !ed.saved_filter.is_empty() && ui.small_button("×").clicked() {
                    ed.saved_filter.clear();
                }
            });
            ui.add_space(6.0);

            let scroll = ui.spacing().scroll;
            let scroll_reserve =
                scroll.bar_width + scroll.bar_inner_margin + scroll.bar_outer_margin + 4.0;
            let list_h = ui.available_height().max(80.0);
            let list_w = (ui.available_width() - scroll_reserve).max(140.0);
            let fq = ed.saved_filter.trim().to_lowercase();

            ScrollArea::vertical()
                .id_salt("bbcode_editor_saved_works_scroll")
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(list_w);
                    if !ed.works_loaded {
                        ui.colored_label(palette.danger, "Saved Works unavailable");
                        return;
                    }
                    if ed.saved_works.is_empty() {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(
                                "No saved works yet.\nGive your draft a title above and click Save.",
                            )
                            .small()
                            .family(crate::fonts::italic_font_family())
                            .color(palette.text_muted),
                        );
                        return;
                    }

                    let mut shown = 0usize;
                    for work in &ed.saved_works {
                        if !fq.is_empty()
                            && !work.title.to_lowercase().contains(&fq)
                            && !work.content.to_lowercase().contains(&fq)
                            && !work.target.label().to_lowercase().contains(&fq)
                        {
                            continue;
                        }
                        shown += 1;
                        let selected = ed.active_work_id.as_deref() == Some(work.id.as_str());
                        let confirming = ed.confirm_delete_id.as_deref() == Some(work.id.as_str());
                        let stroke = if selected {
                            Stroke::new(1.8_f32, palette.accent)
                        } else {
                            Stroke::new(1.0_f32, palette.border)
                        };
                        let fill = if selected {
                            palette.highlight_bg
                        } else {
                            palette.panel_bg
                        };

                        let mut clicked_ctrl = false;
                        let card_resp = egui::Frame::new()
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width((list_w - 18.0).max(110.0));

                                ui.horizontal(|ui| {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if confirming {
                                                if ui
                                                    .small_button("Cancel")
                                                    .clicked()
                                                {
                                                    cancel_delete = true;
                                                    clicked_ctrl = true;
                                                }
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("Delete")
                                                                .small()
                                                                .color(Color32::WHITE),
                                                        )
                                                        .fill(palette.danger)
                                                        .corner_radius(CornerRadius::same(4)),
                                                    )
                                                    .clicked()
                                                {
                                                    delete_id = Some(work.id.clone());
                                                    clicked_ctrl = true;
                                                }
                                            } else if ui
                                                .small_button(
                                                    RichText::new("×").color(palette.danger),
                                                )
                                                .on_hover_text("Delete saved work")
                                                .clicked()
                                            {
                                                ask_delete_id = Some(work.id.clone());
                                                clicked_ctrl = true;
                                            }
                                            ui.with_layout(
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&work.title)
                                                                .family(bold_font_family())
                                                                .color(palette.text_primary),
                                                        )
                                                        .truncate()
                                                        .selectable(false),
                                                    );
                                                },
                                            );
                                        },
                                    );
                                });

                                ui.add_space(3.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let badge_col = match work.target {
                                        EditorTarget::Profile => palette.accent_hover,
                                        EditorTarget::Guestbook => Color32::from_rgb(72, 196, 120),
                                    };
                                    egui::Frame::new()
                                        .fill(Color32::from_rgba_unmultiplied(
                                            badge_col.r(),
                                            badge_col.g(),
                                            badge_col.b(),
                                            28,
                                        ))
                                        .stroke(Stroke::new(1.0_f32, badge_col))
                                        .corner_radius(CornerRadius::same(4))
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(work.target.label())
                                                    .size(10.0)
                                                    .color(badge_col),
                                            );
                                        });
                                    let ts = format_saved_time(work.updated_at);
                                    if !ts.is_empty() {
                                        ui.label(
                                            RichText::new(ts)
                                                .size(10.5)
                                                .color(palette.text_muted),
                                        );
                                    }
                                });

                                let plain = strip_bbcode_for_notification(&work.content);
                                let first_line = plain
                                    .lines()
                                    .map(str::trim)
                                    .find(|l| !l.is_empty())
                                    .unwrap_or("(empty)");
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(first_line)
                                            .small()
                                            .color(palette.text_muted),
                                    )
                                    .truncate()
                                    .selectable(false),
                                );
                            })
                            .response;

                        let card_clicked = !clicked_ctrl
                            && ui.rect_contains_pointer(card_resp.rect)
                            && ui.input(|i| i.pointer.primary_clicked());
                        if card_clicked {
                            load_id = Some(work.id.clone());
                        }
                        ui.add_space(5.0);
                    }

                    if shown == 0 {
                        ui.label(
                            RichText::new("No saved works match your filter.")
                                .small()
                                .family(crate::fonts::italic_font_family())
                                .color(palette.text_muted),
                        );
                    }
                });
        });

    if cancel_delete {
        ed.confirm_delete_id = None;
    }
    if let Some(id) = ask_delete_id {
        ed.confirm_delete_id = Some(id);
    }
    if let Some(id) = delete_id {
        ed.delete_work(&id, now_secs);
    }
    if let Some(id) = load_id {
        ed.load_work(&id, now_secs);
        ui.memory_mut(|m| m.request_focus(edit_id));
    }
}
