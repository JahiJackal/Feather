//! Presence belongs to the character, independent of the cached image or message.
use super::status::{short_status, status_color};
use crate::{
    chat::{NAVY, PANEL},
    media::Media,
    rich::{bold, SKY},
};
use egui::{Rect, Ui, Vec2};
use fchat_core::{ChatSession, ConnectionStatus};
use fchat_protocol::Status;

pub(crate) fn presence(chat: &ChatSession, name: &str) -> Status {
    if name.eq_ignore_ascii_case(&chat.own_character) {
        if chat.status == ConnectionStatus::Connected {
            chat.own_status
        } else {
            Status::Offline
        }
    } else {
        chat.with_character(name, |c| c.status).unwrap_or_default()
    }
}

pub(super) fn header(ui: &Ui, media: &mut Media, rect: Rect, chat: &ChatSession, name: &str) {
    let radius = rect.width() * 0.5;
    if !media.paint(ui, name, rect, radius.round() as u8) {
        ui.painter().circle_filled(rect.center(), radius, PANEL);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            name.chars().next().unwrap_or('?'),
            bold(15.0),
            SKY,
        );
    }
    dot(ui, rect, presence(chat, name));
}

pub(crate) fn badge(status: Status) -> (&'static str, egui::Color32) {
    (short_status(status), status_color(status))
}

pub(crate) fn dot(ui: &Ui, rect: Rect, status: Status) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let radius = (rect.width().min(rect.height()) * 0.125).clamp(3.0, 6.0);
    let center = rect.right_bottom() - Vec2::splat(radius + 1.0);
    ui.painter().circle_filled(center, radius + 1.5, NAVY);
    ui.painter()
        .circle_filled(center, radius, status_color(status));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        input::Prompt,
        live::{Live, Screen},
    };
    use egui::{Color32, Context, FullOutput, Pos2};
    use fchat_core::{ChatMessage, Conversation};
    use fchat_storage::LogMessageType;

    fn frame(ctx: &Context, live: &mut Live) -> FullOutput {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(380., 780.))),
                ..Default::default()
            },
            |ctx| {
                live.show(ctx);
            },
        )
    }

    fn dots(out: &FullOutput, radius: f32) -> Vec<Color32> {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Circle(circle) if circle.radius == radius => Some(circle.fill),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn cached_senders_and_pm_header_follow_presence_without_new_messages() {
        let dir = tempfile::tempdir().unwrap();
        let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
        live.finish(Prompt::Private, "SBob");
        {
            let mut session = live.session.lock().unwrap();
            session.chat.status = ConnectionStatus::Connected;
            session.chat.own_status = Status::Away;
            let conv = session.chat.active_conversation_mut();
            for (id, name) in [(1, "Bob"), (2, "Alice"), (3, "")] {
                conv.push_message(ChatMessage::new(
                    id,
                    LogMessageType::Message,
                    name,
                    "Hi",
                    id == 2,
                ));
            }
        }
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        for status in [Status::Online, Status::Dnd, Status::Offline] {
            live.session
                .lock()
                .unwrap()
                .chat
                .with_character_mut("bob", |bob| bob.set_presence(status, String::new()));
            let out = frame(&ctx, &mut live);
            assert_eq!(dots(&out, 4.25), [status_color(status)]);
            assert_eq!(
                dots(&out, 4.75),
                [status_color(status), status_color(Status::Away)]
            );
        }
    }

    #[test]
    fn initials_have_a_lower_right_dot_but_channel_icons_do_not() {
        let dir = tempfile::tempdir().unwrap();
        let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
        live.finish(Prompt::Private, "SBob");
        live.screen = Screen::Chats;
        {
            let mut session = live.session.lock().unwrap();
            session
                .chat
                .with_character_mut("Bob", |bob| bob.status = Status::Busy);
            session.chat.channel_convs.push(Conversation::channel(
                "Test",
                "Test",
                Default::default(),
            ));
        }
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let out = frame(&ctx, &mut live);
        let circles: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Circle(c) => Some(c),
                _ => None,
            })
            .collect();
        let badges: Vec<_> = circles
            .windows(3)
            .filter(|trio| trio[0].radius == 20. && trio[1].fill == NAVY && trio[2].radius == 5.)
            .collect();
        assert_eq!(badges.len(), 1);
        let [portrait, border, dot] = badges[0] else {
            unreachable!()
        };
        assert_eq!(dot.fill, status_color(Status::Busy));
        assert_eq!(border.center, dot.center);
        assert_eq!(dot.center - portrait.center, Vec2::splat(14.));
    }
}
