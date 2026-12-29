use super::state::LogViewerState;
use super::widgets::{search_input_height, show_search_input};
use crate::fonts::bold_font_family;
use crate::media::{add_avatar_image, ImageCache};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_storage::GeneralSettings;

pub fn show_character_card(
    ui: &mut egui::Ui,
    state: &mut LogViewerState,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    card_w: f32,
) {
    let mut next_char: Option<String> = None;
    let has_switcher = state.has_character_switcher();
    let pad_x = 8.0_f32;
    let pad_y = 8.0_f32;
    let header_h = (ui.text_style_height(&egui::TextStyle::Body) * 2.0 + 6.0).max(36.0);
    let switcher_h = 24.0_f32;
    let card_h = pad_y * 2.0 + header_h + if has_switcher { 8.0 + switcher_h } else { 0.0 };

    let (card_rect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
    ui.painter().rect(
        card_rect,
        6.0,
        palette.panel_bg,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

    let inner_rect = card_rect.shrink2(Vec2::new(pad_x, pad_y));
    let inner_w = inner_rect.width().max(80.0);

    // Top row: avatar + character name + logged conversation count
    let header_rect = egui::Rect::from_min_size(inner_rect.min, Vec2::new(inner_w, header_h));
    let mut header_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    header_ui.set_clip_rect(header_rect.intersect(ui.clip_rect()));
    header_ui.spacing_mut().item_spacing.x = 8.0;

    if general.show_avatars && !state.character.is_empty() {
        if let Some((tex, sz)) = images.get_or_load_avatar(header_ui.ctx(), &state.character) {
            add_avatar_image(&mut header_ui, &tex, sz, 28.0, 5.0, Sense::hover());
        } else {
            let (rect, _) = header_ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            header_ui.painter().rect_filled(rect, 5.0, palette.sidebar_bg);
        }
    }

    header_ui.vertical(|ui| {
        ui.set_max_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        let char_label = if state.character.is_empty() {
            "No Character"
        } else {
            &state.character
        };
        ui.add(
            egui::Label::new(
                RichText::new(char_label)
                    .family(bold_font_family())
                    .size(13.0)
                    .color(palette.text_primary),
            )
            .truncate(),
        );
        let conv_count = state.cached_convs.len();
        let subtitle = if conv_count == 1 {
            "1 logged conversation".to_string()
        } else {
            format!("{conv_count} logged conversations")
        };
        ui.add(
            egui::Label::new(RichText::new(subtitle).small().color(palette.text_muted)).truncate(),
        );
    });

    // Bottom row (when another character has logs): searchable character switcher trigger + popup
    if has_switcher {
        let btn_rect = egui::Rect::from_min_size(
            egui::pos2(inner_rect.left(), header_rect.bottom() + 8.0),
            Vec2::new(inner_w, switcher_h),
        );
        let popup_id = ui.make_persistent_id("log_viewer_char_switcher_popup");
        let is_open = ui.memory(|m| m.is_popup_open(popup_id));

        let btn_resp = ui.interact(btn_rect, popup_id.with("trigger"), Sense::click());
        let bg = if is_open || btn_resp.hovered() {
            palette.button_hover_bg()
        } else {
            palette.body_bg
        };
        let border = if is_open || btn_resp.hovered() {
            palette.accent_hover
        } else {
            palette.border
        };
        ui.painter().rect(
            btn_rect,
            5.0,
            bg,
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );

        let btn_label = format!("Switch character ({})", state.cached_chars.len());
        let text_galley = ui.painter().layout_no_wrap(
            btn_label,
            egui::FontId::proportional(12.0),
            palette.text_primary,
        );
        ui.painter().galley(
            egui::pos2(
                btn_rect.left() + 8.0,
                btn_rect.center().y - text_galley.size().y * 0.5,
            ),
            text_galley,
            palette.text_primary,
        );
        let caret_galley = ui.painter().layout_no_wrap(
            if is_open { "▴" } else { "▾" }.to_string(),
            egui::FontId::proportional(11.0),
            palette.text_muted,
        );
        ui.painter().galley(
            egui::pos2(
                btn_rect.right() - caret_galley.size().x - 8.0,
                btn_rect.center().y - caret_galley.size().y * 0.5,
            ),
            caret_galley,
            palette.text_muted,
        );

        let mut just_opened = false;
        if btn_resp.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
            if !is_open {
                state.char_filter.clear();
                just_opened = true;
            }
        }

        let mut close_popup = false;
        egui::popup_above_or_below_widget(
            ui,
            popup_id,
            &btn_resp,
            egui::AboveOrBelow::Below,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                let popup_w = inner_w.max(220.0);
                ui.set_min_width(popup_w);
                ui.set_max_width(popup_w);

                let input_h = search_input_height(ui);
                let (input_rect, _) =
                    ui.allocate_exact_size(Vec2::new(popup_w, input_h), Sense::hover());
                let filter_resp = show_search_input(
                    ui,
                    input_rect,
                    &mut state.char_filter,
                    "Filter characters...",
                    palette,
                );
                if just_opened {
                    filter_resp.request_focus();
                }
                if filter_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some(first) = state.filtered_characters().into_iter().next() {
                        next_char = Some(first);
                        close_popup = true;
                    }
                }

                ui.separator();

                let matches = state.filtered_characters();
                ScrollArea::vertical()
                    .id_salt("log_viewer_char_switcher_scroll")
                    .max_height(260.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_min_width((popup_w - 8.0).max(120.0));
                        if matches.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("No matching characters.")
                                    .small()
                                    .color(palette.text_muted),
                            );
                            ui.add_space(6.0);
                        } else {
                            for c in matches {
                                let selected = c.eq_ignore_ascii_case(&state.character);
                                let mut rt = RichText::new(&c).size(12.5);
                                if selected {
                                    rt = rt.family(bold_font_family());
                                }
                                if ui.selectable_label(selected, rt).clicked() {
                                    if !selected {
                                        next_char = Some(c);
                                    }
                                    close_popup = true;
                                }
                            }
                        }
                    });
            },
        );

        if close_popup {
            ui.memory_mut(|m| m.close_popup());
        }
    }

    if let Some(ch) = next_char {
        state.select_character(ch);
    }
}
