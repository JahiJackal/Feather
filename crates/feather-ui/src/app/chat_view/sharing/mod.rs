mod controls;
mod invite;
mod people;
mod reference;
mod stage;
mod toolbar;
use crate::visualiser::view_kind::CharacterViewKind;

use super::ChatView;
use crate::visualiser::{comparison::Comparison, stage::LengthUnit, zoom, TargetShape};
use egui::{Id, Ui};
use fchat_core::shared_visualiser::{length, Phase, Sharing};
use std::time::Instant;

const WARNING: &str = "The Visualiser will automatically send private messages to sync with the other user. \
    Changes within five seconds appear as one action in chat. You can undo changes before they send.";

#[derive(Clone)]
struct Panel {
    initial: [f64; 2],
    people: [people::Person; 2],
    session: Option<u64>,
    edited: [bool; 2],
    both: bool,
    pictures: bool,
    mode: controls::Mode,
    amount: f64,
    height_fields: [String; 2],
    unit: LengthUnit,
    animate: bool,
    floating: bool,
    height_fraction: f32,
    controls_open: bool,
    reference_filter: String,
    zoom: f32,
    pan: egui::Vec2,
}

pub(super) fn toggle_setup(ui: &Ui, id: Id) {
    ui.data_mut(|d| {
        let open = d.get_temp::<bool>(id).unwrap_or(false);
        d.insert_temp(id, !open);
        d.remove::<Panel>(id);
    });
}

impl Panel {
    fn new(session: Option<u64>, pictures: bool) -> Self {
        Self {
            session,
            initial: [170.; 2],
            people: Default::default(),
            edited: [false; 2],
            both: true,
            pictures,
            mode: Default::default(),
            amount: 2.,
            height_fields: Default::default(),
            unit: LengthUnit::M,
            animate: true,
            floating: false,
            height_fraction: 1.,
            controls_open: false,
            reference_filter: String::new(),
            zoom: 1.,
            pan: egui::Vec2::ZERO,
        }
    }
}

impl ChatView<'_> {
    pub(super) fn shared_visualiser(&mut self, ui: &mut Ui) {
        let dm = self.sess.active_conversation();
        let Some(partner) = dm.partner.clone() else {
            return;
        };
        let id = self.modals.widget_id(("shared_visualiser", &dm.key));
        if dm.sharing.is_none() && !ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false)) {
            return;
        }
        let me = self.sess.own_character.clone();
        let names = [me.as_str(), partner.as_str()];
        let session = dm.sharing.as_ref().map(|s| s.session_id());
        let mut panel = ui
            .data(|d| d.get_temp::<Panel>(id))
            .filter(|p| p.session == session)
            .unwrap_or_else(|| {
                Panel::new(
                    session,
                    crate::chat::feed::media_allowed(
                        self.sess,
                        self.general,
                        &self.sess.characters_read(),
                    ),
                )
            });
        for (i, name) in names.iter().enumerate() {
            let gender = self
                .sess
                .with_character(name, |c| c.effective_gender())
                .unwrap_or(fchat_protocol::Gender::None);
            let person = &mut panel.people[i];
            if let Some(cm) = person.refresh(name, gender, self.profiles, self.mappings) {
                if !panel.edited[i] && session.is_none() {
                    panel.initial[i] = cm;
                }
            }
            let height = dm
                .sharing
                .as_ref()
                .map_or(panel.initial[i], |s| s.initial_heights()[i]);
            if person.data.height_cm != Some(height) {
                std::sync::Arc::make_mut(&mut person.data).height_cm = Some(height);
            }
        }
        let due = self.sess.visualiser_due(&dm.key);
        let slot = &mut self.sess.active_conversation_mut().sharing;
        let mut keep = true;
        if let Some(s) = slot
            .as_mut()
            .filter(|s| s.phase() == Phase::Active && !s.collapsed)
        {
            let floating = panel.floating;
            let render = |ui: &mut Ui| {
                panel.active(ui, s, names, self.images, self.general, self.palette, due);
            };
            if floating {
                let mut open = true;
                egui::Window::new(format!("Visualiser · {partner}"))
                    .id(id.with("pip"))
                    .open(&mut open)
                    .collapsible(false)
                    .resizable(true)
                    .default_size([560., 340.])
                    .min_size([300., 100.])
                    .default_pos(ui.next_widget_position() + egui::vec2(16., 12.))
                    .show(ui.ctx(), render);
                if !open {
                    panel.floating = false;
                    panel.controls_open = false;
                }
            } else {
                ui.push_id(id, render);
            }
        } else {
            let available = (ui.available_height() - 180.).max(100.);
            ui.push_id(id, |ui| {
                egui::Frame::new()
                    .fill(self.palette.panel_bg)
                    .inner_margin(6.)
                    .corner_radius(5.)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::vertical()
                            .max_height(available)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                panel.content(ui, slot, names, self.palette, &mut keep);
                            });
                        if let Some(s) = slot.as_mut() {
                            preview(ui, s, &me, &partner, due);
                        }
                    });
            });
        }
        if !keep {
            *slot = None;
        }
        ui.data_mut(|d| {
            d.insert_temp(id, keep && slot.is_none());
            if keep {
                d.insert_temp(id, panel);
            } else {
                d.remove::<Panel>(id);
            }
        });
    }
}

impl Panel {
    fn content(
        &mut self,
        ui: &mut Ui,
        slot: &mut Option<Box<Sharing>>,
        names: [&str; 2],
        palette: &crate::theme::ThemePalette,
        keep: &mut bool,
    ) {
        if slot
            .as_ref()
            .is_none_or(|s| s.phase() == Phase::Offered && !s.collapsed && s.paused.is_none())
        {
            self.invitation(ui, slot, names, palette, keep);
            return;
        }
        let Some(s) = slot.as_mut() else { return };
        ui.horizontal_wrapped(|ui| {
            ui.strong("Shared Visualization");
            ui.label(match s.phase() {
                Phase::Offered => "Invitation",
                Phase::Waiting => "Awaiting acceptance",
                Phase::Inviting => "Invitation queued",
                Phase::Joining => "Acceptance queued",
                Phase::Active if s.paused.is_some() => "Paused",
                Phase::Active => "Active",
                Phase::Ending => "Ending",
            });
            if ui
                .small_button(if s.collapsed { "Show" } else { "Hide" })
                .clicked()
            {
                s.collapsed = !s.collapsed;
            }
            if matches!(s.phase(), Phase::Active | Phase::Waiting)
                && ui.small_button("End sharing").clicked()
            {
                if s.paused.is_some() {
                    *keep = false;
                } else {
                    s.end();
                }
            }
        });
        if let Some(reason) = s.paused {
            ui.horizontal_wrapped(|ui| {
                ui.label(reason);
                if ui.button("Resume").clicked() {
                    s.paused = None;
                }
                if ui.button("Stop locally").clicked() {
                    *keep = false;
                }
            });
        }
        if !s.collapsed
            && matches!(s.phase(), Phase::Inviting | Phase::Joining | Phase::Ending)
            && ui.button("Cancel pending send").clicked()
        {
            *keep = false;
        }
    }
    fn image_toggle(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.pictures, "Use profile images")
            .on_hover_text("Load both profiles’ Visualiser images for this comparison.");
    }
}

fn preview(ui: &mut Ui, s: &mut Sharing, me: &str, partner: &str, due: Option<Instant>) {
    if let Some(action) = s.preview(partner) {
        let remaining = due
            .or(s.due())
            .unwrap()
            .saturating_duration_since(Instant::now())
            .as_secs_f32();
        ui.horizontal_wrapped(|ui| {
            if s.phase() == Phase::Active && ui.small_button("Undo").clicked() {
                s.undo();
            }
            if s.paused.is_some() {
                ui.label("Paused");
            } else if remaining > 0. {
                ui.label(format!("Sending in {remaining:.1}s"));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(80));
            } else {
                ui.label("Queued");
            }
            ui.label(egui::RichText::new(format!("{me} {action}")).italics());
        });
    }
}

#[cfg(test)]
mod tests;
