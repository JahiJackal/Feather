use super::*;
use fchat_core::shared_visualiser::Edit;

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Mode {
    #[default]
    Factor,
    Distance,
    Percent,
    Exact,
}

impl Panel {
    pub(super) fn amount_controls(&mut self, ui: &mut Ui) {
        let modes = [
            (Mode::Factor, "Multiply", 2.),
            (Mode::Distance, "Distance", 1.),
            (Mode::Percent, "Percent", 10.),
            (Mode::Exact, "Set height", 0.),
        ];
        egui::ComboBox::from_id_salt("operation")
            .width(90.)
            .selected_text(modes.iter().find(|m| m.0 == self.mode).unwrap().1)
            .show_ui(ui, |ui| {
                for (mode, label, start) in modes {
                    if ui.selectable_value(&mut self.mode, mode, label).changed() {
                        self.height_fields = Default::default();
                        self.amount = start;
                        self.unit = LengthUnit::M;
                    }
                }
            });
        let (presets, min, max, suffix): (&[f64], _, _, _) = match self.mode {
            Mode::Factor => (&[1.1, 1.5, 2., 3., 5., 10., 100.], 1.01, 1e12, "×"),
            Mode::Exact => return,
            Mode::Distance => (
                &[0.01, 0.1, 0.5, 1., 10., 100.],
                self.unit.from_cm(fchat_protocol::MIN_LENGTH_CM),
                self.unit.from_cm(fchat_protocol::MAX_LENGTH_CM),
                "",
            ),
            Mode::Percent => (&[5., 10., 25., 50., 100., 200.], 0.01, 1e6, "%"),
        };
        ui.add(
            egui::DragValue::new(&mut self.amount)
                .range(min..=max)
                .speed(0.01)
                .max_decimals(8)
                .suffix(suffix),
        );
        if self.mode == Mode::Distance {
            egui::ComboBox::from_id_salt("unit")
                .width(47.)
                .selected_text(self.unit.label())
                .show_ui(ui, |ui| {
                    for &unit in LengthUnit::ALL {
                        ui.selectable_value(&mut self.unit, unit, unit.menu_label());
                    }
                });
        }
        ui.menu_button("Presets", |ui| {
            for &v in presets {
                if ui
                    .selectable_value(&mut self.amount, v, format!("{v}{suffix}"))
                    .clicked()
                {
                    ui.close_menu();
                }
            }
        });
    }

    pub(super) fn figure_controls(
        &mut self,
        ui: &mut Ui,
        s: &mut Sharing,
        i: usize,
        name: &str,
        narrow: bool,
    ) {
        let person = &mut self.people[i];
        let height = s.heights()[i];
        let scale = height / s.initial_heights()[i];
        let current = length(
            (person.base() * scale)
                .clamp(fchat_protocol::MIN_LENGTH_CM, fchat_protocol::MAX_LENGTH_CM),
        );
        let modes = [
            (CharacterViewKind::Person, "Character"),
            (CharacterViewKind::Foot, "Foot"),
            (CharacterViewKind::Penis, "Penis"),
        ];
        let selected = modes
            .iter()
            .find(|m| m.0 == person.view)
            .map_or("Character", |m| m.1);
        ui.horizontal(|ui| {
            let label = if narrow {
                format!("{name} · {current}")
            } else {
                name.to_string()
            };
            let width = (ui.available_width() - if narrow { 0. } else { 98. }).max(18.);
            ui.add_sized(
                [width, 18.],
                egui::Label::new(egui::RichText::new(label).strong()).truncate(),
            )
            .on_hover_text(format!("{name} · height {}", length(height)));
            if !narrow {
                ui.label(current);
            }
        });
        let mut view_menu = |ui: &mut Ui| {
            egui::ComboBox::from_id_salt("view")
                .width(94.)
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (view, title) in modes {
                        ui.selectable_value(&mut person.view, view, title);
                    }
                    person.fallback_editor(ui);
                });
        };
        if narrow {
            view_menu(ui);
        }
        ui.horizontal(|ui| {
            if !narrow {
                view_menu(ui);
            }
            if i == 1 && !s.both() {
                return;
            }
            ui.add_enabled_ui(s.paused.is_none(), |ui| {
                let x = self.amount;
                let cm = self.unit.to_cm(x);
                if self.mode == Mode::Exact {
                    if let Some(cm) = height_input(ui, &mut self.height_fields[i], height) {
                        s.edit(i, Edit::Set(cm), Instant::now());
                    }
                } else {
                    for (title, grow) in [("Grow", true), ("Shrink", false)] {
                        let allowed = grow || self.mode != Mode::Percent || x < 100.;
                        if ui
                            .add_enabled(allowed, egui::Button::new(title))
                            .on_hover_text(format!("{title} {name} and scale all views"))
                            .clicked()
                        {
                            let edit = match self.mode {
                                Mode::Factor => Edit::Multiply(if grow { x } else { 1. / x }),
                                Mode::Distance => Edit::Add(if grow { cm } else { -cm }),
                                Mode::Percent => Edit::Percent(if grow { x } else { -x }),
                                Mode::Exact => unreachable!(),
                            };
                            s.edit(i, edit, Instant::now());
                        }
                    }
                }
                if ui.small_button("↺").on_hover_text("Reset height").clicked() {
                    self.height_fields[i].clear();
                    s.edit(i, Edit::Reset, Instant::now());
                }
            });
        });
    }
}
/// A unitless entry is in metres. Explicit units and feet/inches use the same
/// grammar and bounds as profile heights.
fn parse_height(text: &str) -> Option<f64> {
    let text = text.trim();
    if text
        .bytes()
        .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b','))
    {
        fchat_protocol::parse_fpm_length_cm(&format!("{text}m"))
    } else {
        fchat_protocol::parse_fpm_length_cm(text)
    }
}

pub(super) fn height_input(ui: &mut Ui, text: &mut String, current: f64) -> Option<f64> {
    let id = ui.make_persistent_id("full_height");
    let focused = ui.memory(|m| m.has_focus(id));
    let submit = ui.is_enabled()
        && focused
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let response = ui
        .add(
            egui::TextEdit::singleline(text)
                .id(id)
                .desired_width((ui.available_width() - 34.).clamp(52., 108.))
                .char_limit(32)
                .hint_text(length(current)),
        )
        .on_hover_text(
            "Full height · Enter to apply. Use metres or include a unit, e.g. 180 cm, 6 ft or 93 Gly.",
        );
    if focused && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        text.clear();
    }
    if text.trim().is_empty() {
        return None;
    }
    if let Some(cm) = parse_height(text) {
        if submit {
            text.clear();
            response.surrender_focus();
            return Some(cm);
        }
    } else {
        ui.painter().rect_stroke(
            response.rect.expand(2.),
            3.,
            (1., ui.visuals().error_fg_color),
            egui::StrokeKind::Outside,
        );
    }
    None
}
