use crate::{
    chat::{MUTED, NAVY, PANEL},
    live::widgets,
    media::Media,
    rich::{bold, SKY, TEXT},
};
use egui::{vec2, Align2, Color32, Rect, RichText, Sense, Stroke, Ui};
use fchat_storage::SettingsStore;

pub(crate) const MAX_CHARACTERS: usize = 5;

pub enum Action {
    Cancel,
    Sync,
    Filter(crate::input::Field),
    Connect(String),
}

pub struct Chooser {
    store: SettingsStore,
    names: Vec<String>,
    default: Option<String>,
    pinned: Vec<String>,
    selected: Option<String>,
    filter: String,
    failed: bool,
    pub media: Media,
}

impl Chooser {
    pub fn new(
        store: SettingsStore,
        names: Vec<String>,
        default: Option<String>,
        media: Media,
    ) -> Self {
        let pinned = store.load_general().pinned_characters;
        let selected = default.clone().filter(|n| names.contains(n));
        Self {
            store,
            names,
            default,
            pinned,
            selected,
            filter: String::new(),
            failed: false,
            media,
        }
    }

    pub fn reload_pins(&mut self) {
        self.pinned = self.store.load_general().pinned_characters;
    }

    pub fn filter(&mut self, query: &str) {
        self.filter = query.trim().into();
        if self
            .selected
            .as_ref()
            .is_some_and(|s| !s.to_lowercase().contains(&self.filter.to_lowercase()))
        {
            self.selected = None;
        }
    }

    fn toggle(&mut self, name: &str) {
        let result = self.store.edit_general(|settings| {
            let pins = &mut settings.pinned_characters;
            if pins.iter().any(|n| n == name) {
                pins.retain(|n| n != name);
            } else {
                pins.push(name.to_owned());
            }
        });
        self.failed = result.is_err();
        if let Ok(settings) = result {
            self.pinned = settings.pinned_characters;
        }
    }

    fn ordered(&self) -> Vec<&String> {
        let filter = self.filter.to_lowercase();
        let mut names: Vec<_> = self
            .names
            .iter()
            .filter(|n| n.to_lowercase().contains(&filter))
            .collect();
        // Match desktop char_select ordering, independent of server response order.
        names.sort_by_cached_key(|n| {
            (
                self.default.as_ref() != Some(*n),
                !self.pinned.contains(n),
                n.to_lowercase(),
            )
        });
        names
    }

    pub fn show(&mut self, ui: &mut Ui, account: &str) -> Action {
        self.show_with_connected(ui, account, &[])
    }

    pub fn show_with_connected(
        &mut self,
        ui: &mut Ui,
        account: &str,
        connected: &[(String, fchat_protocol::Status)],
    ) -> Action {
        let compact = ui.available_height() < 400.0;
        if widgets::title(
            ui,
            "Characters",
            &format!("{account}   ·   {} characters", self.names.len()),
            if connected.is_empty() {
                "Sign out"
            } else {
                "Back"
            },
        ) {
            return Action::Cancel;
        }
        let mut action =
            Action::Filter(crate::input::Prompt::Characters(self.filter.clone()).place(ui));
        if self.failed {
            ui.colored_label(SKY, "Could not save the pin.");
        }
        let full = connected.len() >= MAX_CHARACTERS;
        if full {
            ui.colored_label(
                SKY,
                format!(
                    "{MAX_CHARACTERS} characters open. Disconnect one in Settings to add another."
                ),
            );
        }
        let mut area = ui.available_rect_before_wrap();
        let footer_height = 52.;
        area.min.y = (area.max.y - footer_height).max(area.min.y);
        let mut footer = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let selected = self.selected.clone();
        footer.horizontal(|ui| {
            if ui
                .add_sized(
                    [60., 48.],
                    egui::Button::new(RichText::new("Sync").color(SKY).font(bold(15.)))
                        .fill(PANEL)
                        .corner_radius(14),
                )
                .clicked()
            {
                action = Action::Sync;
            }
            if let Some(name) = &selected {
                let label = if self.pinned.contains(name) {
                    "Unpin"
                } else {
                    "Pin"
                };
                if ui
                    .add_sized(
                        [72.0, 48.0],
                        egui::Button::new(RichText::new(label).color(SKY).font(bold(15.0)))
                            .fill(PANEL)
                            .corner_radius(14),
                    )
                    .clicked()
                {
                    self.toggle(name);
                }
                let is_open = connected.iter().any(|(c, _)| c.eq_ignore_ascii_case(name));
                if full && !is_open {
                    ui.colored_label(MUTED, "Limit reached");
                } else if ui
                    .add_sized(
                        [ui.available_width(), 48.0],
                        egui::Button::new(
                            RichText::new(if is_open {
                                format!("Switch to {name}")
                            } else {
                                format!("Connect as {name}")
                            })
                            .color(NAVY)
                            .font(bold(16.0)),
                        )
                        .fill(SKY)
                        .corner_radius(14)
                        .truncate(),
                    )
                    .clicked()
                {
                    action = Action::Connect(name.clone());
                }
            } else {
                ui.colored_label(MUTED, "Select a character to connect.");
            }
        });

        let mut grid = ui.available_rect_before_wrap();
        grid.max.y = area.min.y - 8.0;
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(grid));
        ui.shrink_clip_rect(grid);
        let gap = 9.0;
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        let cols = (((grid.width() + gap) / 116.0).floor() as usize).max(1);
        let width = ((grid.width() + gap) / cols as f32 - gap).max(1.0);
        let height = if compact { 103.0 } else { 138.0 };
        let names: Vec<_> = self.ordered().into_iter().cloned().collect();
        if names.is_empty() {
            ui.colored_label(MUTED, "No matching characters.");
        }
        egui::ScrollArea::vertical()
            .id_salt(("characters", &self.filter))
            .min_scrolled_height(1.0)
            .show_rows(&mut ui, height, names.len().div_ceil(cols), |ui, rows| {
                for row in rows {
                    ui.horizontal(|ui| {
                        for name in names.iter().skip(row * cols).take(cols) {
                            let (rect, resp) =
                                ui.allocate_exact_size(vec2(width, height), Sense::click());
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let selected = self.selected.as_ref() == Some(name);
                            let default = self.default.as_ref() == Some(name);
                            let pinned = self.pinned.contains(name);
                            let open = connected.iter().find(|(c, _)| c.eq_ignore_ascii_case(name));
                            let bg = if selected {
                                Color32::from_rgb(30, 67, 99)
                            } else {
                                PANEL
                            };
                            let stroke = if selected {
                                Stroke::new(2.0_f32, SKY)
                            } else {
                                Stroke::NONE
                            };
                            ui.painter()
                                .rect(rect, 15, bg, stroke, egui::StrokeKind::Inside);
                            let side = if compact { 48.0 } else { 78.0 };
                            let portrait = Rect::from_center_size(
                                rect.center_top() + vec2(0.0, side * 0.5 + 10.0),
                                vec2(side, side),
                            );
                            if !self.media.paint(ui, name, portrait, 12) {
                                ui.painter().rect_filled(portrait, 12, NAVY);
                                ui.painter().text(
                                    portrait.center(),
                                    Align2::CENTER_CENTER,
                                    name.chars().next().unwrap_or('?'),
                                    bold(26.0),
                                    SKY,
                                );
                            }
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                name.clone(),
                                bold(14.0),
                                TEXT,
                            );
                            job.wrap.max_width = width - 10.0;
                            let badge = if let Some((_, status)) = open {
                                crate::live::avatar::dot(ui, portrait, *status);
                                Some(crate::live::avatar::badge(*status))
                            } else if default {
                                Some(("Default", SKY))
                            } else if pinned {
                                Some(("Pinned", SKY))
                            } else {
                                None
                            };
                            job.wrap.max_rows = if badge.is_some() { 1 } else { 2 };
                            job.wrap.break_anywhere = true;
                            let galley = ui.fonts(|f| f.layout_job(job));
                            let pos = egui::pos2(
                                rect.center().x - galley.size().x * 0.5,
                                portrait.bottom() + 4.0,
                            );
                            ui.painter().galley(pos, galley, TEXT);
                            if let Some((label, color)) = badge {
                                ui.painter().text(
                                    rect.center_bottom() - vec2(0.0, 12.0),
                                    Align2::CENTER_CENTER,
                                    label,
                                    bold(12.0),
                                    color,
                                );
                            }
                            if resp.clicked() {
                                self.selected = Some(name.clone());
                            }
                            if resp.double_clicked() && (!full || open.is_some()) {
                                action = Action::Connect(name.clone());
                            }
                        }
                    });
                }
            });
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(dir: &std::path::Path) -> Chooser {
        Chooser::new(
            SettingsStore::new(dir),
            ["Alpha", "bravo", "Delta", "Zebra"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            Some("Zebra".into()),
            Media::default(),
        )
    }

    #[test]
    fn default_then_pinned_then_alphabetical_and_filter_hides_selection() {
        let dir = tempfile::tempdir().unwrap();
        let mut chooser = sample(dir.path());
        assert_eq!(chooser.selected.as_deref(), Some("Zebra"));
        chooser.toggle("Delta");
        let mut restored = sample(dir.path());
        assert_eq!(restored.ordered(), ["Zebra", "Delta", "Alpha", "bravo"]);
        restored.filter("  ALP ");
        assert_eq!(restored.ordered(), ["Alpha"]);
        assert!(restored.selected.is_none());
        restored.toggle("Delta");
        assert_eq!(
            sample(dir.path()).ordered(),
            ["Zebra", "Alpha", "bravo", "Delta"]
        );
    }

    #[test]
    fn portrait_grid_and_connect_stay_visible_across_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        crate::rich::install_fonts(&ctx);
        let mut chooser = sample(dir.path());
        for size in [vec2(320.0, 640.0), vec2(780.0, 360.0), vec2(900.0, 1250.0)] {
            let rect = crate::insets::safe_rect(
                Rect::from_min_size(egui::Pos2::ZERO, size),
                (135 << 32) | 96,
                3.0,
            );
            let input = egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                crate::client::page(ctx, |ui| {
                    chooser.show(ui, "Test account");
                })
            });
            for label in ["Zebra", "Connect as Zebra", "Pin", "Filter characters"] {
                assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t)
                    if t.galley.text()==label && rect.intersect(shape.clip_rect).contains(t.pos+t.galley.size()/2.0))),
                    "missing {label} at {size:?}");
            }
        }
    }

    #[test]
    fn full_grid_blocks_new_character_and_allows_switch_by_double_tap() {
        use fchat_protocol::Status;
        let dir = tempfile::tempdir().unwrap();
        let mut chooser = sample(dir.path());
        let connected =
            ["ALPHA", "B", "C", "D", "E"].map(|name| (name.to_owned(), Status::Offline));
        let ctx = egui::Context::default();
        crate::rich::install_fonts(&ctx);
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>| {
            time += if events.is_empty() { 1.0 } else { 0.02 };
            let mut action = None;
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    crate::client::page(ctx, |ui| {
                        action = Some(chooser.show_with_connected(ui, "acct", &connected));
                    });
                },
            );
            let labels: std::collections::HashMap<_, _> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => {
                        Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                    }
                    _ => None,
                })
                .collect();
            (action.unwrap(), labels)
        };
        let (_, labels) = frame(vec![]);
        assert!(labels.contains_key("Limit reached"));
        assert!(!labels.contains_key("Connect as Zebra"));
        for name in ["Zebra", "Alpha"] {
            frame(vec![]);
            let pos = labels[name];
            for click in 1..=2 {
                for pressed in [true, false] {
                    let (action, _) = frame(vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ]);
                    if name == "Alpha" && click == 2 && !pressed {
                        assert!(matches!(action, Action::Connect(n) if n == "Alpha"));
                    } else {
                        assert!(matches!(action, Action::Filter(_)));
                    }
                }
            }
        }
        assert!(frame(vec![]).1.contains_key("Switch to Alpha"));
    }
}
