use super::Player;
use egui::{Slider, Ui};

fn time(value: f64) -> String {
    let seconds = value.max(0.) as u64;
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

impl Player {
    pub fn toggle(&mut self, ctx: &egui::Context) {
        if self.ended {
            self.paused = false;
            self.decode(ctx, 0., None);
        } else {
            self.set_paused(!self.paused);
        }
    }

    pub fn controls(&mut self, ui: &mut Ui) {
        if let Some(message) = &self.error {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ui.visuals().warn_fg_color, message);
            });
            return;
        }
        if self.texture.is_none() {
            ui.horizontal(|ui| {
                ui.spinner();
                let bytes = self.downloaded.load(std::sync::atomic::Ordering::Relaxed);
                if bytes == 0 {
                    ui.label("Loading full video…");
                } else {
                    ui.label(format!(
                        "Loading full video… {:.1} MiB downloaded",
                        bytes as f64 / 1048576.
                    ));
                }
            });
            return;
        }
        let position = self.start + self.clock();
        let mut cursor = self.scrubbing.unwrap_or(position);
        if let Some(duration) = self.duration {
            cursor = cursor.min(duration);
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = ui.available_width();
                let response = ui.add(
                    Slider::new(&mut cursor, 0.0..=duration)
                        .show_value(false)
                        .smart_aim(false),
                );
                if response.changed() {
                    self.scrubbing = Some(cursor);
                }
                if !response.dragged() {
                    if let Some(target) = self.scrubbing.take() {
                        let at_end = self.ended;
                        self.decode(ui.ctx(), target.min((duration - 0.1).max(0.)), None);
                        if at_end {
                            self.paused = false;
                        }
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.ended {
                    "Replay"
                } else if self.paused {
                    "Play"
                } else {
                    "Pause"
                })
                .clicked()
            {
                self.toggle(ui.ctx());
            }
            if ui.button("Restart").clicked() {
                self.paused = false;
                self.decode(ui.ctx(), 0., None);
            }
            let label = match self.duration {
                Some(total) => format!("{} / {}", time(cursor.min(total)), time(total)),
                None => time(cursor),
            };
            ui.monospace(label);
            if let Some(audio) = &self.audio {
                ui.separator();
                if audio.failed() {
                    ui.label("Audio unavailable");
                } else {
                    if ui
                        .button(if self.muted { "Unmute" } else { "Mute" })
                        .clicked()
                    {
                        self.muted = !self.muted;
                        if !self.muted && self.volume == 0. {
                            self.volume = 0.7;
                        }
                    }
                    ui.spacing_mut().slider_width = 86.;
                    if ui
                        .add(Slider::new(&mut self.volume, 0.0..=1.0).show_value(false))
                        .on_hover_text("Volume")
                        .changed()
                    {
                        self.muted = self.volume == 0.;
                    }
                    audio.update(self.mix());
                }
            }
        });
    }
}
