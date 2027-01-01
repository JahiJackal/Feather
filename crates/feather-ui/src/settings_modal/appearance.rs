use crate::fonts::font_label_for_path;
use crate::modals::{ModalAction, ModalStates};
use crate::theme::ThemePalette;
use egui::{RichText, ScrollArea, Vec2};
use fchat_storage::{ColorblindMode, EmojiStyle, GeneralSettings, MemberSortMode, TopTabDisplay, UiDensity};

pub(super) fn render(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let compact = general.is_compact_ui();
    ui.horizontal(|ui| {
        ui.label("UI Density:");
        ui.selectable_value(&mut general.ui_density, UiDensity::Basic, "Basic");
        ui.selectable_value(&mut general.ui_density, UiDensity::Compact, "Compact");
    });
    ui.label(
        RichText::new("Compact tightens line breaks and trims padding across the entire app.")
            .small()
            .color(palette.text_muted),
    );
    if crate::window_chrome::supported() {
        ui.checkbox(
            &mut general.integrated_titlebar,
            "Integrate window controls into Feather's title bar",
        );
        ui.label(
            RichText::new(
                "Uses an integrated title bar and moves Settings, Manage Data, the four Tools entries and Logs beside the Feather name. Changes apply immediately. On Linux this requires X11/XWayland; macOS keeps its native traffic lights.",
            )
            .small()
            .color(palette.text_muted),
        );
    }
    ui.horizontal(|ui| {
        ui.label("Emoji Style:");
        egui::ComboBox::from_id_salt("set_emoji_style_cb")
            .selected_text(general.emoji_style.label())
            .show_ui(ui, |ui| {
                for style in EmojiStyle::ALL {
                    ui.selectable_value(&mut general.emoji_style, style, style.label());
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("Preview:").small().color(palette.text_muted));
        for em in [
            "👑", "🔥", "✨", "💎", "🌙", "⚡", "🎀", "🐾", "😍", "🦊", "🐺", "💜",
        ] {
            crate::emoji::render::add_inline_emoji_for_style(
                ui,
                general.emoji_style,
                em,
                20.0,
                palette.text_primary,
            );
        }
    });
    ui.horizontal(|ui| {
        ui.label("Colorblind Mode:");
        egui::ComboBox::from_id_salt("set_cb_cb")
            .selected_text(general.colorblind_mode.label())
            .show_ui(ui, |ui| {
                for cb in ColorblindMode::ALL {
                    ui.selectable_value(&mut general.colorblind_mode, cb, cb.label());
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Font Size:");
        ui.add(egui::Slider::new(&mut general.font_size, 11.0..=20.0));
    });
    ui.add_space(if compact { 2.0 } else { 4.0 });
    ui.horizontal_wrapped(|ui| {
        ui.label("UI Font:");
        ui.label(
            RichText::new(font_label_for_path(general.custom_font_path.as_deref()))
                .strong()
                .color(palette.accent_hover),
        );
        if ui.small_button("📂 Browse .ttf/.otf...").clicked() {
            actions.push(ModalAction::PickFontFile);
        }
        if general.custom_font_path.is_some() && ui.small_button("Reset").clicked() {
            general.custom_font_path = None;
        }
    });
    if let Some(err) = &modals.font_error {
        ui.colored_label(palette.danger, err);
    }
    crate::modals::surface::right_to_left_row(ui, |ui| {
        ui.checkbox(&mut modals.show_all_fonts, "Show all");
        ui.add(
            egui::TextEdit::singleline(&mut modals.font_search)
                .hint_text("Search installed fonts...")
                .desired_width(f32::INFINITY),
        );
    });
    let fq = modals.font_search.to_lowercase();
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .inner_margin(egui::Margin::same(if compact { 3 } else { 6 }))
        .corner_radius(if compact { 4.0 } else { 6.0 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt("font_picker_scroll")
                .max_height(if compact { 104.0 } else { 130.0 })
                .show(ui, |ui| {
                    let is_default = general.custom_font_path.is_none();
                    if fq.is_empty() || "roboto regular built-in default".contains(&fq) {
                        if ui
                            .selectable_label(is_default, "★ Roboto Regular (Built-in Default)")
                            .clicked()
                        {
                            general.custom_font_path = None;
                        }
                    }
                    let mut shown = 0usize;
                    for f in &modals.system_fonts {
                        if !fq.is_empty() {
                            if !f.display_name.to_lowercase().contains(&fq) {
                                continue;
                            }
                        } else if !modals.show_all_fonts && !f.recommended {
                            continue;
                        }
                        let selected =
                            general.custom_font_path.as_deref() == Some(f.path.as_path());
                        let label = if f.recommended {
                            format!("★ {}", f.display_name)
                        } else {
                            f.display_name.clone()
                        };
                        if ui
                            .selectable_label(selected, label)
                            .on_hover_text(f.path.to_string_lossy())
                            .clicked()
                        {
                            general.custom_font_path = Some(f.path.clone());
                        }
                        shown += 1;
                        if shown >= 150 {
                            break;
                        }
                    }
                    if shown == 0 && !fq.is_empty() {
                        ui.label(
                            RichText::new(
                                "No matching fonts found. Try another search or click Browse.",
                            )
                            .small()
                            .color(palette.text_muted),
                        );
                    }
                });
        });
    ui.add_space(4.0);
    ui.checkbox(&mut general.show_avatars, "Show character avatars");
    ui.horizontal(|ui| {
        ui.label("Top Character Tabs:");
        egui::ComboBox::from_id_salt("set_top_tab_display_cb")
            .selected_text(general.top_tab_display.label())
            .show_ui(ui, |ui| {
                for mode in TopTabDisplay::ALL {
                    ui.selectable_value(&mut general.top_tab_display, mode, mode.label());
                }
            });
    });
    ui.label(
        RichText::new("Profile pictures fill the tab height and hug its left edge.")
            .small()
            .color(palette.text_muted),
    );
    ui.checkbox(
        &mut general.show_custom_portraits,
        "Show Horizon / Rising custom portraits (images & videos)",
    );
    ui.checkbox(
        &mut general.show_custom_name_colors,
        "Show Horizon custom name colors ([color=...]Horizon Color[/color])",
    );
    ui.checkbox(&mut general.animated_eicons, "Animate [eicon] GIFs");
    ui.checkbox(
        &mut general.show_gender_markers,
        "Show gender symbols next to names",
    );
    ui.horizontal(|ui| {
        ui.label("Default channel member sort");
        egui::ComboBox::from_id_salt("default_member_sort")
            .selected_text(general.default_member_sort.label())
            .show_ui(ui, |ui| {
                for mode in MemberSortMode::ALL {
                    ui.selectable_value(&mut general.default_member_sort, mode, mode.label());
                }
            });
    });
    ui.label(
        RichText::new("Applies to channels without a saved sort. Reset in Sort & Filter to use this default again.")
            .small()
            .color(palette.text_muted),
    );
    if compact {
        let mut included = true;
        ui.add_enabled(
            false,
            egui::Checkbox::new(
                &mut included,
                "Compact friends & member list (included in Compact mode)",
            ),
        );
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.checkbox(
                &mut general.compact_friends_as_names,
                "Show character friends as plain names instead of cards",
            );
        });
    } else {
        ui.checkbox(
            &mut general.compact_friends_list,
            "Compact friends & member list (tighter spacing)",
        );
        if general.compact_friends_list {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                ui.checkbox(
                    &mut general.compact_friends_as_names,
                    "Show character friends as plain names instead of cards",
                );
            });
        }
    }
    ui.checkbox(
        &mut general.use_status_symbols,
        "Use status symbols instead of colored dots",
    );
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        ui.label(RichText::new("Preview:").small().color(palette.text_muted));
        for st in crate::status_icon::ALL_STATUSES {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                crate::status_icon::add_status_indicator(
                    ui,
                    12.0,
                    st,
                    palette.status_color(st),
                    general.use_status_symbols,
                );
                let lbl = if st == fchat_protocol::Status::Dnd {
                    "DND"
                } else {
                    st.display_name()
                };
                ui.label(RichText::new(lbl).small().color(palette.text_muted));
            });
        }
    });
}
