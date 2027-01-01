use super::{toolbar::icon, Panel, Sharing};
use crate::{
    icons::IconKind,
    visualiser::{stage::format_short_metric, RefCategory, REF_OBJECTS},
};
use egui::Ui;
use std::time::Instant;

impl Panel {
    pub(super) fn reference_picker(&mut self, ui: &mut Ui, s: &mut Sharing) {
        let current = s.reference();
        let selected = current.and_then(|id| REF_OBJECTS.iter().find(|spec| spec.id == id));
        let tooltip = match selected {
            Some(r) => format!(
                "Change reference object · {} ({})",
                r.name,
                format_short_metric(r.height_cm)
            ),
            None if current.is_some() => "Change unavailable reference object".into(),
            None => "Add reference object".into(),
        };
        let id = ui.make_persistent_id("reference_object");
        let trigger = icon(
            ui,
            if current.is_some() {
                IconKind::Grid
            } else {
                IconKind::Plus
            },
            &tooltip,
        );
        if trigger.clicked() {
            self.reference_filter.clear();
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        egui::popup_below_widget(
            ui,
            id,
            &trigger,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width(248.);
                ui.strong("Shared reference object");
                if s.paused.is_some() {
                    ui.label("Resume sharing to change the object.");
                    return;
                }
                if current.is_some() {
                    ui.label(selected.map_or("Unavailable object", |r| r.name));
                    if ui.button("Remove reference object").clicked() {
                        s.set_reference(None, Instant::now());
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.reference_filter)
                        .hint_text("Search objects")
                        .desired_width(f32::INFINITY),
                );
                let filter = self.reference_filter.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .id_salt(&filter)
                    .max_height(260.)
                    .show(ui, |ui| {
                        let mut any = false;
                        for (category, title) in [
                            (RefCategory::Micro, "Micro"),
                            (RefCategory::Small, "Small objects"),
                            (RefCategory::PeopleAndEveryday, "People & everyday"),
                            (RefCategory::Buildings, "Famous buildings"),
                            (RefCategory::Macro, "Macro"),
                        ] {
                            let mut heading = true;
                            for spec in REF_OBJECTS.iter().filter(|r| {
                                r.category == category && r.name.to_lowercase().contains(&filter)
                            }) {
                                if heading {
                                    ui.separator();
                                    ui.small(title);
                                    heading = false;
                                    any = true;
                                }
                                let label = format!(
                                    "{} · {}",
                                    spec.name,
                                    format_short_metric(spec.height_cm)
                                );
                                if ui
                                    .selectable_label(current == Some(spec.id), label)
                                    .clicked()
                                {
                                    s.set_reference(Some(spec.id), Instant::now());
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                        }
                        if !any {
                            ui.label("No matching objects");
                        }
                    });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, Event, PointerButton};
    use fchat_protocol::shared_visualiser::Packet;
    use fchat_storage::{LogMessageType, LogRecord, LogStore};

    #[test]
    fn reference_picker_searches_selects_and_removes_a_single_object() {
        let dir = tempfile::tempdir().unwrap();
        let logs = LogStore::new(dir.path());
        for (sender, packet) in [
            ("Alice", Packet::Invite(1, [170.; 2], false)),
            ("Bob", Packet::Accept(1)),
        ] {
            logs.append(
                "Alice",
                "bob",
                "Bob",
                &LogRecord {
                    time: chrono::Utc::now(),
                    msg_type: LogMessageType::Action,
                    sender: sender.into(),
                    text: packet.encode("compared.")[4..].to_owned(),
                },
            )
            .unwrap();
        }
        let mut session = crate::bbcode::editor::completion::test_session(dir.path());
        let key = session.ensure_private_conversation("Bob");
        let sharing = session
            .conversation_mut(&key)
            .unwrap()
            .sharing
            .as_mut()
            .unwrap();
        let mut panel = Panel::new(Some(1), false);
        let ctx = egui::Context::default();
        let mut frame = |events| {
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        panel.reference_picker(ui, sharing);
                    });
                },
            );
            (output, sharing.reference())
        };
        let mut click = |pos, input: Option<&str>| {
            frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }]);
            }
            if let Some(text) = input {
                frame(vec![Event::Text(text.to_owned())]);
            }
            frame(vec![])
        };
        let find = |out: &egui::FullOutput, label: &str| {
            out.shapes
                .iter()
                .find_map(|s| {
                    let egui::Shape::Text(t) = &s.shape else {
                        return None;
                    };
                    t.galley
                        .text()
                        .starts_with(label)
                        .then(|| t.galley.rect.translate(t.pos.to_vec2()).center())
                })
                .unwrap_or_else(|| panic!("missing {label}"))
        };
        let trigger = pos2(20., 20.);
        let (out, _) = click(trigger, None);
        let (out, _) = click(find(&out, "Search objects"), Some("giraffe"));
        let (_, selected) = click(find(&out, "Giraffe"), None);
        assert_eq!(selected, Some(13));
        let (out, _) = click(trigger, None);
        assert_eq!(click(find(&out, "Remove reference object"), None).1, None);
        assert!(sharing.due().is_none());
    }
}
