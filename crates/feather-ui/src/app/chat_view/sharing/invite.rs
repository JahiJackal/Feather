use super::{length, Panel, Sharing, WARNING};
use crate::theme::ThemePalette;
use egui::{Button, Frame, Label, RichText, Stroke, Ui};

impl Panel {
    pub(super) fn invitation(
        &mut self,
        ui: &mut Ui,
        slot: &mut Option<Box<Sharing>>,
        names: [&str; 2],
        palette: &ThemePalette,
        keep: &mut bool,
    ) {
        let incoming = slot.is_some();
        let heights = slot.as_ref().map(|s| s.initial_heights());
        ui.vertical_centered(|ui| {
            ui.set_max_width(ui.available_width().min(504.));
            ui.spacing_mut().item_spacing.y = 6.;
            ui.add_space(4.);
            ui.label(
                RichText::new("Shared Visualization")
                    .strong()
                    .size(20.)
                    .color(palette.text_primary),
            );
            ui.colored_label(
                palette.text_muted,
                if incoming {
                    format!("{} invited you to compare sizes.", names[1])
                } else {
                    "Choose your starting heights to compare sizes together.".to_owned()
                },
            );
            ui.columns(2, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    Frame::new()
                        .fill(palette.body_bg)
                        .corner_radius(9.)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .inner_margin(8.)
                        .show(col, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(names[i]).strong().color(palette.accent),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(names[i]);
                                if let Some(h) = heights {
                                    ui.label(RichText::new(length(h[i])).size(18.).strong());
                                } else {
                                    self.edited[i] |= ui
                                        .add_sized(
                                            [112., 26.],
                                            egui::DragValue::new(&mut self.initial[i])
                                                .range(
                                                    fchat_protocol::MIN_LENGTH_CM
                                                        ..=fchat_protocol::MAX_LENGTH_CM,
                                                )
                                                .speed(0.5)
                                                .suffix(" cm"),
                                        )
                                        .changed();
                                }
                            });
                        });
                }
            });
            if let Some(s) = slot.as_ref() {
                ui.label(if s.both() {
                    "You can both resize either character."
                } else {
                    "Each person can resize only their own character."
                });
            } else {
                ui.checkbox(
                    &mut self.both,
                    "Allow both participants to resize each other",
                );
            }
            self.image_toggle(ui);
            Frame::new()
                .fill(palette.warning.gamma_multiply(0.09))
                .corner_radius(7.)
                .inner_margin(8.)
                .show(ui, |ui| {
                    ui.add(
                        Label::new(RichText::new(WARNING).color(palette.text_primary))
                            .halign(egui::Align::Center)
                            .wrap(),
                    );
                });
            ui.columns(2, |cols| {
                let title = if incoming {
                    "Accept & enable"
                } else {
                    "Enable & invite"
                };
                let primary = Button::new(RichText::new(title).strong())
                    .fill(palette.accent.gamma_multiply(0.22))
                    .stroke(Stroke::new(1.0_f32, palette.accent))
                    .corner_radius(7.);
                let width = cols[0].available_width();
                if cols[0].add_sized([width, 32.], primary).clicked() {
                    if let Some(s) = slot.as_mut() {
                        s.accept();
                    } else {
                        *slot = Sharing::invite(self.initial, self.both).map(Box::new);
                        self.session = slot.as_ref().map(|s| s.session_id());
                        *keep = slot.is_some();
                    }
                }
                let secondary = if incoming {
                    "Decline & notify"
                } else {
                    "Cancel"
                };
                if cols[1]
                    .add_sized([width, 32.], Button::new(secondary).corner_radius(7.))
                    .clicked()
                {
                    if let Some(s) = slot.as_mut() {
                        s.end();
                    } else {
                        *keep = false;
                    }
                }
            });
            if let Some(s) = slot.as_mut().filter(|_| incoming) {
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        if ui.link("Hide").clicked() {
                            s.collapsed = true;
                        }
                    });
                    cols[1].vertical_centered(|ui| {
                        if ui
                            .link("Dismiss")
                            .on_hover_text("Dismiss without sending a message")
                            .clicked()
                        {
                            *keep = false;
                        }
                    });
                });
            }
            ui.add_space(4.);
        });
    }
}
