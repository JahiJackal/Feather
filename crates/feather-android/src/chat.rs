use crate::rich::{bold, paint_body, Body, Link, AMBER, CORAL, SKY, TEXT};
use egui::{vec2, Color32, FontId, Frame, RichText, Sense, Ui};
use fchat_storage::LogMessageType;
use std::collections::VecDeque;

pub(crate) const NAVY: Color32 = Color32::from_rgb(15, 25, 46);
pub(crate) const PANEL: Color32 = Color32::from_rgb(25, 40, 67);
pub(crate) const MUTED: Color32 = Color32::from_rgb(162, 184, 213);
const LILAC: Color32 = Color32::from_rgb(202, 174, 255);
const MINT: Color32 = Color32::from_rgb(115, 224, 192);
const LIMIT: usize = 100;

const HISTORY: &[(&str, &str)] = &[
    ("Pip", "Anyone up for a rooftop picnic tonight?"),
    ("Nova", "Yes! I'll bring the [b]telescope[/b]."),
    (
        "Pip",
        "Perfect. The forecast says [color=cyan]clear skies[/color] after eight.",
    ),
    ("Nova", "Is the little gate on the west side still open?"),
    (
        "Pip",
        "Yep, just go past the [i]very[/i] suspicious garden gnome.",
    ),
    ("Nova", "The one with sunglasses?"),
    ("Pip", "That's our security guard. He works for snacks."),
    ("Nova", "I'll pack an extra sandwich then."),
    (
        "Pip",
        "I found the old star chart too. It's missing a corner but the summer triangle survived.",
    ),
    (
        "Nova",
        "Look for [b]Vega[/b] first. It's the brightest of the three.",
    ),
    ("Pip", "Adding that to my notes. What's the second one?"),
    ("Nova", "[u]Deneb[/u]. And the third is Altair."),
    (
        "Pip",
        "Got it! Blanket, lanterns, star chart. What am I forgetting?",
    ),
    ("Nova", "[i]Possibly[/i] the picnic?"),
    ("Pip", "Right. I'll bring the pizza."),
    ("Nova", "Time for the important question... pineapple?"),
    (
        "Pip",
        "My controversial answer: [spoiler]double pineapple[/spoiler]",
    ),
    (
        "Nova",
        "I knew it. I'll bring [color=yellow]extra cheese[/color].",
    ),
    ("Pip", "See you on the roof! [eicon]wave[/eicon]"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MessageAction {
    None,
    Link(Link),
    Profile(String),
    CopyText(String),
    CopyBbcode(String),
}

pub(crate) struct Message {
    name: String,
    sender: String,
    source: String,
    time: String,
    kind: LogMessageType,
    highlight: bool,
    is_own: bool,
    body: Body,
    revealed: bool,
    actions: bool,
}

impl Message {
    pub(crate) fn new(name: &str, text: &str) -> Self {
        Self {
            name: name.into(),
            sender: String::new(),
            source: text.into(),
            time: String::new(),
            kind: LogMessageType::Message,
            highlight: false,
            is_own: false,
            body: Body::parse(text, false),
            revealed: false,
            actions: false,
        }
    }

    pub(crate) fn live(
        sender: &str,
        label: &str,
        text: &str,
        time: String,
        kind: LogMessageType,
        highlight: bool,
        is_own: bool,
    ) -> Self {
        let body = if kind == LogMessageType::Action {
            Body::parse_action(text, false)
        } else {
            Body::parse(text, false)
        };
        Self {
            name: label.into(),
            sender: sender.into(),
            source: text.into(),
            time,
            kind,
            highlight,
            is_own,
            body,
            revealed: false,
            actions: false,
        }
    }

    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        portrait: Option<(&mut crate::media::Media, &str)>,
    ) -> MessageAction {
        let mut action = MessageAction::None;
        let fill = if self.highlight {
            Color32::from_rgba_unmultiplied(107, 210, 255, 24)
        } else if self.kind == LogMessageType::Ad {
            Color32::from_rgb(20, 34, 58)
        } else if self.kind == LogMessageType::Warn {
            Color32::from_rgba_unmultiplied(255, 122, 138, 22)
        } else {
            Color32::TRANSPARENT
        };
        let frame = if fill != Color32::TRANSPARENT {
            Frame::new()
                .fill(fill)
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(8, 6))
        } else {
            Frame::new()
        };
        let resp = frame.show(ui, |ui| {
            action = self.show_inner(ui, portrait);
        });
        if self.highlight {
            let r = resp.response.rect;
            ui.painter().rect_filled(
                egui::Rect::from_min_max(r.left_top(), egui::pos2(r.left() + 3.0, r.bottom())),
                2,
                SKY,
            );
        }
        ui.add_space(12.0);
        action
    }

    fn show_inner(
        &mut self,
        ui: &mut Ui,
        mut portrait: Option<(&mut crate::media::Media, &str)>,
    ) -> MessageAction {
        let mut action = MessageAction::None;
        let has_profile = !self.sender.is_empty();
        let color = match self.kind {
            LogMessageType::Warn => CORAL,
            LogMessageType::Ad => AMBER,
            LogMessageType::Event => MUTED,
            LogMessageType::Action => LILAC,
            _ => match self.name.as_str() {
                "Pip" => SKY,
                "Nova" => LILAC,
                "You" => MINT,
                _ if self.is_own => MINT,
                _ => SKY,
            },
        };
        ui.horizontal_top(|ui| {
            let sense = if has_profile {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (avatar, avatar_resp) = ui.allocate_exact_size(vec2(38.0, 38.0), sense);
            if !portrait
                .as_mut()
                .is_some_and(|(cache, name)| cache.paint(ui, name, avatar, 19))
            {
                ui.painter()
                    .circle_filled(avatar.center(), 19.0, color.gamma_multiply(0.17));
                ui.painter().text(
                    avatar.center(),
                    egui::Align2::CENTER_CENTER,
                    self.name.chars().next().unwrap_or('?'),
                    bold(17.0),
                    color,
                );
            }
            if has_profile && avatar_resp.clicked() {
                action = MessageAction::Profile(self.sender.clone());
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let name_resp = ui.add(
                        egui::Label::new(RichText::new(&self.name).font(bold(15.0)).color(color))
                            .sense(if has_profile {
                                Sense::click()
                            } else {
                                Sense::hover()
                            }),
                    );
                    if has_profile && name_resp.clicked() {
                        action = MessageAction::Profile(self.sender.clone());
                    }
                    if !self.time.is_empty() {
                        ui.label(
                            RichText::new(&self.time)
                                .font(FontId::proportional(12.0))
                                .color(MUTED),
                        );
                    }
                    if self.highlight {
                        ui.label(RichText::new("Mention").font(bold(11.0)).color(SKY));
                    }
                    if !self.time.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(if self.actions { "×" } else { "···" })
                                            .size(14.0)
                                            .color(MUTED),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                self.actions = !self.actions;
                            }
                        });
                    }
                });

                let offline = portrait.is_none();
                let media = portrait.map(|(cache, _)| cache);
                let (clicked_link, spoiler_toggled) = paint_body(ui, &self.body, media, offline);
                if let Some(link) = clicked_link {
                    action = MessageAction::Link(link);
                } else if spoiler_toggled {
                    self.revealed = !self.revealed;
                    self.body = if self.kind == LogMessageType::Action {
                        Body::parse_action(&self.source, self.revealed)
                    } else {
                        Body::parse(&self.source, self.revealed)
                    };
                    ui.ctx().request_repaint();
                }

                if self.actions {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let chip = |ui: &mut Ui, label: &str| {
                            ui.add_sized(
                                [0.0, 32.0],
                                egui::Button::new(RichText::new(label).size(13.0).color(SKY))
                                    .fill(PANEL)
                                    .corner_radius(8),
                            )
                            .clicked()
                        };
                        if chip(ui, "Copy text") {
                            action = MessageAction::CopyText(
                                fchat_bbcode::strip_bbcode_for_notification(&self.source),
                            );
                            self.actions = false;
                        }
                        if chip(ui, "Copy BBCode") {
                            action = MessageAction::CopyBbcode(self.source.clone());
                            self.actions = false;
                        }
                        if has_profile && chip(ui, "Profile") {
                            action = MessageAction::Profile(self.sender.clone());
                            self.actions = false;
                        }
                    });
                }
            });
        });
        action
    }
}

pub struct Chat {
    messages: VecDeque<Message>,
    pub draft: String,
    jump: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            messages: HISTORY
                .iter()
                .map(|&(name, text)| Message::new(name, text))
                .collect(),
            draft: String::new(),
            jump: true,
        }
    }
}

impl Chat {
    pub fn finish(&mut self, result: &str) {
        if let Some(text) = result.strip_prefix('D') {
            self.draft = text.into();
        } else if let Some(text) = result.strip_prefix('S') {
            if text.trim().is_empty() {
                return;
            }
            if self.messages.len() == LIMIT {
                self.messages.pop_front();
            }
            self.messages.push_back(Message::new("You", text.trim()));
            self.draft.clear();
            self.jump = true;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<crate::input::Field> {
        let margin = ((ctx.screen_rect().width() - 660.0) / 2.0).max(16.0) as i8;
        let bar = Frame::new()
            .fill(PANEL)
            .inner_margin(egui::Margin::symmetric(margin, 14));
        let mut login = false;
        if ctx.screen_rect().height() >= 200. {
            egui::TopBottomPanel::top("room")
                .frame(bar)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("#  Rooftop").font(bold(22.0)).color(TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            login = ui
                                .add_sized(
                                    [102.0, 44.0],
                                    egui::Button::new(
                                        RichText::new("Sign in").size(16.0).color(NAVY),
                                    )
                                    .fill(SKY)
                                    .corner_radius(12),
                                )
                                .clicked();
                        });
                    });
                    ui.label(
                        RichText::new("Feather   /   Offline chat   ·   Session only")
                            .size(14.0)
                            .color(MUTED),
                    );
                });
        }
        let field = egui::TopBottomPanel::bottom("compose")
            .frame(bar)
            .show(ctx, |ui| {
                let choice = if ctx.screen_rect().height() >= 340.0 {
                    crate::eicons::demo(ui, &self.draft)
                } else {
                    None
                };
                let mut field = crate::input::Prompt::Demo(self.draft.clone()).place(ui);
                field.choice = choice;
                field
            })
            .inner;
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(NAVY)
                    .inner_margin(egui::Margin::symmetric(margin, 0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(18.0);
                        for msg in &mut self.messages {
                            msg.show(ui, None);
                        }
                        if std::mem::take(&mut self.jump) {
                            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                        }
                    });
            });
        Some(if login {
            crate::input::Field::login()
        } else {
            field
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancel_preserves_draft_and_send_keeps_latest_messages() {
        let mut chat = Chat::default();
        chat.finish("D你好");
        chat.finish("S  ");
        assert_eq!(chat.draft, "你好");
        assert_eq!(chat.messages.len(), HISTORY.len());
        for n in 0..=LIMIT {
            chat.finish(&format!("S{n}"));
        }
        assert!(chat.draft.is_empty());
        assert_eq!(chat.messages.len(), LIMIT);
        assert_eq!(chat.messages[0].source, "1");
        assert_eq!(chat.messages.back().unwrap().source, LIMIT.to_string());
    }

    #[test]
    fn renders_at_phone_and_tablet_sizes() {
        let ctx = egui::Context::default();
        crate::rich::install_fonts(&ctx);
        let mut chat = Chat::default();
        for size in [vec2(320.0, 640.0), vec2(1100.0, 680.0)] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                assert!(matches!(
                    chat.show(ctx).unwrap().prompt,
                    crate::input::Prompt::Demo(_)
                ));
            });
            assert!(!output.shapes.is_empty());
        }
    }
}
