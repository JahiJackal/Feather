use crate::app::tools_menu::{render_tools_dropdown, ToolChoice};
use crate::app::{FeatherApp, MAX_TABS};
use crate::fonts::bold_font_family;
use crate::icons::{icon_text_button, paint_icon, IconKind};
use crate::media::add_avatar_image;
use crate::modals::ActiveModal;
use crate::sidebar_list::RowStyle;
use crate::theme::ThemePalette;
use egui::{Color32, RichText, Sense, Stroke, Vec2};

impl FeatherApp {
    pub(super) fn render_tab_bar(&mut self, ctx: &egui::Context, palette: &ThemePalette) -> f32 {
        // Top Multi-Character Tab Bar (matches Horizon's Window.vue `#window-tabs`)
        let mut close_tab_req = None;
        let mut select_tab_req = None;
        let mut open_settings_req = false;
        let mut open_logs_req = false;
        let mut open_import_req = false;
        let mut tool_choice: Option<ToolChoice> = None;
        let mut add_tab_req = false;

        let compact = self.general.is_compact_ui();
        let bar_h = if compact { 28.0 } else { 38.0 };
        let tab_h = if compact { 20.0_f32 } else { 26.0_f32 };
        let tab_radius = if compact { 4.5_f32 } else { 7.0_f32 };
        let tab_bar_bottom = egui::TopBottomPanel::top("feather_tab_bar")
            .exact_height(bar_h)
            .frame(
                egui::Frame::new()
                    .fill(palette.sidebar_bg)
                    .inner_margin(if compact {
                        egui::Margin::symmetric(6, 2)
                    } else {
                        egui::Margin::symmetric(10, 5)
                    })
                    .stroke(Stroke::new(1.0_f32, palette.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
                    ui.label(
                        RichText::new("Feather")
                            .family(bold_font_family())
                            .color(palette.accent_hover),
                    );
                    ui.separator();

                    let mut tab_drag = crate::chat::tab_drag::TopTabDragTracker::begin(ctx);
                    for (idx, tab) in self.tabs.iter().enumerate() {
                        let is_active = idx == self.active_tab_idx;
                        let is_being_dragged = tab_drag.is_dragging_source(idx);
                        let mentions = tab.character_tab_alerts();
                        let style = if !is_active && mentions > 0 {
                            RowStyle::notification(palette, false, true)
                        } else {
                            RowStyle {
                                fill: if is_active {
                                    palette.accent
                                } else {
                                    palette.sidebar_bg
                                },
                                text: if is_active {
                                    Color32::WHITE
                                } else {
                                    palette.text_primary
                                },
                                stroke: Stroke::new(
                                    1.0_f32,
                                    if is_active {
                                        palette.accent_hover
                                    } else {
                                        palette.border
                                    },
                                ),
                            }
                        };
                        let text_col = style.text;
                        let tab_label = tab.title();
                        let mut close_rect = egui::Rect::NOTHING;
                        let frame_resp = egui::Frame::new()
                            .fill(style.fill)
                            .corner_radius(tab_radius)
                            .inner_margin(egui::Margin::symmetric(if compact { 5 } else { 8 }, 0))
                            .stroke(if is_being_dragged {
                                Stroke::new(1.5_f32, palette.accent)
                            } else {
                                style.stroke
                            })
                            .show(ui, |ui| {
                                ui.set_height(tab_h);
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing.x = if compact { 4.0 } else { 6.0 };
                                    if let Some(ch_name) = tab.connected_character() {
                                        if let Some((tex, sz)) =
                                            self.images.get_or_load_avatar(ui.ctx(), ch_name)
                                        {
                                            add_avatar_image(
                                                ui,
                                                &tex,
                                                sz,
                                                if compact { 14.0 } else { 18.0 },
                                                if compact { 3.0 } else { 4.0 },
                                                Sense::empty(),
                                            );
                                        }
                                    }
                                    let title = if mentions > 0 {
                                        format!("{tab_label} ({mentions})")
                                    } else {
                                        tab_label.clone()
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(title)
                                                .family(bold_font_family())
                                                .size(if compact { 11.5 } else { 12.5 })
                                                .color(text_col),
                                        )
                                        .selectable(false),
                                    );
                                    let (cr, _) = ui.allocate_exact_size(
                                        Vec2::splat(if compact { 13.0 } else { 16.0 }),
                                        Sense::empty(),
                                    );
                                    close_rect = cr;
                                });
                            })
                            .response
                            .interact(Sense::click_and_drag());
                        // Interact with the close button *after* the tab frame so it sits above the tab in hit-testing
                        let close_resp = ui
                            .interact(
                                close_rect,
                                ui.id().with(("top_tab_close", idx)),
                                Sense::click(),
                            )
                            .on_hover_text("Close Tab");
                        let drop_hint = tab_drag.track_tab(
                            idx,
                            &tab_label,
                            frame_resp.rect,
                            &frame_resp,
                            close_resp.is_pointer_button_down_on(),
                        );
                        if close_resp.hovered() && !tab_drag.is_dragging() {
                            ui.painter().rect_filled(
                                close_rect,
                                4.0,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 55),
                            );
                        }
                        paint_icon(
                            ui.painter(),
                            close_rect.center(),
                            11.0,
                            IconKind::Close,
                            text_col,
                        );
                        if is_being_dragged {
                            ui.painter().rect_filled(
                                frame_resp.rect,
                                7.0,
                                Color32::from_rgba_unmultiplied(
                                    0,
                                    0,
                                    0,
                                    if palette.dark { 105 } else { 45 },
                                ),
                            );
                        }
                        if let Some(insert_after) = drop_hint {
                            crate::chat::tab_drag::paint_tab_drop_indicator(
                                ui.painter(),
                                frame_resp.rect,
                                insert_after,
                                palette.accent_hover,
                            );
                        }
                        if !tab_drag.is_dragging() {
                            if close_resp.clicked() {
                                close_tab_req = Some(idx);
                            } else if frame_resp.clicked() {
                                select_tab_req = Some(idx);
                            }
                            if frame_resp.middle_clicked() || close_resp.middle_clicked() {
                                close_tab_req = Some(idx);
                            }
                        }
                    }
                    if let Some(op) = tab_drag.finish(ctx, palette) {
                        crate::chat::tab_drag::reorder_tabs(
                            &mut self.tabs,
                            &mut self.active_tab_idx,
                            op.from_idx,
                            op.to_idx,
                            op.insert_after,
                        );
                    }

                    if self.tabs.len() < MAX_TABS {
                        let (plus_rect, plus_resp) =
                            ui.allocate_exact_size(Vec2::splat(tab_h), Sense::click());
                        let plus_resp = plus_resp.on_hover_text("New Character Tab (max 3)");
                        let plus_fill = if plus_resp.hovered() {
                            palette.button_hover_bg()
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect(
                            plus_rect,
                            tab_radius,
                            plus_fill,
                            Stroke::new(
                                1.0_f32,
                                if plus_resp.hovered() {
                                    palette.accent_hover
                                } else {
                                    palette.border
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        paint_icon(
                            ui.painter(),
                            plus_rect.center(),
                            if compact { 11.0 } else { 13.0 },
                            IconKind::Plus,
                            if plus_resp.hovered() {
                                palette.text_primary
                            } else {
                                palette.text_muted
                            },
                        );
                        if plus_resp.clicked() {
                            add_tab_req = true;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_text_button(
                            ui,
                            IconKind::Settings,
                            "Settings",
                            palette.text_muted,
                            palette.button_hover_bg(),
                            palette.text_primary,
                        )
                        .clicked()
                        {
                            open_settings_req = true;
                        }
                        #[cfg(any(debug_assertions, feature = "dev-tools"))]
                        {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Dev").small().color(
                                        if self.dev_tools.open {
                                            Color32::WHITE
                                        } else {
                                            palette.text_muted
                                        },
                                    ))
                                    .fill(if self.dev_tools.open {
                                        palette.accent
                                    } else {
                                        palette.panel_bg
                                    })
                                    .stroke(Stroke::new(1.0_f32, palette.border))
                                    .corner_radius(6.0),
                                )
                                .on_hover_text("Toggle Feather Dev Tools (F12)")
                                .clicked()
                            {
                                self.dev_tools.open = !self.dev_tools.open;
                            }
                        }
                        if let Some(rel) = self.modals.update_checker.available.clone() {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(format!("⬆ Update {}", rel.tag_name))
                                            .small()
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(palette.success),
                                )
                                .on_hover_text("View changelog & download new version")
                                .clicked()
                            {
                                self.modals.update_checker.modal_open = true;
                            }
                        }
                        if icon_text_button(
                            ui,
                            IconKind::ScrollLogs,
                            "Logs",
                            palette.text_muted,
                            palette.button_hover_bg(),
                            palette.text_primary,
                        )
                        .clicked()
                        {
                            open_logs_req = true;
                        }
                        if icon_text_button(
                            ui,
                            IconKind::ImportBox,
                            "Manage Data",
                            palette.text_muted,
                            palette.button_hover_bg(),
                            palette.text_primary,
                        )
                        .on_hover_text("Import, Export & Automated Backups")
                        .clicked()
                        {
                            open_import_req = true;
                        }
                        if let Some(choice) = render_tools_dropdown(ui, palette) {
                            tool_choice = Some(choice);
                        }
                    });
                });
            })
            .response
            .rect
            .max
            .y;

        if let Some(idx) = select_tab_req {
            self.select_tab(idx);
        }
        if let Some(idx) = close_tab_req {
            let is_connected = self
                .tabs
                .get(idx)
                .is_some_and(|t| t.connected_character().is_some());
            if is_connected {
                let name = self.tabs[idx].title();
                self.modals.pending_close_tab = Some((self.tabs[idx].id, name));
                self.modals.active = ActiveModal::ConfirmCloseTab;
            } else {
                self.close_tab(idx);
            }
        }
        if add_tab_req {
            self.spawn_new_tab();
        }
        if open_settings_req {
            self.modals.open_settings(&self.general);
        }
        if open_logs_req {
            let active_char = self
                .tabs
                .get(self.active_tab_idx)
                .and_then(|t| t.connected_character())
                .map(str::to_string);
            self.modals.log_viewer.open_general(active_char.as_deref());
            self.modals.active = ActiveModal::LogViewer;
        }
        if open_import_req {
            self.modals.backup_inventory_loaded = false;
            self.modals.active = ActiveModal::ImportBackup;
        }
        match tool_choice {
            Some(ToolChoice::Visualiser) => self.open_general_visualiser(),
            Some(ToolChoice::EiconMaker) => {
                self.modals.eicon_maker.ensure_loaded();
                self.modals.return_to_modal = None;
                self.modals.active = ActiveModal::EiconMaker;
            }
            Some(ToolChoice::BbcodeEditor) => {
                self.modals.bbcode_editor.ensure_loaded();
                self.modals.return_to_modal = None;
                self.modals.active = ActiveModal::BbcodeEditor;
            }
            None => {}
        }

        tab_bar_bottom
    }
}
