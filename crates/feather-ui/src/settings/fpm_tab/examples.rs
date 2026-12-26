//! Small, local diagrams for the expected crop, units and model colors.
use super::*;
use crate::svg_silhouettes::{rasterize_svg_silhouette, require};
use egui::{vec2, Rect, Stroke, StrokeKind};

pub(super) enum Example<'a> {
    Image(ImageField),
    Name(&'a str, Color32),
    Clock,
    Volume,
    Foot,
    Skin([u8; 3]),
    Nails([u8; 3]),
}

pub(super) fn card(
    ui: &mut Ui,
    p: &ThemePalette,
    title: &str,
    help: &str,
    example: Example<'_>,
    controls: impl FnOnce(&mut Ui),
) {
    ui.push_id(title, |ui| {
        egui::Frame::new()
            .inner_margin(10)
            .fill(p.sidebar_bg)
            .corner_radius(8.)
            .stroke(Stroke::new(1.0_f32, p.border))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(112., 92.), egui::Sense::hover());
                    if ui.is_rect_visible(r) {
                        draw(ui, r, p, example);
                    }
                    ui.add_space(4.);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 4.;
                        ui.label(RichText::new(title).strong().size(15.));
                        ui.label(RichText::new(help).color(p.text_muted));
                        controls(ui);
                    });
                });
            });
    });
}

fn draw(ui: &Ui, r: Rect, p: &ThemePalette, example: Example<'_>) {
    let paint = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    let c = r.center();
    let ink = p.accent_hover;
    let stroke = Stroke::new(2.0_f32, ink);
    paint.rect_filled(r, 6., p.input_bg);
    let text = |y: f32, label: &str, color: Color32| {
        paint.text(
            c + vec2(0., y),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(13.),
            color,
        );
    };
    let line = |x, y, xx, yy| {
        paint.line_segment([c + vec2(x, y), c + vec2(xx, yy)], stroke);
    };
    let rgb = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    match example {
        Example::Image(ImageField::Portrait) => {
            let frame = Rect::from_center_size(c, vec2(70., 70.));
            paint.rect_filled(frame, 10., p.panel_bg);
            paint.circle_filled(c + vec2(0., -10.), 15., ink);
            paint.rect_filled(
                Rect::from_center_size(c + vec2(0., 20.), vec2(50., 20.)),
                egui::CornerRadius {
                    nw: 15,
                    ne: 15,
                    sw: 4,
                    se: 4,
                },
                ink,
            );
            paint.rect_stroke(frame, 10., stroke, StrokeKind::Inside);
        }
        Example::Image(field) => {
            let key = match field {
                ImageField::Height => "human_female",
                ImageField::Front => "phallic",
                ImageField::Side => "phallic_side",
                _ => unreachable!(),
            };
            let def = require(key);
            let id = egui::Id::new(("metadata_example", key));
            let tex = ui
                .ctx()
                .data(|d| d.get_temp::<egui::TextureHandle>(id))
                .unwrap_or_else(|| {
                    let pixels = rasterize_svg_silhouette(
                        def.svg_xml,
                        def.vb_w,
                        def.vb_h,
                        128,
                        Color32::WHITE,
                    );
                    let tex = ui
                        .ctx()
                        .load_texture(key, pixels, egui::TextureOptions::LINEAR);
                    ui.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
                    tex
                });
            let h = 76_f32.min(94. / def.aspect());
            let bounds = Rect::from_center_size(c, vec2(h * def.aspect(), h));
            paint.image(
                tex.id(),
                bounds,
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                ink,
            );
            paint.rect_stroke(
                bounds.expand(3.),
                2.,
                Stroke::new(1.0_f32, p.text_muted),
                StrokeKind::Inside,
            );
        }
        Example::Name(name, color) => {
            text(-13., name, color);
            for (y, end) in [(7., 39.), (16., 17.)] {
                paint.line_segment(
                    [c + vec2(-39., y), c + vec2(end, y)],
                    Stroke::new(4.0_f32, p.border),
                );
            }
        }
        Example::Clock => {
            paint.circle_stroke(c, 30., stroke);
            line(0., 0., 0., -19.);
            line(0., 0., 14., 7.);
            paint.circle_filled(c, 3., ink);
        }
        Example::Volume => {
            let cup = Rect::from_center_size(c + vec2(0., -9.), vec2(46., 48.));
            paint.rect_filled(
                Rect::from_min_max(cup.min + vec2(3., 18.), cup.max - vec2(3., 3.)),
                3.,
                ink.gamma_multiply(0.5),
            );
            paint.rect_stroke(cup, 5., stroke, StrokeKind::Inside);
            for i in 0..4 {
                let y = -23. + i as f32 * 9.;
                line(-22., y, -12., y);
            }
            text(29., "300 ml", p.text_primary);
        }
        Example::Foot => {
            paint.rect_filled(
                Rect::from_center_size(c + vec2(0., -9.), vec2(80., 22.)),
                10.,
                ink,
            );
            paint.rect_filled(
                Rect::from_center_size(c + vec2(-28., -21.), vec2(24., 30.)),
                5.,
                ink,
            );
            line(-40., 13., 40., 13.);
            line(-40., 8., -40., 18.);
            line(40., 8., 40., 18.);
            text(30., "28 cm", p.text_primary);
        }
        Example::Skin(color) => {
            paint.circle_filled(c, 29., rgb(color));
            paint.circle_stroke(c, 29., Stroke::new(1.0_f32, p.border));
        }
        Example::Nails(color) => {
            for i in 0..4 {
                let x = -33. + 22. * i as f32;
                let y = -15. + i as f32 * 4.;
                paint.rect_filled(
                    Rect::from_center_size(c + vec2(x, y + 14.), vec2(21., 53.)),
                    10.,
                    Color32::from_rgb(212, 161, 133),
                );
                paint.rect_filled(
                    Rect::from_center_size(c + vec2(x, y), vec2(15., 17.)),
                    6.,
                    rgb(color),
                );
            }
        }
    }
}
