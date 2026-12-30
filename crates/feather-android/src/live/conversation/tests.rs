use super::*;
use crate::live::Screen;
use egui::{pos2, Context, Event, FullOutput, Pos2};
use fchat_core::{channel_conv_key, ConnectionStatus, Conversation};
use fchat_protocol::{ChannelMember, ChannelMode, ChannelRank};
use fchat_storage::{SettingsStore, TriState};

struct Room {
    live: Live,
    ctx: Context,
    rect: Rect,
    field: Option<Field>,
    dir: tempfile::TempDir,
}

fn label(output: &FullOutput, text: &str) -> Option<Pos2> {
    output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Text(t) if t.galley.text().trim() == text => {
            Some(t.pos + t.galley.size() * 0.5)
        }
        _ => None,
    })
}

impl Room {
    fn new(size: egui::Vec2) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut live = Live::new(dir.path(), "demo".into(), String::new(), "Alice".into());
        let id = "adh-XYZ";
        let mut channel = Channel::new(id, "Tea room");
        channel.description = "[b]Welcome aboard[/b]".into();
        channel.owner = "Zoey".into();
        for (name, rank) in [
            ("Andy", ChannelRank::Member),
            ("Zoey", ChannelRank::Owner),
            ("Max", ChannelRank::Op),
            ("Hidden", ChannelRank::Member),
        ] {
            channel.members.insert(
                name.into(),
                ChannelMember {
                    name: name.into(),
                    rank,
                },
            );
        }
        {
            let mut session = live.session.lock().unwrap();
            session.settings.vanished_users.push("hidden".into());
            let chat = &mut session.chat;
            chat.status = ConnectionStatus::Connected;
            chat.channels.insert(id.to_lowercase(), channel);
            chat.channel_convs
                .push(Conversation::channel(id, "Tea room", ChannelMode::Both));
            chat.channel_convs[0].entered_chat = "my unsent draft".into();
        }
        assert!(live.open_conversation(&channel_conv_key(id)));
        let ctx = Context::default();
        crate::rich::install_fonts(&ctx);
        let mut room = Self {
            live,
            ctx,
            rect: Rect::from_min_size(Pos2::ZERO, size),
            field: None,
            dir,
        };
        room.render(vec![]);
        room
    }

    fn render(&mut self, events: Vec<Event>) -> FullOutput {
        self.ctx.run(
            egui::RawInput {
                screen_rect: Some(self.rect),
                events,
                ..Default::default()
            },
            |ctx| self.field = self.live.show(ctx),
        )
    }

    fn pointer(&mut self, pos: Pos2, pressed: bool) {
        self.render(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
        ]);
    }

    fn tap(&mut self, pos: Pos2) {
        self.pointer(pos, true);
        self.pointer(pos, false);
    }

    fn text(&mut self, text: &str) {
        let pos = label(&self.render(vec![]), text).unwrap_or_else(|| panic!("missing {text}"));
        self.tap(pos);
    }

    fn settle(&mut self) -> FullOutput {
        for _ in 0..15 {
            self.render(vec![]);
        }
        self.render(vec![])
    }

    fn saved(&self) -> fchat_storage::CharacterSettings {
        SettingsStore::new(self.dir.path()).load_character("Alice")
    }
}

#[test]
fn drawer_tracks_horizontal_drags_but_keeps_vertical_scrolling_and_drafts() {
    for size in [vec2(360., 720.), vec2(1024., 760.)] {
        let mut room = Room::new(size);
        let start = pos2(size.x * 0.78, 230.);
        room.pointer(start, true);
        room.render(vec![Event::PointerMoved(start - vec2(5., 60.))]);
        room.pointer(start - vec2(150., 100.), false);
        assert!(room.live.tools.chat_visible());
        room.pointer(start, true);
        room.render(vec![Event::PointerMoved(start - vec2(90., 3.))]);
        assert!((0.1..0.8).contains(&room.live.tools.drawer.fraction));
        assert!(room.field.is_none());
        room.pointer(start - vec2(140., 3.), false);
        let out = room.settle();
        assert_eq!(room.live.tools.drawer.fraction, 1.);
        assert!(label(&out, "Zoey").unwrap().y < label(&out, "Max").unwrap().y);
        assert!(label(&out, "Max").unwrap().y < label(&out, "Andy").unwrap().y);
        assert!(label(&out, "Owner").is_some());
        assert!(label(&out, "Hidden").is_none());
        let prompt = room.field.take().unwrap().prompt;
        assert!(matches!(prompt, Prompt::Members { .. }));
        room.live.finish(prompt, "SAnD");
        let out = room.render(vec![]);
        assert!(label(&out, "Andy").is_some() && label(&out, "Zoey").is_none());
        let start = pos2(size.x - 180., 280.);
        room.pointer(start, true);
        room.pointer(start + vec2(120., 2.), false);
        room.settle();
        assert!(room.live.tools.chat_visible());
        assert_eq!(room.field.unwrap().prompt.fields().2, "my unsent draft");
    }
}

#[test]
fn tapping_a_room_title_uses_the_id_and_renders_live_bbcode() {
    let mut room = Room::new(vec2(380., 780.));
    room.text("Tea room");
    let out = room.render(vec![]);
    assert!(label(&out, "Welcome aboard").is_some());
    assert!(room.field.is_none());
    room.live
        .session
        .lock()
        .unwrap()
        .chat
        .channels
        .get_mut("adh-xyz")
        .unwrap()
        .description
        .clear();
    assert!(label(&room.render(vec![]), "No description has been set.").is_some());
    room.text("Members (4)");
    room.settle();
    room.text("Max");
    assert!(room.live.screen == Screen::Profile);
    assert_eq!(room.live.profile.current, "Max");
    room.render(vec![]);
    room.tap(pos2(36., 36.));
    room.text("Close");
    room.settle();
    assert!(room.live.tools.chat_visible());
}

#[test]
fn cog_saves_per_character_overrides_and_reset_keeps_ads() {
    let mut room = Room::new(vec2(400., 1000.));
    let key = channel_conv_key("adh-XYZ");
    room.live
        .session
        .lock()
        .unwrap()
        .chat
        .char_settings
        .conversation_settings
        .entry(key.clone())
        .or_default()
        .ad_settings
        .ads
        .push("example".into());
    room.tap(pos2(316., 36.));
    room.text("Mute conversation");
    room.text("Never");
    room.text("Highlight words (0)");
    room.render(vec![]);
    let words = room.field.take().unwrap().prompt;
    room.live.finish(words.clone(), "S one, , two ");
    room.text("Highlight users (0)");
    room.render(vec![]);
    let users = room.field.take().unwrap().prompt;
    assert!(!users.same_target(&words));
    room.live.finish(words, "Slate input");
    room.live.finish(users, "SMax, Andy");
    let saved = room.saved();
    let prefs = &saved.conversation_settings[&key];
    assert!(prefs.muted);
    assert_eq!(prefs.notify, TriState::False);
    assert_eq!(prefs.highlight_words, ["one", "two"]);
    assert_eq!(prefs.highlight_users, ["Max", "Andy"]);
    let sync =
        fchat_storage::sync_pins::PinsSnapshot::read(&SettingsStore::new(room.dir.path())).unwrap();
    assert_eq!(
        sync.for_character("Alice").conversation_settings[&key].highlight_words,
        ["one", "two"]
    );
    assert!(SettingsStore::new(room.dir.path())
        .load_character("Nova")
        .conversation_settings
        .is_empty());
    room.text("Reset to defaults");
    let saved = room.saved();
    let prefs = &saved.conversation_settings[&key];
    assert_eq!(prefs.notify, TriState::Default);
    assert!(!prefs.muted && prefs.highlight_users.is_empty() && prefs.highlight_words.is_empty());
    assert_eq!(prefs.ad_settings.ads, ["example"]);
    room.text("Done");
    room.render(vec![]);
    assert_eq!(room.field.unwrap().prompt.fields().2, "my unsent draft");
}

#[test]
fn private_chat_has_its_own_controls_and_no_member_drawer() {
    let mut room = Room::new(vec2(380., 780.));
    room.live.finish(Prompt::Private, "SBob");
    room.render(vec![]);
    room.pointer(pos2(310., 200.), true);
    room.pointer(pos2(80., 200.), false);
    assert!(room.live.tools.chat_visible());
    room.tap(pos2(296., 36.));
    let out = room.render(vec![]);
    assert!(label(&out, "Status and login messages").is_some());
    assert!(label(&out, "Join and leave messages").is_none());
    room.text("Hide");
    assert_eq!(
        room.saved().conversation_settings["bob"].status_messages,
        TriState::False
    );
    room.text("Done");
    room.text("Bob");
    assert!(room.live.screen == Screen::Profile);
}

#[test]
fn dismissed_drawer_and_late_edits_cannot_change_the_next_chat() {
    let mut room = Room::new(vec2(380., 780.));
    room.pointer(pos2(300., 210.), true);
    room.pointer(pos2(175., 210.), false);
    room.settle();
    let search = room.field.take().unwrap().prompt;
    room.tap(pos2(30., 270.));
    room.settle();
    assert!(room.live.tools.chat_visible());
    room.tap(pos2(296., 36.));
    room.text("Highlight words (0)");
    room.render(vec![]);
    let words = room.field.take().unwrap().prompt;
    room.live.finish(search, "Sother");
    room.live.finish(Prompt::Private, "SBob");
    room.live.finish(words, "Slate input");
    room.render(vec![]);
    assert!(room.live.tools.chat_visible());
    assert!(room.saved().conversation_settings.is_empty());
    assert!(matches!(room.field.unwrap().prompt, Prompt::Message {key,..} if key == "bob"));
}
