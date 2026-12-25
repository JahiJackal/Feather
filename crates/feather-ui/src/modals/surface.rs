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
/// header bar (title + ✕ close button), and click-outside-to-close (matching the Profile modal).
pub(crate) fn show_centered_modal(
    ctx: &egui::Context,
    id_salt: &str,
    title: impl Into<String>,
    size: impl Into<ModalSize>,
    palette: &ThemePalette,
    open: &mut bool,
    add_contents: impl FnOnce(&mut egui::Ui),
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
    let title_str = title.into();

    show_surface(ctx, id, modal_rect, palette, |ui, inner_rect, outside| {
        if outside {
            *open = false;
        }
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&title_str)
                    .strong()
                    .size(15.5)
                    .color(palette.text_primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if close_button(ui, "Close (Esc)") {
                    *open = false;
                }
            });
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
                add_contents(ui);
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
            ui.painter().rect(
                modal_rect,
                8.0,
                palette.body_bg,
                egui::Stroke::new(1.5_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            let inner_rect = modal_rect.shrink(14.0);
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
