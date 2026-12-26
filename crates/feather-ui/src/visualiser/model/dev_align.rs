//! Dev Tools (`F12`) live alignment tuner for the 3D Foot Visualiser model.
//! Compiled only under `#[cfg(any(debug_assertions, feature = "dev-tools"))]`.

use super::{
    foot::{get_foot_alignment, set_foot_alignment, FootAlignment, FootPose, FootViewAlign},
    Model, SKIN_TONES,
};
use crate::fonts::bold_font_family;
use crate::theme::ThemePalette;
use crate::visualiser::artwork::Artwork;
use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

pub(crate) fn render_dev_tools_section(ui: &mut Ui, palette: &ThemePalette) {
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    egui::CollapsingHeader::new(
        RichText::new("3D Foot Model Alignment")
            .family(bold_font_family())
            .color(palette.accent_hover),
    )
    .id_salt("dev_3d_foot_alignment_hdr")
    .default_open(false)
    .show(ui, |ui| {
        ui.label(
            RichText::new(
                "Adjust 3D foot projection angles, framing offsets, and ankle trim live. \
                 Changes immediately update the Visualiser stage.",
            )
            .small()
            .color(palette.text_muted),
        );
        ui.add_space(6.0);

        let mut align = get_foot_alignment(ui.ctx());
        let original = align;

        // Live triple preview (Sole + Top + Side) with center crosshairs and bounding frame.
        let preview_tones = [SKIN_TONES[1], SKIN_TONES[1], SKIN_TONES[1]];
        let sole_model = Model::new_foot(ui.ctx(), FootPose::Sole, preview_tones, None);
        let top_model = Model::new_foot(ui.ctx(), FootPose::Top, preview_tones, None);
        let side_model = Model::new_foot(ui.ctx(), FootPose::SideUp, preview_tones, None);

        let total_w = ui.available_width().max(260.0);
        let gap = 6.0_f32;
        let box_w = ((total_w - gap * 2.0) / 3.0).max(86.0);
        let box_h = 148.0_f32;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            paint_preview_box(ui, "Sole", box_w, box_h, sole_model, false, palette);
            paint_preview_box(ui, "Top View", box_w, box_h, top_model, false, palette);
            paint_preview_box(ui, "Side View", box_w, box_h, side_model, true, palette);
        });

        ui.add_space(8.0);
        render_view_sliders(ui, "Sole View", "Mirror left/right", &mut align.sole, palette);
        ui.add_space(6.0);
        render_view_sliders(ui, "Top View", "Mirror left/right", &mut align.top, palette);
        ui.add_space(6.0);
        render_view_sliders(
            ui,
            "Side View",
            "Flip side (medial / lateral)",
            &mut align.side,
            palette,
        );

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Reset Defaults").clicked() {
                align = FootAlignment::default();
            }
            if ui
                .button("Copy Calibration")
                .on_hover_text("Copy current Sole & Side alignment values to clipboard")
                .clicked()
            {
                let snippet = format_calibration_snippet(align);
                ui.ctx().copy_text(snippet);
            }
        });

        if align != original {
            set_foot_alignment(ui.ctx(), align);
            ui.ctx().request_repaint();
        }
    });
}

fn paint_preview_box(
    ui: &mut Ui,
    title: &str,
    box_w: f32,
    box_h: f32,
    model: Model,
    side: bool,
    palette: &ThemePalette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(box_w, box_h), Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        6.0,
        palette.sidebar_bg,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    p.text(
        Pos2::new(rect.min.x + 8.0, rect.min.y + 5.0),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(11.0),
        palette.text_muted,
    );

    let inner = Rect::from_min_max(
        Pos2::new(rect.min.x + 12.0, rect.min.y + 24.0),
        Pos2::new(rect.max.x - 12.0, rect.max.y - 10.0),
    );
    let aspect = model.aspect().clamp(0.1, 4.0);
    let draw_size = if side {
        // Horizontal: width = length, height = length * aspect
        let len = inner.width().min(inner.height() / aspect);
        Vec2::new(len, len * aspect)
    } else {
        // Upright: height = length, width = length * aspect
        let len = inner.height().min(inner.width() / aspect);
        Vec2::new(len * aspect, len)
    };
    let bounds = Rect::from_center_size(inner.center(), draw_size);

    // Subtle crosshair & tight bounding frame for alignment inspection.
    let guide = Color32::from_rgba_unmultiplied(120, 175, 255, 85);
    let center_line = Stroke::new(1.0_f32, guide);
    p.line_segment(
        [
            Pos2::new(inner.center().x, inner.min.y),
            Pos2::new(inner.center().x, inner.max.y),
        ],
        center_line,
    );
    p.line_segment(
        [
            Pos2::new(inner.min.x, inner.center().y),
            Pos2::new(inner.max.x, inner.center().y),
        ],
        center_line,
    );
    p.rect_stroke(
        bounds,
        0.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 200, 90, 130)),
        egui::StrokeKind::Outside,
    );

    let from_right = side.then_some(false);
    let horizontal_source = model.horizontal_source();
    Artwork::Model(model).paint(p, bounds, from_right, horizontal_source, Color32::WHITE);
}

fn render_view_sliders(
    ui: &mut Ui,
    heading: &str,
    flip_label: &str,
    view: &mut FootViewAlign,
    palette: &ThemePalette,
) {
    ui.label(
        RichText::new(heading)
            .small()
            .family(bold_font_family())
            .color(palette.text_primary),
    );
    egui::Grid::new(("dev_foot_align_grid", heading))
        .num_columns(2)
        .spacing([10.0, 4.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Pitch").small().color(palette.text_muted));
            ui.add(egui::Slider::new(&mut view.pitch_deg, -45.0..=45.0).suffix("°").step_by(0.5));
            ui.end_row();

            ui.label(RichText::new("Yaw").small().color(palette.text_muted));
            ui.add(egui::Slider::new(&mut view.yaw_deg, -45.0..=45.0).suffix("°").step_by(0.5));
            ui.end_row();

            ui.label(RichText::new("Roll").small().color(palette.text_muted));
            ui.add(egui::Slider::new(&mut view.roll_deg, -45.0..=45.0).suffix("°").step_by(0.5));
            ui.end_row();

            ui.label(RichText::new("Offset X").small().color(palette.text_muted));
            ui.add(egui::Slider::new(&mut view.offset_x, -0.25..=0.25).step_by(0.005));
            ui.end_row();

            ui.label(RichText::new("Offset Y").small().color(palette.text_muted));
            ui.add(egui::Slider::new(&mut view.offset_y, -0.25..=0.25).step_by(0.005));
            ui.end_row();

            ui.label(RichText::new("Ankle Cut").small().color(palette.text_muted));
            ui.add(egui::Slider::new(&mut view.ankle_cut, 0.0..=0.50).step_by(0.01));
            ui.end_row();
        });
    ui.checkbox(&mut view.flip, RichText::new(flip_label).small());
}

fn format_calibration_snippet(align: FootAlignment) -> String {
    format!(
        "FootAlignment {{\n\
         \x20   sole: FootViewAlign {{ pitch_deg: {:.1}, yaw_deg: {:.1}, roll_deg: {:.1}, offset_x: {:.3}, offset_y: {:.3}, ankle_cut: {:.2}, flip: {} }},\n\
         \x20   top:  FootViewAlign {{ pitch_deg: {:.1}, yaw_deg: {:.1}, roll_deg: {:.1}, offset_x: {:.3}, offset_y: {:.3}, ankle_cut: {:.2}, flip: {} }},\n\
         \x20   side: FootViewAlign {{ pitch_deg: {:.1}, yaw_deg: {:.1}, roll_deg: {:.1}, offset_x: {:.3}, offset_y: {:.3}, ankle_cut: {:.2}, flip: {} }},\n\
         }}",
        align.sole.pitch_deg,
        align.sole.yaw_deg,
        align.sole.roll_deg,
        align.sole.offset_x,
        align.sole.offset_y,
        align.sole.ankle_cut,
        align.sole.flip,
        align.top.pitch_deg,
        align.top.yaw_deg,
        align.top.roll_deg,
        align.top.offset_x,
        align.top.offset_y,
        align.top.ankle_cut,
        align.top.flip,
        align.side.pitch_deg,
        align.side.yaw_deg,
        align.side.roll_deg,
        align.side.offset_x,
        align.side.offset_y,
        align.side.ankle_cut,
        align.side.flip,
    )
}
