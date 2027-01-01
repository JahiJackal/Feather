//! Smooth zoom & pan math and bottom-right floating zoom slider for the Visualiser stage.

use super::{stage::VisualizeMode, VisualizeState};
use crate::theme::ThemePalette;
use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};

pub const STAGE_ZOOM_MIN: f32 = 1.0;
pub const STAGE_ZOOM_MAX: f32 = 16.0;
pub const ZOOM_PILL_W: f32 = 204.0;
pub const ZOOM_PILL_H: f32 = 34.0;
pub const ZOOM_FAB_GAP: f32 = 12.0;

fn max_stage_pan_px(stage_rect: Rect, zoom: f32) -> Vec2 {
    Vec2::new(
        ((stage_rect.width() * zoom - stage_rect.width()) * 0.5).max(0.0),
        ((stage_rect.height() * zoom - stage_rect.height()) * 0.5).max(0.0),
    )
}

/// Clamp normalized `pan` (`[-1.0, 1.0]` per axis) so the zoomed virtual stage covers `stage_rect`.
pub fn clamp_stage_pan(zoom: f32, pan: Vec2) -> Vec2 {
    let z = if zoom.is_finite() {
        zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX)
    } else {
        STAGE_ZOOM_MIN
    };
    if z <= STAGE_ZOOM_MIN + 1e-4 {
        return Vec2::ZERO;
    }
    Vec2::new(
        if pan.x.is_finite() {
            pan.x.clamp(-1.0, 1.0)
        } else {
            0.0
        },
        if pan.y.is_finite() {
            pan.y.clamp(-1.0, 1.0)
        } else {
            0.0
        },
    )
}

/// Apply a screen-point drag delta to normalized `pan`, clamped to `[-1.0, 1.0]`.
pub fn pan_stage_by_delta(stage_rect: Rect, zoom: f32, pan: Vec2, delta_px: Vec2) -> Vec2 {
    let z = if zoom.is_finite() {
        zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX)
    } else {
        STAGE_ZOOM_MIN
    };
    if z <= STAGE_ZOOM_MIN + 1e-4 {
        return Vec2::ZERO;
    }
    let cur = clamp_stage_pan(z, pan);
    let max_pan = max_stage_pan_px(stage_rect, z);
    let nx = if max_pan.x > 1e-4 {
        cur.x + delta_px.x / max_pan.x
    } else {
        0.0
    };
    let ny = if max_pan.y > 1e-4 {
        cur.y + delta_px.y / max_pan.y
    } else {
        0.0
    };
    clamp_stage_pan(z, Vec2::new(nx, ny))
}

/// Compute the virtual stage rectangle in screen coordinates for the given `zoom` and normalized `pan`.
pub fn virtual_stage_rect(stage_rect: Rect, zoom: f32, pan: Vec2) -> Rect {
    let z = if zoom.is_finite() {
        zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX)
    } else {
        STAGE_ZOOM_MIN
    };
    if z <= STAGE_ZOOM_MIN + 1e-4 {
        return stage_rect;
    }
    let clamped = clamp_stage_pan(z, pan);
    let max_pan = max_stage_pan_px(stage_rect, z);
    let center = stage_rect.center() + Vec2::new(clamped.x * max_pan.x, clamped.y * max_pan.y);
    Rect::from_center_size(center, stage_rect.size() * z)
}

/// Update normalized `pan` when zooming from `old_zoom` to `new_zoom` so `anchor` stays stationary on screen.
pub fn zoom_around_anchor(
    stage_rect: Rect,
    old_zoom: f32,
    new_zoom: f32,
    pan: Vec2,
    anchor: Pos2,
) -> Vec2 {
    let old_z = old_zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
    let new_z = new_zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
    if new_z <= STAGE_ZOOM_MIN + 1e-4 {
        return Vec2::ZERO;
    }
    let old_clamped = clamp_stage_pan(old_z, pan);
    let old_max = max_stage_pan_px(stage_rect, old_z);
    let old_pan_px = Vec2::new(old_clamped.x * old_max.x, old_clamped.y * old_max.y);
    let ratio = new_z / old_z;
    let delta = anchor - stage_rect.center();
    let next_px = delta * (1.0 - ratio) + old_pan_px * ratio;
    let new_max = max_stage_pan_px(stage_rect, new_z);
    let nx = if new_max.x > 1e-4 {
        next_px.x / new_max.x
    } else {
        0.0
    };
    let ny = if new_max.y > 1e-4 {
        next_px.y / new_max.y
    } else {
        0.0
    };
    clamp_stage_pan(new_z, Vec2::new(nx, ny))
}

fn round4(v: f32) -> f32 {
    (v * 10_000.0).round() / 10_000.0
}

pub(super) fn encode_camera_snapshot(zoom: f32, pan: Vec2) -> (Option<f32>, Option<[f32; 2]>) {
    let z = if zoom.is_finite() {
        zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX)
    } else {
        STAGE_ZOOM_MIN
    };
    if z <= STAGE_ZOOM_MIN + 1e-4 {
        return (None, None);
    }
    let p = clamp_stage_pan(z, pan);
    let px = round4(p.x);
    let py = round4(p.y);
    let pan_opt = (px.abs() > 1e-4 || py.abs() > 1e-4).then_some([px, py]);
    (Some(round4(z)), pan_opt)
}

pub(super) fn decode_camera_snapshot(zoom: Option<f32>, pan: Option<[f32; 2]>) -> (f32, Vec2) {
    let z = zoom
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX))
        .unwrap_or(STAGE_ZOOM_MIN);
    if z <= STAGE_ZOOM_MIN + 1e-4 {
        return (STAGE_ZOOM_MIN, Vec2::ZERO);
    }
    let p = pan.map(|[x, y]| Vec2::new(x, y)).unwrap_or(Vec2::ZERO);
    (z, clamp_stage_pan(z, p))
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
    let anchor = default_zoom_anchor(stage_rect, vis);
    render_zoom_bar(
        ui,
        stage_rect,
        fab_rect,
        anchor,
        &mut vis.stage_zoom,
        &mut vis.stage_pan,
        palette,
    )
}

/// Shared by the modal and DM stages. Reserve the trailing button separately
/// so each stage can place its own action next to the slider.
pub(crate) fn render_zoom_bar(
    ui: &mut egui::Ui,
    stage_rect: Rect,
    fab_rect: Rect,
    anchor: Pos2,
    zoom: &mut f32,
    pan: &mut Vec2,
    palette: &ThemePalette,
) -> Rect {
    let right_edge = fab_rect.min.x - ZOOM_FAB_GAP;
    let container_rect = Rect::from_min_max(
        Pos2::new(
            (stage_rect.min.x + 12.0).min(right_edge - ZOOM_PILL_W),
            fab_rect.center().y - ZOOM_PILL_H * 0.5,
        ),
        Pos2::new(right_edge, fab_rect.center().y + ZOOM_PILL_H * 0.5),
    );
    let glass_fill = Color32::from_rgba_unmultiplied(
        palette.panel_bg.r(),
        palette.panel_bg.g(),
        palette.panel_bg.b(),
        228,
    );
    let old_zoom = *zoom;
    let mut next_zoom = old_zoom;

    let frame_resp = ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(container_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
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
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let step_btn = |ui: &mut egui::Ui, lbl: &str, enabled: bool| -> bool {
                        let btn = egui::Button::new(RichText::new(lbl).small().strong().color(
                            if enabled {
                                palette.text_primary
                            } else {
                                palette.text_muted
                            },
                        ))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::splat(20.0));
                        ui.add_enabled(enabled, btn).clicked()
                    };

                    // Laid out right-to-left so the pill's right edge stays pinned cleanly
                    // to the left of the Share FAB even when fonts or labels widen.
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

                    if step_btn(ui, "+", next_zoom < STAGE_ZOOM_MAX - 0.01) {
                        next_zoom = (next_zoom * 1.35).clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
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

                    if step_btn(ui, "−", next_zoom > STAGE_ZOOM_MIN + 0.01) {
                        next_zoom = (next_zoom / 1.35).clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
                    }
                })
                .response
                .rect
        },
    );

    if (next_zoom - old_zoom).abs() > 1e-4 {
        *pan = zoom_around_anchor(stage_rect, old_zoom, next_zoom, *pan, anchor);
        *zoom = next_zoom.clamp(STAGE_ZOOM_MIN, STAGE_ZOOM_MAX);
        if *zoom <= 1.0001 {
            *pan = Vec2::ZERO;
        }
    }

    frame_resp.inner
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
        assert_eq!(
            virtual_stage_rect(stage, 1.0, Vec2::new(500.0, -500.0)),
            stage
        );

        // Normalized pan keeps the same relative framing across different viewport sizes
        let panned = pan_stage_by_delta(stage, 2.0, Vec2::ZERO, Vec2::new(200.0, -150.0));
        assert!((panned.x - 0.5).abs() < 1e-4);
        assert!((panned.y + 0.5).abs() < 1e-4);
        let embed = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 224.0));
        let v_dialog = virtual_stage_rect(stage, 2.0, panned);
        let v_embed = virtual_stage_rect(embed, 2.0, panned);
        let rel_dialog = (stage.center() - v_dialog.min) / v_dialog.size();
        let rel_embed = (embed.center() - v_embed.min) / v_embed.size();
        assert!((rel_dialog.x - rel_embed.x).abs() < 1e-4);
        assert!((rel_dialog.y - rel_embed.y).abs() < 1e-4);
    }

    #[test]
    fn zoom_pill_stays_left_of_share_fab_without_overlap() {
        let stage = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(1000.0, 700.0));
        let fab_size = 42.0_f32;
        let fab_center = Pos2::new(
            stage.max.x - 16.0 - fab_size * 0.5,
            stage.max.y - 16.0 - fab_size * 0.5,
        );
        let fab_rect = Rect::from_center_size(fab_center, Vec2::splat(fab_size));
        let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);

        for font_size in [13.0_f32, 16.0, 20.0] {
            for zoom in [1.0_f32, 9.9, 16.0] {
                let ctx = egui::Context::default();
                palette.apply_to_egui(&ctx, font_size);
                let mut vis = VisualizeState::default();
                vis.stage_zoom = zoom;
                let mut zoom_rect = Rect::NOTHING;

                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        zoom_rect = render_zoom_controls(ui, stage, fab_rect, &mut vis, &palette);
                    });
                });

                assert!(
                    !zoom_rect.intersects(fab_rect),
                    "zoom pill {zoom_rect:?} overlaps Share FAB {fab_rect:?} (font_size={font_size}, zoom={zoom})"
                );
                assert!(
                    (zoom_rect.max.x - (fab_rect.min.x - ZOOM_FAB_GAP)).abs() <= 1.0,
                    "zoom pill right edge {} should align to {} (font_size={font_size}, zoom={zoom})",
                    zoom_rect.max.x,
                    fab_rect.min.x - ZOOM_FAB_GAP
                );
                assert!(
                    (zoom_rect.center().y - fab_rect.center().y).abs() <= 4.0,
                    "zoom pill vertical center {} should align with FAB {} (font_size={font_size})",
                    zoom_rect.center().y,
                    fab_rect.center().y
                );
                assert!(
                    zoom_rect.width() >= 160.0 && zoom_rect.width() <= 280.0,
                    "zoom pill width {} should stay compact (font_size={font_size}, zoom={zoom})",
                    zoom_rect.width()
                );
            }
        }
    }
}
