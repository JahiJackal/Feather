//! Touch navigation scoped to the selected conversation of one character.
mod members;
mod preferences;
#[cfg(test)]
mod tests;

use super::{widgets, Live};
use crate::{
    bbcode_doc::{parse_document, render_document, DocAction, DocRenderCtx},
    chat::{MUTED, PANEL},
    input::{Field, Prompt},
    rich::SKY,
};
use egui::{vec2, Color32, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder};
use fchat_core::{ChatSession, ConversationKind};
use fchat_protocol::Channel;
use fchat_storage::GeneralSettings;
use std::collections::HashSet;

#[derive(Default, PartialEq, Copy, Clone)]
pub(super) enum Panel {
    #[default]
    Chat,
    About,
    Settings,
    Highlights {
        users: bool,
    },
}

#[derive(Default)]
pub(super) struct Tools {
    key: String,
    pub(super) panel: Panel,
    drawer: members::Drawer,
    pub(super) viewer: Option<super::profile::viewer::ImageViewer>,
    highlights: String,
    description: String,
    nodes: Vec<fchat_bbcode::BBCodeNode>,
    revealed: HashSet<String>,
}

impl Tools {
    pub(super) fn chat_visible(&self) -> bool {
        self.panel == Panel::Chat && !self.drawer.visible() && self.viewer.is_none()
    }
}

fn channel(chat: &ChatSession) -> Option<&Channel> {
    let id = chat.active_conversation().channel_id.as_ref()?;
    chat.channels.get(&id.to_lowercase())
}

pub(super) fn gear_button(ui: &mut Ui, rect: Rect) -> bool {
    let response = ui.interact(rect, ui.id().with("conversation-settings"), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 12, PANEL);
    let center = rect.center();
    let teeth = (0..32)
        .map(|i| {
            let radius = if matches!(i % 4, 1 | 2) { 11.5 } else { 8.5 };
            center + egui::Vec2::angled(i as f32 * std::f32::consts::TAU / 32.) * radius
        })
        .collect();
    p.add(egui::Shape::closed_line(teeth, Stroke::new(1.8_f32, SKY)));
    p.circle_stroke(center, 3.5, Stroke::new(1.8_f32, SKY));
    response.on_hover_text("Conversation settings").clicked()
}

impl Live {
    pub(super) fn conversation(
        &mut self,
        ui: &mut Ui,
        chat: &mut ChatSession,
        settings: &GeneralSettings,
    ) -> Option<Field> {
        let conv = chat.active_conversation();
        if self.tools.key != conv.key {
            self.tools = Tools {
                key: conv.key.clone(),
                ..Default::default()
            };
        }
        if let Some(viewer) = &mut self.tools.viewer {
            let (closed, url) = viewer.show(ui, &mut self.media);
            if let Some(url) = url {
                (self.bg.open_url)(&url);
            }
            if closed {
                self.tools.viewer = None;
                ui.ctx().request_repaint();
            }
            return None;
        }
        let is_channel = conv.kind == ConversationKind::Channel;
        match self.tools.panel {
            Panel::About => {
                self.about_channel(ui, chat);
                return None;
            }
            Panel::Settings | Panel::Highlights { .. } => {
                return self.preferences(ui, chat, is_channel)
            }
            Panel::Chat => {}
        }

        let area = ui.max_rect();
        let width = (area.width() * 0.88).min(380.);
        if is_channel {
            self.tools.drawer.update(ui, area, width);
        }
        let offset = self.tools.drawer.fraction * width;
        let mut layout = UiBuilder::new().max_rect(area.translate(vec2(-offset, 0.)));
        let covered = self.tools.drawer.visible();
        if covered {
            layout = layout.disabled();
        }
        let mut feed = ui.new_child(layout);
        feed.shrink_clip_rect(feed.max_rect());
        let field = self.feed(&mut feed, chat, settings);
        if !covered {
            return field;
        }

        // The native EditText lives in a separate window. Detach it while the
        // drawer covers the chat, and only attach search once the slide ends.
        let mut shade = area;
        shade.max.x -= offset;
        ui.painter().rect_filled(
            shade,
            0,
            Color32::from_black_alpha((115. * self.tools.drawer.fraction) as u8),
        );
        if ui
            .interact(shade, ui.id().with("members-shade"), Sense::click())
            .clicked()
        {
            self.tools.drawer.close(ui.ctx());
        }
        let rect = Rect::from_min_size(shade.right_top(), vec2(width, area.height()));
        let mut drawer = ui.new_child(
            UiBuilder::new()
                .id_salt(("members", &self.tools.key))
                .max_rect(rect.shrink2(vec2(9., 0.))),
        );
        drawer.shrink_clip_rect(drawer.max_rect());
        self.members(&mut drawer, chat, settings)
    }

    fn about_channel(&mut self, ui: &mut Ui, chat: &mut ChatSession) {
        let room = channel(chat);
        let name = &chat.active_conversation().name;
        if widgets::title(ui, "Description", name, "Back") {
            self.tools.panel = Panel::Chat;
            ui.ctx().request_repaint();
            return;
        }
        if let Some(room) = room {
            if widgets::tab(ui, &format!("Members ({})", room.members.len()), false) {
                self.tools.panel = Panel::Chat;
                self.tools.drawer.open(ui.ctx());
                return;
            }
        }
        let tools = &mut self.tools;
        let source = room.map_or("", |room| room.description.trim());
        if source != tools.description {
            source.clone_into(&mut tools.description);
            tools.nodes = parse_document(source);
            tools.revealed.clear();
        }
        let action = ScrollArea::vertical()
            .id_salt(("description", &tools.key))
            .min_scrolled_height(1.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(room) = room {
                    if !room.owner.is_empty() {
                        ui.colored_label(MUTED, format!("Owner · {}", room.owner));
                    }
                    if source.is_empty() {
                        ui.colored_label(MUTED, "No description has been set.");
                        return None;
                    }
                    render_document(
                        ui,
                        &tools.nodes,
                        &mut DocRenderCtx {
                            chat,
                            scope: &tools.key,
                            inlines: &Default::default(),
                            revealed: &mut tools.revealed,
                            media: &mut self.media,
                        },
                    )
                } else {
                    ui.colored_label(MUTED, "Channel details are unavailable.");
                    None
                }
            })
            .inner;
        match action {
            Some(DocAction::Link(link)) => self.handle_link(chat, link, ui.ctx()),
            Some(DocAction::OpenImage { url, .. }) => (self.bg.open_url)(&url),
            None => {}
        }
    }
}

impl Tools {
    pub(super) fn back(&mut self, ctx: &egui::Context) -> bool {
        if self.viewer.take().is_some() {
            return true;
        }
        if self.drawer.visible() {
            self.drawer.close(ctx);
            return true;
        }
        self.panel = match self.panel {
            Panel::Chat => return false,
            Panel::Highlights { .. } => Panel::Settings,
            _ => Panel::Chat,
        };
        true
    }
}
