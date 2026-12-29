use super::state::{classify_conversation, LogViewerState, LoggedConvKind};
use crate::fonts::bold_font_family;
use crate::hover_card::check_character_hover;
use crate::media::{add_avatar_image, ImageCache};
use crate::modals::ModalAction;
use crate::theme::ThemePalette;
use egui::{RichText, Sense, Stroke, Vec2};
use fchat_storage::{format_day_number, GeneralSettings};
use std::time::{Duration, Instant};

#[allow(clippy::too_many_arguments)]
pub fn show_conversation_header(
    ui: &mut egui::Ui,
    state: &mut LogViewerState,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    total_records: usize,
    total_matches: usize,
    actions: &mut Vec<ModalAction>,
) {
    let conv_name = state.selected_conv_name().to_string();
    let kind = classify_conversation(&state.conv_key);
    let mut next_day: Option<Option<u16>> = None;
    let mut step_newer: Option<bool> = None;

    let outer_w = ui.available_width();
    let inner_w = (outer_w - 20.0).max(200.0);
    let has_days = !state.days.is_empty();
    let ctrl_h = 24.0_f32;
    let row_h = 34.0_f32;
    let copy_w = 66.0_f32;
    let arrow_w = 24.0_f32;
    let combo_w = 108.0_f32;
    let right_w = if has_days {
        arrow_w + 4.0 + combo_w + 4.0 + arrow_w + 8.0 + copy_w
    } else {
        copy_w
    };
    let left_w = (inner_w - right_w - 10.0).max(60.0);

    let (outer_rect, _) =
        ui.allocate_exact_size(Vec2::new(outer_w, row_h + 14.0), Sense::hover());
    ui.painter().rect(
        outer_rect,
        6.0,
        palette.panel_bg,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    let row_rect = outer_rect.shrink2(Vec2::new(10.0, 7.0));

    // Left: Conversation identity (strictly bounded inside `left_rect`)
    let left_rect = egui::Rect::from_min_size(row_rect.min, Vec2::new(left_w, row_h));
    let mut left_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(left_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    left_ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
    left_ui.spacing_mut().item_spacing.x = 8.0;

    match kind {
        LoggedConvKind::Private if !state.conv_key.is_empty() => {
            if general.show_avatars {
                if let Some((tex, sz)) = images.get_or_load_avatar(left_ui.ctx(), &conv_name) {
                    let resp = add_avatar_image(&mut left_ui, &tex, sz, 26.0, 5.0, Sense::click());
                    check_character_hover(&left_ui, &resp, &conv_name);
                    if resp.clicked() {
                        actions.push(ModalAction::OpenProfile(conv_name.clone()));
                    }
                }
            }
        }
        LoggedConvKind::Channel => {
            left_ui.label(
                RichText::new("#")
                    .family(bold_font_family())
                    .size(15.0)
                    .color(palette.text_muted),
            );
        }
        LoggedConvKind::Console => {
            left_ui.label(RichText::new("🏠").size(14.0));
        }
        _ => {}
    }

    left_ui.vertical(|ui| {
        ui.set_max_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add(
            egui::Label::new(
                RichText::new(&conv_name)
                    .family(bold_font_family())
                    .size(14.0)
                    .color(palette.text_primary),
            )
            .truncate(),
        );
        let count_text = if state.search.trim().is_empty() {
            format!(
                "{total_records} {}",
                if total_records == 1 {
                    "message"
                } else {
                    "messages"
                }
            )
        } else {
            format!("{total_matches} of {total_records} messages")
        };
        let days_text = if state.days.is_empty() {
            String::new()
        } else {
            format!(
                " · {} {}",
                state.days.len(),
                if state.days.len() == 1 { "day" } else { "days" }
            )
        };
        ui.add(
            egui::Label::new(
                RichText::new(format!("{count_text}{days_text}"))
                    .small()
                    .color(palette.text_muted),
            )
            .truncate(),
        );
    });

    // Right: Date navigation + Copy — positioned with exact rects so arrows & dropdown
    // share the exact same top/bottom Y (`ctrl_top..ctrl_top + ctrl_h`).
    let ctrl_top = (row_rect.center().y - ctrl_h * 0.5).round();
    let mut x = (row_rect.right() - right_w).max(left_rect.right() + 6.0);

    if has_days {
        let can_older = match state.day {
            None => true,
            Some(cur) => state.days.last().copied() != Some(cur),
        };
        let older_rect =
            egui::Rect::from_min_size(egui::pos2(x, ctrl_top), Vec2::new(arrow_w, ctrl_h));
        let mut older_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(older_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if older_ui
            .add_enabled(
                can_older,
                egui::Button::new("‹").min_size(Vec2::new(arrow_w, ctrl_h)),
            )
            .on_hover_text("Older day")
            .clicked()
        {
            step_newer = Some(false);
        }
        x += arrow_w + 4.0;

        let day_lbl = state
            .day
            .map(format_day_number)
            .unwrap_or_else(|| "All Dates".into());
        let combo_rect =
            egui::Rect::from_min_size(egui::pos2(x, ctrl_top), Vec2::new(combo_w, ctrl_h));
        let mut combo_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(combo_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        combo_ui.spacing_mut().interact_size.y = ctrl_h;
        egui::ComboBox::from_id_salt("log_viewer_day_cb")
            .width(combo_w)
            .selected_text(day_lbl)
            .show_ui(&mut combo_ui, |ui| {
                if ui
                    .selectable_label(state.day.is_none(), "All Dates")
                    .clicked()
                {
                    next_day = Some(None);
                }
                for &d in &state.days {
                    let selected = state.day == Some(d);
                    if ui
                        .selectable_label(selected, format_day_number(d))
                        .clicked()
                    {
                        next_day = Some(Some(d));
                    }
                }
            });
        x += combo_w + 4.0;

        let can_newer = match state.day {
            None => false,
            Some(cur) => state.days.first().copied() != Some(cur),
        };
        let newer_rect =
            egui::Rect::from_min_size(egui::pos2(x, ctrl_top), Vec2::new(arrow_w, ctrl_h));
        let mut newer_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(newer_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        if newer_ui
            .add_enabled(
                can_newer,
                egui::Button::new("›").min_size(Vec2::new(arrow_w, ctrl_h)),
            )
            .on_hover_text("Newer day")
            .clicked()
        {
            step_newer = Some(true);
        }
        x += arrow_w + 8.0;
    }

    let recently_copied = state
        .copied_at
        .is_some_and(|t| t.elapsed() < Duration::from_secs(2));
    let copy_label = if recently_copied {
        "✓ Copied"
    } else {
        "Copy"
    };
    let copy_rect =
        egui::Rect::from_min_size(egui::pos2(x, ctrl_top), Vec2::new(copy_w, ctrl_h));
    let mut copy_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(copy_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if copy_ui
        .add_enabled(
            total_matches > 0,
            egui::Button::new(copy_label).min_size(Vec2::new(copy_w, ctrl_h)),
        )
        .on_hover_text("Copy filtered messages to clipboard")
        .clicked()
    {
        let dump = state.format_copy_dump();
        ui.ctx().copy_text(dump);
        state.copied_at = Some(Instant::now());
    }

    if let Some(day_choice) = next_day {
        state.select_day(day_choice);
    }
    if let Some(newer) = step_newer {
        state.step_day(newer);
    }
}
