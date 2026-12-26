//! Modern floating search pill, circular sort/filter button, and Visualiser-inspired
//! translucent glass sort & filter overlay for the channel member list.

use crate::app::MemberSortMode;
use crate::icons::{paint_icon, IconKind};
use crate::theme::ThemePalette;
use egui::{Color32, Id, Order, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use fchat_protocol::{Gender, Status};
use std::collections::HashSet;

const CONTROL_HEIGHT: f32 = 30.0;
const SORT_BTN_SIZE: f32 = 30.0;

pub(super) struct TopControlsOutput {
    pub(super) sort_btn_rect: Rect,
    pub(super) toggled_this_frame: bool,
}

/// Render the floating search pill (left) and circular sort/filter button (top-right).
pub(super) fn render_top_controls(
    ui: &mut Ui,
    member_filter: &mut String,
    member_sort: MemberSortMode,
    member_filter_statuses: &HashSet<Status>,
    member_filter_genders: &HashSet<Gender>,
    show_overlay: &mut bool,
    palette: &ThemePalette,
) -> TopControlsOutput {
    let active_filters = member_sort != MemberSortMode::Normal
        || !member_filter_statuses.is_empty()
        || !member_filter_genders.is_empty();

    let mut sort_btn_rect = Rect::NOTHING;
    let mut toggled_this_frame = false;

    let glass_pill_fill = Color32::from_rgba_unmultiplied(
        palette.body_bg.r(),
        palette.body_bg.g(),
        palette.body_bg.b(),
        if palette.dark { 225 } else { 235 },
    );
    let shadow = egui::epaint::Shadow {
        offset: [0, 3],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(if palette.dark { 90 } else { 28 }),
    };

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let search_w = (ui.available_width() - SORT_BTN_SIZE - 6.0).max(80.0);

        // Floating pill search bar — account for full Frame total_margin (inner_margin + stroke)
        // so the row never exceeds ui.available_width() and triggers SidePanel width growth.
        let pill_frame = egui::Frame::new()
            .fill(glass_pill_fill)
            .corner_radius(CONTROL_HEIGHT * 0.5)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .inner_margin(egui::Margin::symmetric(10, 4))
            .shadow(shadow);
        let pill_margin = pill_frame.total_margin().sum();
        let pill_inner_w = (search_w - pill_margin.x).max(56.0);
        let pill_inner_h = (CONTROL_HEIGHT - pill_margin.y).max(16.0);

        pill_frame.show(ui, |ui| {
            ui.set_width(pill_inner_w);
            ui.set_max_width(pill_inner_w);
            ui.set_height(pill_inner_h);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                paint_icon(
                    ui.painter(),
                    icon_rect.center(),
                    12.0,
                    IconKind::Search,
                    palette.text_muted,
                );

                let clear_w = if member_filter.is_empty() { 0.0 } else { 16.0 + 6.0 };
                let edit_w = (ui.available_width() - clear_w).max(24.0);
                ui.add(
                    egui::TextEdit::singleline(member_filter)
                        .frame(false)
                        .margin(egui::Margin::symmetric(0, 2))
                        .hint_text("Search members...")
                        .desired_width(edit_w),
                );

                if !member_filter.is_empty() {
                    let (c_rect, c_resp) =
                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                    let c_col = if c_resp.hovered() {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    };
                    if c_resp.hovered() {
                        ui.painter().circle_filled(
                            c_rect.center(),
                            8.0,
                            palette.button_hover_bg(),
                        );
                    }
                    let g = ui.painter().layout_no_wrap(
                        "×".into(),
                        egui::FontId::proportional(13.0),
                        c_col,
                    );
                    ui.painter().galley(
                        c_rect.center() - g.size() * 0.5,
                        g,
                        c_col,
                    );
                    if c_resp.on_hover_text("Clear search").clicked() {
                        member_filter.clear();
                    }
                }
            });
        });

        // Circular sort & filter button on the top right
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::splat(SORT_BTN_SIZE), Sense::click());
        sort_btn_rect = rect;
        let is_lit = *show_overlay || active_filters;
        let fill = if *show_overlay {
            Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                if palette.dark { 225 } else { 235 },
            )
        } else if resp.hovered() {
            palette.button_hover_bg()
        } else if active_filters {
            Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                50,
            )
        } else {
            Color32::from_rgba_unmultiplied(
                palette.panel_bg.r(),
                palette.panel_bg.g(),
                palette.panel_bg.b(),
                if palette.dark { 225 } else { 240 },
            )
        };
        let border_col = if is_lit {
            palette.accent
        } else {
            palette.border
        };
        let icon_col = if *show_overlay {
            Color32::WHITE
        } else if is_lit || resp.hovered() {
            palette.text_primary
        } else {
            palette.text_muted
        };

        // Soft shadow ring beneath the circular button
        ui.painter().circle_filled(
            rect.center() + Vec2::new(0.0, 2.0),
            SORT_BTN_SIZE * 0.5,
            Color32::from_black_alpha(if palette.dark { 70 } else { 24 }),
        );
        ui.painter()
            .circle_filled(rect.center(), SORT_BTN_SIZE * 0.5, fill);
        ui.painter().circle_stroke(
            rect.center(),
            SORT_BTN_SIZE * 0.5 - 0.5,
            Stroke::new(1.0_f32, border_col),
        );
        paint_icon(
            ui.painter(),
            rect.center(),
            14.0,
            IconKind::Sliders,
            icon_col,
        );

        // Small indicator dot when a non-default sort/filter is active while overlay is closed
        if active_filters && !*show_overlay {
            let dot_pos = Pos2::new(rect.right() - 4.5, rect.top() + 4.5);
            ui.painter().circle_filled(dot_pos, 3.5, palette.accent);
        }

        if resp.on_hover_text("Sort & Filter Members").clicked() {
            *show_overlay = !*show_overlay;
            toggled_this_frame = true;
        }
    });

    TopControlsOutput {
        sort_btn_rect,
        toggled_this_frame,
    }
}

/// Render the translucent frosted-glass sort & filter overlay floating below the circular button.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_sort_overlay(
    ctx: &egui::Context,
    tab_id: usize,
    anchor: TopControlsOutput,
    member_sort: &mut MemberSortMode,
    member_filter_statuses: &mut HashSet<Status>,
    member_filter_genders: &mut HashSet<Gender>,
    show_overlay: &mut bool,
    palette: &ThemePalette,
) {
    if !*show_overlay {
        return;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *show_overlay = false;
        return;
    }

    let overlay_w = 228.0_f32;
    let screen = ctx.screen_rect();
    let x = (anchor.sort_btn_rect.right() - overlay_w)
        .clamp(screen.left() + 8.0, (screen.right() - overlay_w - 8.0).max(8.0));
    let y = anchor.sort_btn_rect.bottom() + 6.0;

    let glass_fill = Color32::from_rgba_unmultiplied(
        palette.sidebar_bg.r(),
        palette.sidebar_bg.g(),
        palette.sidebar_bg.b(),
        if palette.dark { 226 } else { 236 },
    );
    let border_col = if palette.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    } else {
        palette.border
    };

    let area_resp = egui::Area::new(Id::new(("feather_member_sort_overlay", tab_id)))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(x, y))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(glass_fill)
                .stroke(Stroke::new(1.0_f32, border_col))
                .corner_radius(12.0)
                .inner_margin(egui::Margin::same(10))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(if palette.dark { 140 } else { 45 }),
                })
                .show(ui, |ui| {
                    ui.set_width(overlay_w - 20.0);

                    let active_filters = *member_sort != MemberSortMode::Normal
                        || !member_filter_statuses.is_empty()
                        || !member_filter_genders.is_empty();

                    // Header row
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Sort & Filter")
                                .small()
                                .strong()
                                .color(palette.text_primary),
                        );
                        if active_filters {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Reset")
                                                    .small()
                                                    .color(palette.accent),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        *member_sort = MemberSortMode::Normal;
                                        member_filter_statuses.clear();
                                        member_filter_genders.clear();
                                    }
                                },
                            );
                        }
                    });
                    ui.add_space(6.0);

                    // Segmented Sort pill bar
                    ui.label(RichText::new("SORT BY").small().color(palette.text_muted));
                    ui.add_space(3.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(
                            palette.body_bg.r(),
                            palette.body_bg.g(),
                            palette.body_bg.b(),
                            190,
                        ))
                        .corner_radius(7.0)
                        .inner_margin(egui::Margin::same(2))
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let seg_w = ((ui.available_width() - 4.0) / 3.0).max(48.0);
                                for (mode, lbl) in [
                                    (MemberSortMode::Normal, "Normal"),
                                    (MemberSortMode::Status, "Status"),
                                    (MemberSortMode::Gender, "Gender"),
                                ] {
                                    let selected = *member_sort == mode;
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(seg_w, 22.0),
                                        Sense::click(),
                                    );
                                    if selected {
                                        ui.painter().rect_filled(rect, 5.0, palette.accent);
                                    } else if resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            5.0,
                                            palette.button_hover_bg(),
                                        );
                                    }
                                    let col = if selected {
                                        Color32::WHITE
                                    } else if resp.hovered() {
                                        palette.text_primary
                                    } else {
                                        palette.text_muted
                                    };
                                    let g = ui.painter().layout_no_wrap(
                                        lbl.into(),
                                        egui::FontId::proportional(11.5),
                                        col,
                                    );
                                    ui.painter().galley(rect.center() - g.size() * 0.5, g, col);
                                    if resp.clicked() {
                                        *member_sort = mode;
                                    }
                                }
                            });
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("STATUS").small().color(palette.text_muted));
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for st in [
                            Status::Looking,
                            Status::Online,
                            Status::Idle,
                            Status::Away,
                            Status::Busy,
                        ] {
                            let selected = member_filter_statuses.contains(&st);
                            if filter_chip(ui, st.display_name(), selected, palette) {
                                if selected {
                                    member_filter_statuses.remove(&st);
                                } else {
                                    member_filter_statuses.insert(st);
                                }
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(RichText::new("GENDER").small().color(palette.text_muted));
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for g in Gender::ALL {
                            let selected = member_filter_genders.contains(&g);
                            if filter_chip(ui, g.as_str(), selected, palette) {
                                if selected {
                                    member_filter_genders.remove(&g);
                                } else {
                                    member_filter_genders.insert(g);
                                }
                            }
                        }
                    });
                });
        });

    // Click outside overlay (and outside toggle button) dismisses it.
    if !anchor.toggled_this_frame && ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.pointer_interact_pos() {
            if !area_resp.response.rect.contains(pos) && !anchor.sort_btn_rect.contains(pos) {
                *show_overlay = false;
            }
        }
    }
}

fn filter_chip(ui: &mut Ui, label: &str, selected: bool, palette: &ThemePalette) -> bool {
    let fill = if selected {
        Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), 210)
    } else {
        Color32::from_rgba_unmultiplied(palette.body_bg.r(), palette.body_bg.g(), palette.body_bg.b(), 175)
    };
    let text_col = if selected {
        Color32::WHITE
    } else {
        palette.text_primary
    };
    let stroke = Stroke::new(
        1.0_f32,
        if selected {
            palette.accent
        } else {
            palette.border
        },
    );
    ui.add(
        egui::Button::new(RichText::new(label).small().color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(10.0),
    )
    .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_top_controls_never_expand_right_side_panel_over_frames() {
        let ctx = egui::Context::default();
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::Dark);
        let statuses = HashSet::new();
        let genders = HashSet::new();
        let mut show_overlay = false;

        for mut filter in [String::new(), "alice".to_string()] {
            let panel_id = Id::new(("test_right_sidebar", filter.len()));
            let mut widths = Vec::new();
            for _ in 0..15 {
                let mut input = egui::RawInput::default();
                input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0)));
                let _ = ctx.run(input, |ctx| {
                    let resp = egui::SidePanel::right(panel_id)
                        .resizable(true)
                        .default_width(210.0)
                        .width_range(190.0..=380.0)
                        .frame(
                            egui::Frame::new()
                                .fill(palette.sidebar_bg)
                                .inner_margin(egui::Margin::same(8))
                                .stroke(Stroke::new(1.0_f32, palette.border)),
                        )
                        .show(ctx, |ui| {
                            render_top_controls(
                                ui,
                                &mut filter,
                                MemberSortMode::Normal,
                                &statuses,
                                &genders,
                                &mut show_overlay,
                                &palette,
                            );
                        });
                    widths.push(resp.response.rect.width());
                });
            }
            let settled = widths[1];
            for (frame, &w) in widths.iter().enumerate().skip(1) {
                assert!(
                    (w - settled).abs() < 0.5,
                    "right sidebar width crept on frame {frame} (filter={filter:?}): {widths:?}"
                );
            }
            assert!(
                settled < 220.0,
                "right sidebar unexpectedly widened beyond default (filter={filter:?}): {settled}"
            );
        }
    }
}
