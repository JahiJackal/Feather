//! Smooth zoom & pan math and bottom-right floating zoom slider for the Visualiser stage.

use super::{stage::VisualizeMode, VisualizeState};
use crate::theme::ThemePalette;
use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};

pub const STAGE_ZOOM_MIN: f32 = 1.0;
pub const STAGE_ZOOM_MAX: f32 = 16.0;
pub const ZOOM_PILL_W: f32 = 204.0;
pub const ZOOM_PILL_H: f32 = 34.0;

/// Clamp `pan` so the zoomed virtual stage always completely covers `stage_rect`.
pub fn clamp_stage_pan(stage_rect: Rect, zoom: f32, pan: Vec2) -> Vec2 {
    let z = zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
    if z <= 1.0001 {
        return Vec2::ZERO;
    }
    let max_x = ((stage_rect.width() * z - stage_rect.width()) * 0.5).max(0.0);
    let max_y = ((stage_rect.height() * z - stage_rect.height()) * 0.5).max(0.0);
    Vec2::new(pan.x.clamp(-max_x, max_x), pan.y.clamp(-max_y, max_y))
}

/// Compute the virtual stage rectangle in screen coordinates for the given `zoom` and `pan`.
pub fn virtual_stage_rect(stage_rect: Rect, zoom: f32, pan: Vec2) -> Rect {
    let z = zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
    if z <= 1.0001 {
        return stage_rect;
    }
    let clamped = clamp_stage_pan(stage_rect, z, pan);
    let center = stage_rect.center() + clamped;
    Rect::from_center_size(center, stage_rect.size() * z)
}

/// Update `pan` when zooming from `old_zoom` to `new_zoom` so `anchor` stays stationary on screen.
pub fn zoom_around_anchor(
    stage_rect: Rect,
    old_zoom: f32,
    new_zoom: f32,
    pan: Vec2,
    anchor: Pos2,
) -> Vec2 {
    let old_z = old_zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
    let new_z = new_zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
    if new_z <= 1.0001 {
        return Vec2::ZERO;
    }
    let ratio = new_z / old_z;
    let delta = anchor - stage_rect.center();
    let next = delta * (1.0 - ratio) + pan * ratio;
    clamp_stage_pan(stage_rect, new_z, next)
}

/// Default zoom anchor used when adjusting the zoom slider or +/- buttons:
/// anchors near the ground line in Vertical mode so characters stay in view,
/// and at stage center in Horizontal / Volume modes.
pub fn default_zoom_anchor(stage_rect: Rect, vis: &VisualizeState) -> Pos2 {
    if vis.mode != VisualizeMode::Volume && !vis.supports_horizontal_layouts() {
        Pos2::new(stage_rect.center().x, stage_rect.max.y - 32.0)
    } else if vis.mode != VisualizeMode::Volume
        && vis.penis_layout == super::stage::StageLayoutMode::Vertical
    {
        Pos2::new(stage_rect.center().x, stage_rect.max.y - 32.0)
    } else {
        stage_rect.center()
    }
}

/// Render the bottom-right translucent glass Zoom slider pill to the left of the Share FAB.
/// Returns the occupied pill `Rect` so neighboring overlays (like toast / editor) can avoid it.
pub(super) fn render_zoom_controls(
    ui: &mut egui::Ui,
    stage_rect: Rect,
    fab_rect: Rect,
    vis: &mut VisualizeState,
    palette: &ThemePalette,
) -> Rect {
    let pill_rect = Rect::from_min_size(
        Pos2::new(
            fab_rect.min.x - ZOOM_PILL_W - 10.0,
            fab_rect.center().y - ZOOM_PILL_H * 0.5,
        ),
        Vec2::new(ZOOM_PILL_W, ZOOM_PILL_H),
    );
    let glass_fill = Color32::from_rgba_unmultiplied(
        palette.panel_bg.r(),
        palette.panel_bg.g(),
        palette.panel_bg.b(),
        228,
    );
    let anchor = default_zoom_anchor(stage_rect, vis);
    let old_zoom = vis.stage_zoom;
    let mut next_zoom = old_zoom;

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(pill_rect), |ui| {
        egui::Frame::new()
            .fill(glass_fill)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(17.0)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .shadow(egui::epaint::Shadow {
                offset: [0, 3],
                blur: 14,
                spread: 0,
                color: Color32::from_black_alpha(if palette.dark { 95 } else { 36 }),
            })
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let step_btn = |ui: &mut egui::Ui, lbl: &str, enabled: bool| -> bool {
                        let btn = egui::Button::new(
                            RichText::new(lbl).small().strong().color(if enabled {
                                palette.text_primary
                            } else {
                                palette.text_muted
                            }),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::splat(20.0));
                        ui.add_enabled(enabled, btn).clicked()
                    };

                    if step_btn(ui, "−", next_zoom > STAGE_ZOOM_MIN + 0.01) {
                        next_zoom = (next_zoom / 1.35).clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
                    }

                    ui.scope(|ui| {
                        ui.spacing_mut().slider_width = 96.0;
                        ui.add(
                            egui::Slider::new(&mut next_zoom, STAGE_ZOOM_MIN..=STAGE_ZOOM_MAX)
                                .logarithmic(true)
                                .show_value(false),
                        )
                        .on_hover_text("Zoom stage (or use mouse wheel; drag canvas to pan)");
                    });

                    if step_btn(ui, "+", next_zoom < STAGE_ZOOM_MAX - 0.01) {
                        next_zoom = (next_zoom * 1.35).clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
                    }

                    let zoom_lbl = if next_zoom < 10.0 {
                        format!("{next_zoom:.1}x")
                    } else {
                        format!("{next_zoom:.0}x")
                    };
                    let zoomed = next_zoom > STAGE_ZOOM_MIN + 0.01;
                    let reset_btn = egui::Button::new(
                        RichText::new(zoom_lbl).small().strong().color(if zoomed {
                            palette.accent_hover
                        } else {
                            palette.text_muted
                        }),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(34.0, 20.0));
                    if ui
                        .add(reset_btn)
                        .on_hover_text("Reset zoom to 1.0x")
                        .clicked()
                    {
                        next_zoom = STAGE_ZOOM_MIN;
                    }
                });
            });
    });

    if (next_zoom - old_zoom).abs() > 1e-4 {
        vis.stage_pan = zoom_around_anchor(stage_rect, old_zoom, next_zoom, vis.stage_pan, anchor);
        vis.stage_zoom = next_zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
        if vis.stage_zoom <= 1.0001 {
            vis.stage_pan = Vec2::ZERO;
        }
    }

    pill_rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_around_anchor_keeps_ground_pinned_and_clamps_pan() {
        let stage = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(800.0, 600.0));
        let anchor = Pos2::new(stage.center().x, stage.max.y);
        let pan = zoom_around_anchor(stage, 1.0, 2.0, Vec2::ZERO, anchor);
        let vrect = virtual_stage_rect(stage, 2.0, pan);
        assert!((vrect.max.y - stage.max.y).abs() < 1e-3);
        assert!((vrect.width() - 1600.0).abs() < 1e-3);
        assert!((vrect.height() - 1200.0).abs() < 1e-3);

        // Returning to 1.0x resets pan cleanly to zero
        let reset = zoom_around_anchor(stage, 2.0, 1.0, pan, anchor);
        assert_eq!(reset, Vec2::ZERO);
        assert_eq!(virtual_stage_rect(stage, 1.0, Vec2::new(500.0, -500.0)), stage);
    }
}
