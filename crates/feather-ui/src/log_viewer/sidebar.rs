use super::char_switcher::show_character_card;
use super::state::{classify_conversation, ConvFilterKind, LogViewerState, LoggedConvKind};
use super::widgets::{search_input_height, show_search_input};
use crate::fonts::bold_font_family;
use crate::icons::{icon_text_button, IconKind};
use crate::media::{add_avatar_image, ImageCache};
use crate::theme::ThemePalette;
use egui::{Color32, RichText, ScrollArea, Sense, Stroke, Vec2};
use fchat_storage::GeneralSettings;

pub struct SidebarOutcome {
    pub open_backups: bool,
}

pub fn show_sidebar(
    ui: &mut egui::Ui,
    state: &mut LogViewerState,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
) -> SidebarOutcome {
    let mut open_backups = false;

    let outer_rect = ui.max_rect();
    ui.allocate_rect(outer_rect, Sense::hover());

    // Paint the sidebar container directly at `outer_rect` so its right and bottom borders
    // are always crisp and can never be clipped by inner widgets or scrollbars.
    ui.painter().rect(
        outer_rect,
        7.0,
        palette.sidebar_bg,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

    let compact = general.is_compact_ui();
    let inner_rect = outer_rect.shrink(if compact { 4.0 } else { 8.0 });
    let inner_w = inner_rect.width().max(120.0);
    let inner_h = inner_rect.height().max(120.0);

    let mut inner_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    // Clip strictly inside the sidebar's 1px outer border while leaving 6px of breathing
    // room around `inner_rect` so hover outlines and button expansions never clip.
    inner_ui.set_clip_rect(outer_rect.shrink(2.0));
    let ui = &mut inner_ui;

    // 1. Focused Character Header / Searchable Switcher
    show_character_card(ui, state, general, palette, images, inner_w);
    ui.add_space(if compact { 4.0 } else { 8.0 });

    // 2. Conversation Filter Input (unified box with inline clear `✕`)
    let input_h = search_input_height(ui);
    let (filter_row, _) = ui.allocate_exact_size(Vec2::new(inner_w, input_h), Sense::hover());
    show_search_input(
        ui,
        filter_row,
        &mut state.conv_filter,
        "Filter conversations...",
        palette,
    );
    ui.add_space(if compact { 3.0 } else { 6.0 });

    // 3. Kind Filter Pills (All / DMs / Channels)
    show_kind_filter_pills(ui, state, palette, inner_w);
    ui.add_space(if compact { 3.0 } else { 6.0 });

    // 4. Scrollable Conversation List (bounded strictly inside `inner_h` above footer)
    let footer_h = if compact { 30.0_f32 } else { 38.0_f32 };
    let used_h = (ui.cursor().min.y - inner_rect.top()).max(0.0);
    let list_h = (inner_h - used_h - footer_h).max(60.0);
    show_conversation_list(ui, state, general, palette, images, inner_w, list_h);

    // 5. Footer action
    ui.separator();
    ui.horizontal(|ui| {
        if icon_text_button(
            ui,
            IconKind::ImportBox,
            "Manage Data & Backups",
            palette.text_muted,
            palette.button_hover_bg(),
            palette.text_primary,
        )
        .on_hover_text("Import, export, or restore chat log backups")
        .clicked()
        {
            open_backups = true;
        }
    });

    SidebarOutcome { open_backups }
}

fn show_kind_filter_pills(
    ui: &mut egui::Ui,
    state: &mut LogViewerState,
    palette: &ThemePalette,
    sidebar_inner_w: f32,
) {
    let (dm_count, chan_count) = state.conversation_counts;
    let all_count = state.cached_convs.len();

    let tabs = [
        (ConvFilterKind::All, format!("All ({all_count})")),
        (ConvFilterKind::Private, format!("DMs ({dm_count})")),
        (ConvFilterKind::Channels, format!("Rooms ({chan_count})")),
    ];

    let bar_h = 26.0_f32;
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(sidebar_inner_w, bar_h), Sense::hover());
    ui.painter().rect(
        bar_rect,
        5.0,
        palette.body_bg,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );

    let pad = 2.0_f32;
    let gap = 2.0_f32;
    let seg_w = ((bar_rect.width() - pad * 2.0 - gap * 2.0) / 3.0).max(36.0);
    let seg_h = bar_h - pad * 2.0;

    for (idx, (kind, label)) in tabs.into_iter().enumerate() {
        let active = state.conv_kind_filter == kind;
        let x = bar_rect.left() + pad + idx as f32 * (seg_w + gap);
        let rect =
            egui::Rect::from_min_size(egui::pos2(x, bar_rect.top() + pad), Vec2::new(seg_w, seg_h));
        let resp = ui.interact(
            rect,
            ui.make_persistent_id(("log_kind_pill", idx)),
            Sense::click(),
        );

        let fill = if active {
            palette.panel_bg
        } else if resp.hovered() {
            Color32::from_rgba_unmultiplied(
                palette.panel_bg.r(),
                palette.panel_bg.g(),
                palette.panel_bg.b(),
                120,
            )
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, 4.0, fill);
        }
        if active {
            ui.painter().rect_stroke(
                rect,
                4.0,
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );
        }
        let text_col = if active || resp.hovered() {
            palette.text_primary
        } else {
            palette.text_muted
        };
        let galley = ui
            .painter()
            .layout_no_wrap(label, egui::FontId::proportional(11.5), text_col);
        let pos = egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(pos, galley, text_col);
        if resp.clicked() {
            state.conv_kind_filter = kind;
        }
    }
}

fn show_conversation_list(
    ui: &mut egui::Ui,
    state: &mut LogViewerState,
    general: &GeneralSettings,
    palette: &ThemePalette,
    images: &mut ImageCache,
    sidebar_inner_w: f32,
    list_h: f32,
) {
    let compact = general.is_compact_ui();
    state.refresh_conversation_filter();
    let row_h = if compact { 22.0 } else { 28.0 };
    let shown = state.conversation_matches.len();
    let mut picked_conv: Option<String> = None;

    let scroll_reserve = ui.spacing().scroll.bar_width
        + ui.spacing().scroll.bar_inner_margin
        + ui.spacing().scroll.bar_outer_margin
        + 4.0;
    let row_w = (sidebar_inner_w - scroll_reserve).max(80.0);

    ScrollArea::vertical()
        .id_salt(("log_viewer_conv_list", &state.character))
        .max_width(sidebar_inner_w)
        .max_height(list_h)
        .auto_shrink([false, false])
        .show_rows(ui, row_h, shown, |ui, range| {
            ui.set_width(row_w);
            for &index in &state.conversation_matches[range] {
                let conv = &state.cached_convs[index];
                let kind = classify_conversation(&conv.key);
                let selected = conv.key == state.conv_key;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());

                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let fill = if selected {
                    palette.panel_bg
                } else if resp.hovered() {
                    Color32::from_rgba_unmultiplied(
                        palette.panel_bg.r(),
                        palette.panel_bg.g(),
                        palette.panel_bg.b(),
                        120,
                    )
                } else {
                    Color32::TRANSPARENT
                };
                if fill != Color32::TRANSPARENT {
                    ui.painter().rect_filled(rect, 5.0, fill);
                }
                if selected {
                    let accent_bar = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + 1.0, rect.top() + 5.0),
                        Vec2::new(3.0, row_h - 10.0),
                    );
                    ui.painter().rect_filled(accent_bar, 1.5, palette.accent);
                }

                let content_rect = rect.shrink2(Vec2::new(8.0, 3.0));
                let mut row_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                row_ui.set_clip_rect(content_rect.intersect(ui.clip_rect()));
                row_ui.spacing_mut().item_spacing.x = 6.0;

                match kind {
                    LoggedConvKind::Private => {
                        if general.show_avatars {
                            if let Some((tex, sz)) =
                                images.get_or_load_avatar(row_ui.ctx(), &conv.name)
                            {
                                add_avatar_image(&mut row_ui, &tex, sz, 20.0, 4.0, Sense::hover());
                            } else {
                                let (av_rect, _) =
                                    row_ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                row_ui.painter().rect_filled(av_rect, 4.0, palette.body_bg);
                            }
                        } else {
                            row_ui.label(RichText::new("@").small().color(palette.text_muted));
                        }
                    }
                    LoggedConvKind::Channel => {
                        row_ui.label(
                            RichText::new("#")
                                .family(bold_font_family())
                                .color(palette.text_muted),
                        );
                    }
                    LoggedConvKind::Console => {
                        row_ui.label(RichText::new("🏠").small().color(palette.text_muted));
                    }
                }

                let text_col = if selected {
                    palette.text_primary
                } else {
                    palette.text_muted
                };
                let mut label_rt = RichText::new(&conv.name).size(12.5).color(text_col);
                if selected {
                    label_rt = label_rt.family(bold_font_family());
                }
                row_ui.add(egui::Label::new(label_rt).truncate().selectable(false));

                if resp.clicked() && !selected {
                    picked_conv = Some(conv.key.clone());
                }
            }

            if shown == 0 {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    let msg = if state.cached_convs.is_empty() {
                        "No logs for this character yet."
                    } else {
                        "No matching conversations."
                    };
                    ui.label(RichText::new(msg).small().color(palette.text_muted));
                });
            }
        });

    if let Some(key) = picked_conv {
        state.select_conversation(key);
    }
}
