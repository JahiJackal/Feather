//! Modernized Settings modal with a wider layout and left-hand category sidebar.

use crate::audio;
use crate::fonts::bold_font_family;
use crate::modals::{show_centered_modal, ActiveModal, ModalAction, ModalStates};
use crate::settings::chat::{render_chat_bbcode_tab, render_chat_display_tab};
use crate::settings::{search as settings_search, SettingsTab};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_core::SoundId;
use fchat_protocol::CLIENT_VERSION;
use fchat_storage::GeneralSettings;

mod appearance;
mod footer;

pub fn show_settings(
    ctx: &egui::Context,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    images: &mut crate::media::ImageCache,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    let screen = ctx.screen_rect();
    let modal_w = (screen.width() * 0.84).clamp(780.0, 960.0);
    let modal_h = (screen.height() * 0.82).clamp(520.0, 660.0);

    if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) {
        modals.settings_search_focus_req = true;
    }

    let mut open = true;
    let mut done_clicked = false;
    show_centered_modal(
        ctx,
        "settings",
        "Feather Settings",
        [modal_w, modal_h],
        palette,
        &mut open,
        |ui| {
            // ─── TOP SETTINGS SEARCH BAR ───────────────────────────────────
            let mut enter_jump = false;
            crate::modals::surface::right_to_left_row(ui, |ui| {
                if !modals.settings_search.is_empty()
                    && ui
                        .add(
                            egui::Button::new(RichText::new("✕").color(palette.text_muted))
                                .min_size(Vec2::new(26.0, 22.0)),
                        )
                        .on_hover_text("Clear search (Esc)")
                        .clicked()
                {
                    modals.settings_search.clear();
                }
                // Keep focus when typing the first character adds the clear button.
                let search_id = modals.widget_id("settings_search");
                let search_resp = ui.add(
                    egui::TextEdit::singleline(&mut modals.settings_search)
                        .id(search_id)
                        .hint_text(
                            "🔍 Search settings (e.g. font, spellcheck, sound, theme, logs)...",
                        )
                        .desired_width(f32::INFINITY),
                );
                if modals.settings_search_focus_req {
                    search_resp.request_focus();
                    modals.settings_search_focus_req = false;
                }
                if search_resp.changed() {
                    modals.settings_search_target = None;
                }
                if (search_resp.has_focus() || search_resp.lost_focus())
                    && ctx.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    enter_jump = true;
                }
            });
            let compact = general.is_compact_ui();
            ui.add_space(if compact { 3.0 } else { 6.0 });

            let searching = !modals.settings_search.trim().is_empty();
            let search_results = if searching {
                settings_search::search_settings(&modals.settings_search)
            } else {
                Vec::new()
            };
            if enter_jump {
                if let Some(&first) = search_results.first() {
                    settings_search::navigate_to_entry(modals, first);
                }
            }
            let searching = !modals.settings_search.trim().is_empty();

            let body_h = crate::modals::surface::body_height_before_actions(ui);
            let total_w = ui.available_width();
            let sidebar_w = if compact { 170.0_f32 } else { 195.0_f32 };
            let gap = if compact { 8.0_f32 } else { 12.0_f32 };
            let right_w = (total_w - sidebar_w - gap).max(340.0);

            // A wide setting must not push the shared footer outside the modal.
            let (body_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, body_h), Sense::hover());
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(body_rect));
            body.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // ─── LEFT CATEGORY SIDEBAR ─────────────────────────────────
                ui.allocate_ui_with_layout(
                    Vec2::new(sidebar_w, body_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        egui::Frame::new()
                            .fill(palette.sidebar_bg)
                            .stroke(Stroke::new(1.0_f32, palette.border))
                            .corner_radius(if compact { 5.0 } else { 8.0 })
                            .inner_margin(egui::Margin::same(if compact { 4 } else { 8 }))
                            .show(ui, |ui| {
                                ui.set_min_size(ui.available_size());
                                ui.vertical(|ui| {
                                    let row_gap = if compact { 2.0 } else { 4.0 };
                                    ui.spacing_mut().item_spacing.y = row_gap;
                                    let row_h = ((body_h - 42.) / SettingsTab::ALL.len() as f32
                                        - row_gap)
                                        .clamp(
                                            if compact { 20. } else { 23. },
                                            if compact { 26. } else { 34. },
                                        );
                                    for &tab in SettingsTab::ALL {
                                        let label = tab.label();
                                        let match_count = if searching {
                                            settings_search::count_matches_for_tab(
                                                &search_results,
                                                tab,
                                            )
                                        } else {
                                            0
                                        };
                                        let active = !searching && modals.settings_tab == tab;
                                        let btn_w = ui.available_width();
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(btn_w, row_h),
                                            Sense::click(),
                                        );
                                        let fill = if active {
                                            palette.accent
                                        } else if resp.hovered() {
                                            palette.panel_bg
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        if fill != Color32::TRANSPARENT {
                                            ui.painter().rect_filled(rect, 7.0, fill);
                                        }
                                        if active {
                                            ui.painter().rect_stroke(
                                                rect,
                                                7.0,
                                                Stroke::new(1.0_f32, palette.accent_hover),
                                                egui::StrokeKind::Inside,
                                            );
                                        }
                                        let text_col = if active {
                                            Color32::WHITE
                                        } else if searching && match_count == 0 && !resp.hovered() {
                                            Color32::from_rgba_unmultiplied(
                                                palette.text_muted.r(),
                                                palette.text_muted.g(),
                                                palette.text_muted.b(),
                                                125,
                                            )
                                        } else if resp.hovered() || (searching && match_count > 0) {
                                            palette.text_primary
                                        } else {
                                            palette.text_muted
                                        };
                                        let font = if active || (searching && match_count > 0) {
                                            egui::FontId::new(13.5, bold_font_family())
                                        } else {
                                            egui::FontId::proportional(13.5)
                                        };
                                        let galley = ui.painter().layout_no_wrap(
                                            label.to_string(),
                                            font,
                                            text_col,
                                        );
                                        let text_pos = egui::pos2(
                                            rect.min.x + 12.0,
                                            rect.center().y - galley.size().y * 0.5,
                                        );
                                        ui.painter().galley(text_pos, galley, text_col);
                                        if searching && match_count > 0 {
                                            let badge_galley = ui.painter().layout_no_wrap(
                                                match_count.to_string(),
                                                egui::FontId::proportional(11.0),
                                                Color32::WHITE,
                                            );
                                            let badge_w =
                                                (badge_galley.size().x + 10.0).max(18.0);
                                            let badge_h = 16.0;
                                            let badge_rect = egui::Rect::from_center_size(
                                                egui::pos2(
                                                    rect.max.x - 8.0 - badge_w * 0.5,
                                                    rect.center().y,
                                                ),
                                                Vec2::new(badge_w, badge_h),
                                            );
                                            ui.painter().rect_filled(
                                                badge_rect,
                                                8.0,
                                                palette.accent,
                                            );
                                            let badge_pos = egui::pos2(
                                                badge_rect.center().x
                                                    - badge_galley.size().x * 0.5,
                                                badge_rect.center().y
                                                    - badge_galley.size().y * 0.5,
                                            );
                                            ui.painter().galley(
                                                badge_pos,
                                                badge_galley,
                                                Color32::WHITE,
                                            );
                                        }
                                        if resp.clicked() {
                                            modals.settings_search.clear();
                                            modals.settings_search_target = None;
                                            modals.settings_tab = tab;
                                        }
                                    }

                                    ui.with_layout(
                                        egui::Layout::bottom_up(egui::Align::LEFT),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "Feather v{CLIENT_VERSION}"
                                                ))
                                                .small()
                                                .color(palette.text_muted),
                                            );
                                        },
                                    );
                                });
                            });
                    },
                );

                // ─── RIGHT SETTINGS CONTENT PANE ───────────────────────────
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, body_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        if searching {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Search Results")
                                        .family(bold_font_family())
                                        .size(16.0)
                                        .color(palette.text_primary),
                                );
                                let count = search_results.len();
                                ui.label(
                                    RichText::new(format!(
                                        "{count} {}",
                                        if count == 1 { "match" } else { "matches" }
                                    ))
                                    .small()
                                    .color(palette.text_muted),
                                );
                            });
                        } else {
                            let cat_title = modals.settings_tab.label();
                            ui.label(
                                RichText::new(cat_title)
                                    .family(bold_font_family())
                                    .size(16.0)
                                    .color(palette.text_primary),
                            );
                        }
                        ui.add_space(if compact { 2.0 } else { 4.0 });
                        ui.separator();
                        ui.add_space(if compact { 2.0 } else { 4.0 });

                        let scroll_reserve = ui.spacing().scroll.bar_width
                            + ui.spacing().scroll.bar_inner_margin
                            + ui.spacing().scroll.bar_outer_margin
                            + 6.0;
                        let content_w = (right_w - scroll_reserve).max(300.0);
                        let content_gap = if compact { 2.5 } else { 5.0 };

                        if searching {
                            let mut selected_entry = None;
                            ScrollArea::vertical()
                                .id_salt("settings_search_results_scroll")
                                .show(ui, |ui| {
                                    ui.set_width(content_w);
                                    ui.spacing_mut().item_spacing.y = content_gap;
                                    selected_entry = settings_search::render_search_results(
                                        ui,
                                        &search_results,
                                        &modals.settings_search,
                                        palette,
                                    );
                                });
                            if let Some(entry) = selected_entry {
                                settings_search::navigate_to_entry(modals, entry);
                            }
                        } else {
                            ScrollArea::vertical()
                                .id_salt(("settings_content_scroll", modals.settings_tab))
                                .show(ui, |ui| {
                                    ui.set_width(content_w);
                                    ui.spacing_mut().item_spacing.y = content_gap;
                                    settings_search::render_jump_banner(ui, modals, palette);
                                    match modals.settings_tab {
                                        SettingsTab::General => render_general_tab(ui, general),
                                        SettingsTab::Appearance => appearance::render(
                                            ui, modals, general, palette, actions,
                                        ),
                                        SettingsTab::Matching => crate::settings::matching::render(
                                            ui,
                                            &mut general.matching,
                                        ),
                                        SettingsTab::Theme => crate::settings::theme::render(
                                            ui,
                                            &mut modals.theme_editor,
                                            general,
                                            actions,
                                        ),
                                        SettingsTab::ChatDisplay => render_chat_display_tab(ui, general),
                                        SettingsTab::Chat => render_chat_bbcode_tab(
                                            ui, modals, general, palette, actions,
                                        ),
                                        SettingsTab::Notifications => render_notifications_tab(ui, modals, general),
                                        SettingsTab::Data => render_data_tab(
                                            ui, modals, general, palette, actions,
                                        ),
                                        SettingsTab::Uploader => crate::settings::uploader::render(
                                            ui, modals, general, palette, actions,
                                        ),
                                        SettingsTab::Visualiser => {
                                            crate::visualiser::model_settings::render(
                                                ui, general, palette,
                                            );
                                            crate::visualiser::saved_chars::render_saved_characters_settings_tab(
                                                ui, general, images, palette, actions,
                                            );
                                        }
                                        #[cfg(windows)]
                                        SettingsTab::Installation => crate::settings::installation::render_installation_tab(
                                            ui, modals, palette, actions,
                                        ),
                                    }
                                });
                        }
                    },
                );
            });

            ui.separator();
            done_clicked = footer::render(ui, modals, palette, actions);
        },
    );

    if !open || done_clicked {
        modals.active = ActiveModal::None;
    }
    if matches!(modals.active, ActiveModal::None | ActiveModal::ImportBackup) {
        modals.apply_settings_edits(general);
        actions.push(ModalAction::SaveGeneralSettings);
    }
}

fn render_general_tab(ui: &mut egui::Ui, general: &mut GeneralSettings) {
    ui.strong("Updates");
    ui.checkbox(
        &mut general.check_for_updates,
        "Automatically check for updates",
    );
    ui.small("Feather checks GitHub at startup and every four hours while open.");
    ui.separator();
    ui.strong("Status");
    ui.horizontal(|ui| {
        ui.label("Auto-idle timer (minutes, 0 = disabled):");
        ui.add(egui::DragValue::new(&mut general.idle_timer_minutes).range(0..=1440));
    });
    ui.small(
        "Saved for Horizon compatibility. Feather does not yet change your status automatically.",
    );
}

fn render_notifications_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
) {
    ui.checkbox(&mut general.play_sound, "Play notification sounds");
    ui.horizontal(|ui| {
        ui.label("Volume:");
        ui.add(egui::Slider::new(&mut general.sound_volume, 0.0..=1.0));
        if ui.button("🔊 Test").clicked() {
            audio::play_sound(SoundId::Attention, general.sound_volume);
        }
    });
    ui.checkbox(
        &mut general.desktop_notifications,
        "Show OS desktop notifications",
    );
    ui.checkbox(
        &mut general.always_notify,
        "Notify even when window & tab are focused",
    );
    ui.checkbox(
        &mut general.highlight_self,
        "Highlight messages mentioning own character name",
    );
    ui.add_space(6.0);
    ui.label("Global Highlight Words (comma-separated):");
    ui.add(egui::TextEdit::singleline(&mut modals.hl_words_buf).desired_width(f32::INFINITY));
    ui.label("Watched/Highlighted Users (comma-separated):");
    ui.add(egui::TextEdit::singleline(&mut modals.hl_users_buf).desired_width(f32::INFINITY));
}

fn render_data_tab(
    ui: &mut egui::Ui,
    modals: &mut ModalStates,
    general: &mut GeneralSettings,
    palette: &ThemePalette,
    actions: &mut Vec<ModalAction>,
) {
    ui.strong("Chat logs");
    ui.checkbox(&mut general.log_messages, "Log Private Messages & Console");
    ui.checkbox(&mut general.log_channels, "Log Channel Messages");
    ui.checkbox(&mut general.log_ads, "Log Channel RP Ads");
    ui.separator();
    ui.label(
        RichText::new("Log Directory (leave empty for default Feather data folder):").strong(),
    );
    ui.horizontal(|ui| {
        let dir_w = (ui.available_width() - 170.0).max(200.0);
        ui.add(
            egui::TextEdit::singleline(&mut modals.custom_log_dir_buf)
                .hint_text("Default Feather data folder")
                .desired_width(dir_w),
        );
        if ui.button("📂 Browse...").clicked() {
            actions.push(ModalAction::PickLogDir);
        }
        if ui.button("Reset").clicked() {
            modals.custom_log_dir_buf.clear();
        }
    });
    if !modals.detected_horizon_dirs.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Detected Horizon folders:")
                    .small()
                    .color(palette.text_muted),
            );
            for dir in modals.detected_horizon_dirs.clone() {
                let label = dir.to_string_lossy().into_owned();
                if ui
                    .small_button(&label)
                    .on_hover_text("Use this Horizon data folder directly")
                    .clicked()
                {
                    modals.custom_log_dir_buf = label;
                }
            }
        });
    }
    ui.label(
        RichText::new("Logs are saved in Horizon's exact binary <key> + <key>.idx format.")
            .small()
            .color(palette.text_muted),
    );
    ui.separator();
    ui.strong("Backups and syncing");
    ui.small("Import from Horizon, restore or export a ZIP, schedule backups or pair computers.");
    ui.horizontal_wrapped(|ui| {
        let manage = ui.button("Manage Data…").clicked();
        let sync = ui.button("Syncing…").clicked();
        if manage || sync {
            if sync {
                modals.backup_tab = crate::backup_modal::SYNC_TAB;
            } else if modals.backup_tab == crate::backup_modal::SYNC_TAB {
                modals.backup_tab = 0;
            }
            modals.backup_inventory_loaded = false;
            modals.active = ActiveModal::ImportBackup;
        }
    });
}
