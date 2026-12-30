use super::state;
use crate::theme::ThemePalette;
use egui::emath::GuiRounding;
use egui::{Color32, RichText, Vec2};

pub(crate) enum ModalSize {
    Fixed([f32; 2]),
    FitContent { width: f32 },
}

impl From<[f32; 2]> for ModalSize {
    fn from(size: [f32; 2]) -> Self {
        Self::Fixed(size)
    }
}

/// Render an unmovable, viewport-clamped, centered modal overlay with a dimmed backdrop,
/// top-centered title bar + `✕` close button, and click-outside-to-close.
pub(crate) fn show_centered_modal(
    ctx: &egui::Context,
    id_salt: &str,
    title: impl Into<String>,
    size: impl Into<ModalSize>,
    palette: &ThemePalette,
    open: &mut bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let title_str = title.into();
    show_centered_modal_shell(
        ctx,
        id_salt,
        size,
        palette,
        open,
        |ui, header_rect| {
            let galley = ui.painter().layout_no_wrap(
                title_str,
                egui::FontId::proportional(15.5),
                palette.text_primary,
            );
            let tpos = egui::pos2(
                header_rect.center().x - galley.size().x * 0.5,
                header_rect.center().y - galley.size().y * 0.5,
            );
            ui.painter().galley(tpos, galley, palette.text_primary);
        },
        |ui, ()| add_contents(ui),
    );
}

/// Centered modal with a sleek, symmetrically centered segmented tab bar integrated directly
/// into the top header row alongside the `✕` close button.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_centered_modal_tabs(
    ctx: &egui::Context,
    id_salt: &str,
    tabs: &[&str],
    active_tab: &mut usize,
    size: impl Into<ModalSize>,
    palette: &ThemePalette,
    open: &mut bool,
    add_contents: impl FnOnce(&mut egui::Ui, usize, bool),
) {
    let initial_tab = (*active_tab).min(tabs.len().saturating_sub(1));
    let mut final_tab = initial_tab;
    show_centered_modal_shell(
        ctx,
        id_salt,
        size,
        palette,
        open,
        |ui, header_rect| {
            let compact = crate::theme::is_compact(ui.ctx());
            let mut tab_idx = initial_tab;
            let mut tab_changed = false;
            // Symmetrically centered opposite the ✕ close button on the right.
            let max_tabs_w = (header_rect.width() - 76.0).max(180.0);
            let tabs_w = max_tabs_w.min((tabs.len() as f32) * 210.0);
            let tabs_rect = egui::Rect::from_center_size(
                header_rect.center(),
                Vec2::new(tabs_w, header_rect.height()),
            );
            let pad = if compact { 2i8 } else { 3i8 };
            let seg_h = if compact { 19.0 } else { 24.0 };
            let mut tab_ui = ui.new_child(egui::UiBuilder::new().max_rect(tabs_rect));
            egui::Frame::new()
                .fill(palette.sidebar_bg)
                .corner_radius(if compact { 4.5 } else { 6.0 })
                .inner_margin(egui::Margin::same(pad))
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .show(&mut tab_ui, |ui| {
                    ui.set_width((tabs_w - (pad as f32) * 2.0).max(160.0));
                    ui.horizontal(|ui| {
                        let gap = if compact { 2.0 } else { 3.0 };
                        ui.spacing_mut().item_spacing.x = gap;
                        let n = tabs.len().max(1) as f32;
                        let seg_w = ((ui.available_width() - gap * (n - 1.0)) / n).max(72.0);
                        for (idx, lbl) in tabs.iter().enumerate() {
                            let active = tab_idx == idx;
                            let (rect, resp) = ui
                                .allocate_exact_size(Vec2::new(seg_w, seg_h), egui::Sense::click());
                            let fill = if active {
                                palette.panel_bg
                            } else if resp.hovered() {
                                Color32::from_rgba_unmultiplied(
                                    palette.panel_bg.r(),
                                    palette.panel_bg.g(),
                                    palette.panel_bg.b(),
                                    130,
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
                                    egui::Stroke::new(1.0_f32, palette.border),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            let text_col = if active || resp.hovered() {
                                palette.text_primary
                            } else {
                                palette.text_muted
                            };
                            let galley = ui.painter().layout_no_wrap(
                                (*lbl).to_string(),
                                egui::FontId::proportional(13.0),
                                text_col,
                            );
                            let tpos = egui::pos2(
                                rect.center().x - galley.size().x * 0.5,
                                rect.center().y - galley.size().y * 0.5,
                            );
                            ui.painter().galley(tpos, galley, text_col);
                            if resp.clicked() && !active {
                                tab_idx = idx;
                                tab_changed = true;
                            }
                        }
                    });
                });
            (tab_idx, tab_changed)
        },
        |ui, (tab_idx, tab_changed)| {
            final_tab = tab_idx;
            add_contents(ui, tab_idx, tab_changed);
        },
    );
    *active_tab = final_tab;
}

fn show_centered_modal_shell<R>(
    ctx: &egui::Context,
    id_salt: &str,
    size: impl Into<ModalSize>,
    palette: &ThemePalette,
    open: &mut bool,
    add_header: impl FnOnce(&mut egui::Ui, egui::Rect) -> R,
    add_contents: impl FnOnce(&mut egui::Ui, R),
) {
    let screen = ctx.screen_rect();
    let max_w = (screen.width() * 0.92)
        .min(screen.width() - 32.0)
        .max(280.0);
    let max_h = (screen.height() * 0.92)
        .min(screen.height() - 32.0)
        .max(180.0);
    let id = state::scoped_id(ctx, ("feather_centered_modal", id_salt));
    let height_id = id.with("content_height");
    let size = size.into();
    let [width, height] = match size {
        ModalSize::Fixed(dimensions) => dimensions,
        ModalSize::FitContent { width } => {
            let height = ctx
                .data(|data| data.get_temp::<f32>(height_id))
                .unwrap_or(180.);
            [width, height]
        }
    };
    let modal_w = width.min(max_w).max(280.0).round();
    let modal_h = height.min(max_h).max(140.0).round();
    let modal_rect = egui::Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));

    show_surface(ctx, id, modal_rect, palette, |ui, inner_rect, outside| {
        if outside {
            *open = false;
        }
        let compact = crate::theme::is_compact(ctx);
        let header_h = if compact { 24.0 } else { 30.0 };
        let (header_rect, _) = ui.allocate_exact_size(
            Vec2::new(inner_rect.width().max(200.0), header_h),
            egui::Sense::hover(),
        );
        let header_out = add_header(ui, header_rect);

        // Close button anchored cleanly on the far right of the header bar
        let close_rect = egui::Rect::from_min_max(
            egui::pos2(
                (header_rect.right() - 32.0).max(header_rect.left()),
                header_rect.top(),
            ),
            header_rect.max,
        );
        let mut close_ui = ui.new_child(egui::UiBuilder::new().max_rect(close_rect));
        close_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if close_button(ui, "Close (Esc)") {
                *open = false;
            }
        });
        ui.separator();

        let body_w = inner_rect.width().max(200.0);
        let body_h = ui.available_height().max(40.0);
        ui.allocate_ui_with_layout(
            Vec2::new(body_w, body_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_width(body_w);
                ui.set_max_height(body_h);
                add_contents(ui, header_out);
                // Preserve the frame inset when the text wraps or font size changes.
                if matches!(size, ModalSize::FitContent { .. }) {
                    let needed = modal_h + ui.min_rect().bottom() - inner_rect.bottom();
                    let fitted = needed.ceil().clamp(140., max_h.round());
                    if (fitted - modal_h).abs() >= 1. {
                        ctx.data_mut(|data| data.insert_temp(height_id, fitted));
                        ctx.request_discard("fit dialog to contents");
                    }
                }
            },
        );
    });
}

/// Place trailing controls first so a leading text field can fill the remaining width.
pub(crate) fn right_to_left_row(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        egui::Layout::right_to_left(egui::Align::Center),
        contents,
    );
}

/// Leave space for a separator and one themed button row below a scrollable body.
pub(crate) fn body_height_before_actions(ui: &egui::Ui) -> f32 {
    let compact = crate::theme::is_compact(ui.ctx());
    let text = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.text_style_height(&egui::TextStyle::Button));
    let row = (text + 2. * ui.spacing().button_padding.y)
        .ceil()
        .max(ui.spacing().interact_size.y)
        .max(if compact { 22. } else { 28. });
    (ui.available_height() - row - 2. * ui.spacing().item_spacing.y - 6.).max(0.)
}

pub(super) fn editor_above_actions(ui: &mut egui::Ui, id: &str, editor: egui::TextEdit<'_>) {
    let height = body_height_before_actions(ui);
    egui::ScrollArea::vertical()
        .id_salt(id)
        .min_scrolled_height(0.)
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                editor
                    .desired_rows(1)
                    .desired_width(f32::INFINITY)
                    .min_size(egui::vec2(0., height)),
            );
        });
    ui.add_space(6.);
}

pub(crate) fn close_button(ui: &mut egui::Ui, tooltip: &str) -> bool {
    ui.button(RichText::new("✕").strong())
        .on_hover_text(tooltip)
        .clicked()
}

/// Draw the frame on the unclipped layer and clip only its contents. The caller
/// decides if a click on the backdrop belongs to a nested overlay.
pub(crate) fn show_surface(
    ctx: &egui::Context,
    id: egui::Id,
    modal_rect: egui::Rect,
    palette: &ThemePalette,
    contents: impl FnOnce(&mut egui::Ui, egui::Rect, bool),
) {
    let screen = ctx.screen_rect();
    let modal_rect = modal_rect.round_ui();
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let backdrop_resp = ui.allocate_rect(screen, egui::Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(6, 8, 16, 175));
            let clicked_outside = backdrop_resp.clicked()
                && ctx
                    .input(|i| i.pointer.interact_pos())
                    .map(|p| !modal_rect.contains(p))
                    .unwrap_or(false);
            // Paint the modal container directly on the unclipped backdrop painter so the right
            // and bottom borders/shadows are never clipped.
            let shadow_rect = modal_rect.translate(Vec2::new(0.0, 6.0));
            ui.painter().rect_filled(
                shadow_rect,
                10.0,
                Color32::from_black_alpha(if palette.dark { 120 } else { 45 }),
            );
            let compact = crate::theme::is_compact(ctx);
            ui.painter().rect(
                modal_rect,
                if compact { 6.0 } else { 8.0 },
                palette.body_bg,
                egui::Stroke::new(1.5_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            let inner_rect = modal_rect.shrink(if compact { 8.0 } else { 14.0 });
            let mut content_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));
            content_ui.set_clip_rect(inner_rect.expand(2.0));

            contents(&mut content_ui, inner_rect, clicked_outside);
        });
}

pub(crate) fn primary_button(label: impl Into<String>, fill: Color32) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.into())
            .family(crate::fonts::bold_font_family())
            .color(Color32::WHITE),
    )
    .fill(fill)
    .corner_radius(6.)
}

pub(crate) fn inset_frame(palette: &ThemePalette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(7.)
}
