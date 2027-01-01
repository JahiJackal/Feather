use super::{stage::overlay, *};
use crate::{
    icons::{paint_icon, IconKind},
    theme::ThemePalette,
};
use egui::{pos2, vec2, Button, Color32, Rect, Response, Stroke, UiBuilder};
use fchat_core::shared_visualiser::Edit;

const BUTTON: f32 = 26.;
const END: Color32 = Color32::from_rgb(183, 42, 56);

fn square(ui: &mut Ui, tooltip: &str) -> Response {
    ui.add(Button::new("").min_size(egui::Vec2::splat(BUTTON)))
        .on_hover_text(tooltip)
}

pub(super) fn icon(ui: &mut Ui, kind: IconKind, tooltip: &str) -> Response {
    let response = square(ui, tooltip);
    paint_icon(
        ui.painter(),
        response.rect.center(),
        18.,
        kind,
        ui.visuals().text_color(),
    );
    response
}

impl Panel {
    pub(super) fn toggle_floating(&mut self) {
        self.floating = !self.floating;
        self.controls_open = false;
    }

    fn picture_in_picture(&mut self, ui: &mut Ui, width: f32) {
        let label = if self.floating {
            "Dock"
        } else {
            "Picture in Picture"
        };
        let tooltip = if self.floating {
            "Dock in conversation"
        } else {
            "Picture in Picture"
        };
        let response = if width > BUTTON {
            ui.add(Button::new(label).min_size(vec2(width, BUTTON)))
                .on_hover_text(tooltip)
        } else {
            let response = square(ui, tooltip);
            let center = response.rect.center();
            let color = ui.visuals().text_color();
            ui.painter().rect_stroke(
                Rect::from_center_size(center, vec2(18., 14.)),
                2.,
                Stroke::new(1.5_f32, color),
                egui::StrokeKind::Inside,
            );
            let offset = if self.floating {
                vec2(0., -2.)
            } else {
                vec2(3., 2.)
            };
            ui.painter().rect_filled(
                Rect::from_center_size(center + offset, vec2(8., 5.)),
                1.,
                color,
            );
            response
        };
        if response.clicked() {
            self.toggle_floating();
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let id = ui.make_persistent_id("visualiser_settings");
        let trigger = icon(ui, IconKind::Settings, "Visualiser settings");
        if trigger.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        egui::popup_below_widget(
            ui,
            id,
            &trigger,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width(175.);
                self.image_toggle(ui);
                ui.checkbox(&mut self.animate, "Animate");
            },
        );
    }

    pub(super) fn toolbar(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        s: &mut Sharing,
        names: [&str; 2],
        due: Option<Instant>,
    ) {
        let compact = rect.width() < 465.;
        let pip_width = if self.floating && !compact {
            56.
        } else if rect.width() >= 740. {
            132.
        } else {
            BUTTON
        };
        let right_w = if compact { 70. } else { 144. };
        let right_w = right_w + pip_width + 4.;
        let inset = rect.shrink(5.);
        let right = Rect::from_min_size(
            pos2(inset.right() - right_w, inset.top()),
            vec2(right_w, 46.),
        );
        let left =
            Rect::from_min_size(inset.min, vec2((inset.width() - right_w - 5.).max(1.), 46.));
        overlay(ui, 2, left, |ui| {
            ui.spacing_mut().interact_size = vec2(BUTTON, BUTTON);
            ui.horizontal(|ui| {
                if left.width() < 210.
                    || (left.width() < 414. && self.mode != controls::Mode::Exact)
                {
                    let title = match self.mode {
                        controls::Mode::Exact => "Set height".into(),
                        controls::Mode::Factor => format!("{}×", self.amount),
                        controls::Mode::Distance => {
                            format!("{} {}", self.amount, self.unit.label())
                        }
                        controls::Mode::Percent => format!("{}%", self.amount),
                    };
                    ui.menu_button(title, |ui| {
                        ui.horizontal(|ui| self.amount_controls(ui));
                    });
                } else {
                    self.amount_controls(ui);
                }
                self.reference_picker(ui, s);
                self.settings(ui);
                if icon(ui, IconKind::Eye, "Hide Visualiser").clicked() {
                    s.collapsed = true;
                }
                if left.width() > 590.
                    && !self.pictures
                    && self.people.iter().any(|p| {
                        p.data.height_image_url.is_some()
                            || p.data.penis_image_url.is_some()
                            || p.data.penis_side_image_url.is_some()
                    })
                    && ui.button("Load profile images").clicked()
                {
                    self.pictures = true;
                }
            });
        });
        overlay(ui, 3, right, |ui| {
            ui.spacing_mut().interact_size = vec2(BUTTON, BUTTON);
            ui.horizontal(|ui| {
                self.picture_in_picture(ui, pip_width);
                ui.add_enabled_ui(s.both() && s.paused.is_none(), |ui| {
                    let reset = square(ui, "Reset both heights");
                    ui.painter().text(
                        reset.rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "↺",
                        egui::FontId::proportional(16.),
                        ui.visuals().text_color(),
                    );
                    if reset.clicked() {
                        self.height_fields = Default::default();
                        let now = Instant::now();
                        for i in 0..2 {
                            s.edit(i, Edit::Reset, now);
                        }
                    }
                });
                let caption = if compact { "" } else { "End sharing" };
                let button =
                    Button::new(egui::RichText::new(caption).size(14.).color(Color32::WHITE))
                        .fill(END)
                        .stroke(Stroke::NONE)
                        .min_size(vec2(if compact { BUTTON } else { 100. }, BUTTON));
                let end = ui.add(button).on_hover_text("End sharing");
                if compact {
                    paint_icon(
                        ui.painter(),
                        end.rect.center(),
                        17.,
                        IconKind::LogOut,
                        Color32::WHITE,
                    );
                }
                if end.clicked() {
                    s.end();
                }
            });
        });
        if s.paused.is_some() || s.due().is_some() {
            let area = Rect::from_min_size(inset.min + vec2(0., 45.), vec2(inset.width(), 90.));
            overlay(ui, 4, area, |ui| {
                if let Some(reason) = s.paused {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(reason);
                        if ui.button("Resume").clicked() {
                            s.paused = None;
                        }
                    });
                }
                preview(ui, s, names[0], names[1], due);
            });
        }
    }

    pub(super) fn camera_controls(
        &mut self,
        ui: &mut Ui,
        canvas: Rect,
        stage: Rect,
        cards_right: f32,
        palette: &ThemePalette,
    ) {
        let spare = stage.right() - cards_right;
        let bottom = if spare > zoom::ZOOM_PILL_W + zoom::ZOOM_FAB_GAP + 54. {
            stage.bottom() - 9.
        } else {
            canvas.bottom() - 15.
        };
        let fit = Rect::from_min_size(pos2(stage.right() - 40., bottom - 32.), vec2(32., 32.));
        let mut layer = ui.new_child(UiBuilder::new().id_salt("dm_zoom").max_rect(stage));
        layer.set_clip_rect(stage.intersect(ui.clip_rect()));
        let anchor = pos2(canvas.center().x, canvas.bottom() - 32.);
        zoom::render_zoom_bar(
            &mut layer,
            canvas,
            fit,
            anchor,
            &mut self.zoom,
            &mut self.pan,
            palette,
        );
        let button = layer
            .put(
                fit,
                Button::new("")
                    .corner_radius(16.)
                    .fill(palette.panel_bg)
                    .stroke((1., palette.border)),
            )
            .on_hover_text("Fit both figures");
        let center = button.rect.center();
        let stroke = Stroke::new(1.8_f32, palette.text_primary);
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let corner = center + vec2(x * 7., y * 7.);
                layer
                    .painter()
                    .line_segment([corner, corner - vec2(x * 5., 0.)], stroke);
                layer
                    .painter()
                    .line_segment([corner, corner - vec2(0., y * 5.)], stroke);
            }
        }
        if button.clicked() {
            self.zoom = zoom::STAGE_ZOOM_MIN;
            self.pan = egui::Vec2::ZERO;
        }
    }
}
