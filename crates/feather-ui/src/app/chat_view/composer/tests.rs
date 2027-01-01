use super::*;
use crate::app::chat_view::ChatView;
use crate::app::tabs::ChatUi;
use crate::bbcode::editor::completion::test_session;
use crate::chat::feed::FeedCache;
use crate::media::ImageCache;
use crate::modals::ModalStates;
use crate::profile::cache::ProfileCache;
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::text::{CCursor, CCursorRange};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, TextEdit};
use fchat_storage::GeneralSettings;
use std::collections::HashMap;
use tempfile::TempDir;

#[test]
fn ad_eicon_warning_tracks_the_active_draft_and_counts_repeated_eicons() {
    let mut conv = Conversation::channel("room", "Room", ChannelMode::Both);
    conv.is_sending_ads = true;
    conv.entered_ad = "[eicon]wave[/eicon]".repeat(5);
    conv.entered_ad
        .push_str("[noparse][eicon]wave[/eicon][/noparse][icon]Bob[/icon]");
    assert_eq!(excess_ad_eicons(&conv), None);
    let before = conv.entered_ad.len();
    conv.entered_ad.push_str("[b][EICON]wave[/EICON][/b]");
    assert_eq!(excess_ad_eicons(&conv), Some(6));
    conv.entered_chat = conv.entered_ad.clone();
    conv.is_sending_ads = false;
    assert_eq!(excess_ad_eicons(&conv), None);
    conv.is_sending_ads = true;
    conv.entered_ad.truncate(before);
    assert_eq!(excess_ad_eicons(&conv), None);
}

struct ComposerHarness {
    _dir: TempDir,
    rt: tokio::runtime::Runtime,
    ctx: Context,
    sess: fchat_core::ChatSession,
    general: Preferences,
    palette: ThemePalette,
    images: ImageCache,
    chat_ui: ChatUi,
    modals: ModalStates,
    profiles: ProfileCache,
    memos: HashMap<String, (u64, String)>,
    feed_cache: FeedCache,
    conv_key: String,
}

impl ComposerHarness {
    fn new(enter_send: bool) -> Self {
        let dir = TempDir::new().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let images = ImageCache::new(
            reqwest::Client::new(),
            rt.handle().clone(),
            dir.path().to_owned(),
        );
        let mut sess = test_session(dir.path());
        let conv_key = sess.ensure_private_conversation("Bob");
        sess.select_conversation(&conv_key);
        let settings = GeneralSettings {
            enter_send,
            ..Default::default()
        };
        let ctx = Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let palette = ThemePalette::for_settings(&settings);
        Self {
            _dir: dir,
            rt,
            ctx,
            sess,
            general: Preferences::new(settings),
            palette,
            images,
            chat_ui: ChatUi::default(),
            modals: ModalStates::default(),
            profiles: ProfileCache::default(),
            memos: HashMap::new(),
            feed_cache: FeedCache::default(),
            conv_key,
        }
    }

    fn text_edit_id(&self) -> egui::Id {
        eicon::chat_id(&self.modals, &self.conv_key)
    }

    fn set_draft_and_focus(&mut self, text: &str, cursor_char_idx: usize) {
        let conv = self.sess.active_conversation_mut();
        conv.entered_text_mut().clear();
        conv.entered_text_mut().push_str(text);
        conv.error_text = None;
        conv.info_text = None;
        let id = self.text_edit_id();
        let mut state = TextEdit::load_state(&self.ctx, id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(cursor_char_idx))));
        state.store(&self.ctx, id);
        self.ctx.memory_mut(|m| m.request_focus(id));
    }

    fn click(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)], false);
        for pressed in [true, false] {
            self.frame(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                false,
            );
        }
    }

    fn frame(&mut self, events: Vec<Event>, modal_open: bool) -> egui::FullOutput {
        let rt_handle = self.rt.handle().clone();
        self.ctx.run(
            RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut view = ChatView {
                        ctx,
                        sess: &mut self.sess,
                        general: &mut self.general,
                        palette: &self.palette,
                        images: &mut self.images,
                        chat_ui: &mut self.chat_ui,
                        rt_handle: &rt_handle,
                        modals: &mut self.modals,
                        mappings: None,
                        profiles: &self.profiles,
                        memos: &self.memos,
                        feed_cache: &mut self.feed_cache,
                        actions: Vec::new(),
                    };
                    view.shared_visualiser(ui);
                    view.composer(ui, 74.0, 16.0, modal_open);
                });
            },
        )
    }
}

fn enter_event(modifiers: Modifiers) -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn find_text_center(output: &egui::FullOutput, needle: &str) -> Option<Pos2> {
    output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == needle => Some(t.pos + t.galley.size() * 0.5),
        _ => None,
    })
}

#[test]
fn enter_submits_matches_expected_modifiers_for_both_modes() {
    let ctrl_cmd = Modifiers::CTRL | Modifiers::COMMAND;
    let mac_cmd = Modifiers::MAC_CMD | Modifiers::COMMAND;

    // Enter-to-send enabled: Enter, Ctrl+Enter, Cmd+Enter submit; Shift+Enter inserts newline.
    assert!(enter_submits(true, Modifiers::NONE));
    assert!(enter_submits(true, ctrl_cmd));
    assert!(enter_submits(true, mac_cmd));
    assert!(enter_submits(true, Modifiers::CTRL));
    assert!(!enter_submits(true, Modifiers::SHIFT));
    assert!(!enter_submits(true, Modifiers::ALT));
    assert!(!enter_submits(true, Modifiers::SHIFT | ctrl_cmd));

    // Enter-to-send disabled: Shift+Enter, Ctrl+Enter, Cmd+Enter submit; plain Enter inserts newline.
    assert!(!enter_submits(false, Modifiers::NONE));
    assert!(enter_submits(false, Modifiers::SHIFT));
    assert!(enter_submits(false, ctrl_cmd));
    assert!(enter_submits(false, mac_cmd));
    assert!(enter_submits(false, Modifiers::CTRL));
    assert!(!enter_submits(false, Modifiers::ALT));
    assert!(!enter_submits(false, Modifiers::SHIFT | ctrl_cmd));
}

#[test]
fn disabled_enter_send_uses_enter_for_newline_and_shift_or_ctrl_enter_to_send() {
    let mut h = ComposerHarness::new(false);
    // Warm up one frame so the TextEdit exists before injecting key events.
    h.set_draft_and_focus("hello world", 5);
    h.frame(vec![], false);

    // Shift+Enter sends without splitting the draft at the mid-string cursor.
    h.frame(vec![enter_event(Modifiers::SHIFT)], false);
    assert_eq!(
        h.sess.active_conversation().error_text.as_deref(),
        Some("Not connected to F-Chat.")
    );
    assert_eq!(h.sess.active_conversation().entered_text(), "hello world");

    // Ctrl+Enter also sends without modifying the draft.
    h.set_draft_and_focus("hello world", 5);
    h.frame(vec![], false);
    h.frame(
        vec![enter_event(Modifiers::CTRL | Modifiers::COMMAND)],
        false,
    );
    assert_eq!(
        h.sess.active_conversation().error_text.as_deref(),
        Some("Not connected to F-Chat.")
    );
    assert_eq!(h.sess.active_conversation().entered_text(), "hello world");

    // Plain Enter inserts a newline and does NOT send.
    h.set_draft_and_focus("hello world", 5);
    h.frame(vec![], false);
    h.frame(vec![enter_event(Modifiers::NONE)], false);
    assert_eq!(h.sess.active_conversation().error_text, None);
    assert_eq!(h.sess.active_conversation().entered_text(), "hello\n world");
}

#[test]
fn enabled_enter_send_uses_enter_to_send_and_shift_enter_for_newline() {
    let mut h = ComposerHarness::new(true);
    h.set_draft_and_focus("hello world", 5);
    h.frame(vec![], false);

    // Plain Enter sends without inserting a newline at the cursor.
    h.frame(vec![enter_event(Modifiers::NONE)], false);
    assert_eq!(
        h.sess.active_conversation().error_text.as_deref(),
        Some("Not connected to F-Chat.")
    );
    assert_eq!(h.sess.active_conversation().entered_text(), "hello world");

    // Shift+Enter inserts a newline and does NOT send.
    h.set_draft_and_focus("hello world", 5);
    h.frame(vec![], false);
    h.frame(vec![enter_event(Modifiers::SHIFT)], false);
    assert_eq!(h.sess.active_conversation().error_text, None);
    assert_eq!(h.sess.active_conversation().entered_text(), "hello\n world");
}

#[test]
fn modal_open_blocks_keyboard_send_in_both_modes() {
    for (enter_send, modifiers) in [(true, Modifiers::NONE), (false, Modifiers::SHIFT)] {
        let mut h = ComposerHarness::new(enter_send);
        h.set_draft_and_focus("hello", 5);
        h.frame(vec![], false);
        h.frame(vec![enter_event(modifiers)], true);
        assert_eq!(h.sess.active_conversation().error_text, None);
    }
}

#[test]
fn send_button_is_hidden_by_default_and_shown_when_enabled() {
    let mut h = ComposerHarness::new(false);
    h.set_draft_and_focus("hello", 5);
    let out = h.frame(vec![], false);
    assert_eq!(find_text_center(&out, "Send"), None);

    h.general.show_send_button = true;
    let out = h.frame(vec![], false);
    assert!(find_text_center(&out, "Send").is_some());
}

#[test]
fn send_button_sends_draft_and_refocuses_input() {
    let mut h = ComposerHarness::new(false);
    h.general.show_send_button = true;
    h.set_draft_and_focus("/ignorelist", 11);
    let out = h.frame(vec![], false);
    let send_pos = find_text_center(&out, "Send").expect("Send button should be rendered");

    h.click(send_pos);

    assert_eq!(h.sess.active_conversation().entered_text(), "");
    assert_eq!(
        h.sess.active_conversation().info_text.as_deref(),
        Some("Your ignore list is empty.")
    );
    assert!(h.ctx.memory(|m| m.has_focus(h.text_edit_id())));
}

#[test]
fn send_button_is_disabled_when_draft_is_empty() {
    let mut h = ComposerHarness::new(false);
    h.general.show_send_button = true;
    h.set_draft_and_focus("   ", 3);
    let out = h.frame(vec![], false);
    let send_pos = find_text_center(&out, "Send").expect("Send button should be rendered");

    h.click(send_pos);

    assert_eq!(h.sess.active_conversation().error_text, None);
    assert_eq!(h.sess.active_conversation().entered_text(), "   ");
}

#[test]
fn switching_input_views_keeps_the_draft_for_keyboard_and_mouse_submission() {
    let mut h = ComposerHarness::new(false);
    h.general.show_send_button = true;
    h.chat_ui.show_bbcode_toolbar = true;
    let draft = "[b]hello 猫[/b]";
    h.set_draft_and_focus(draft, 5);
    let popup = h.text_edit_id().with("bbcode_view");
    for mode in ["Live BBCode", "Rich Text", "Pure BBCode"] {
        let out = h.frame(vec![], false);
        let send = find_text_center(&out, "Send").unwrap();
        // The 26px eye sits immediately left of Send with a 6px gap.
        h.click(send - Vec2::new(25. + 6. + 13., 0.));
        assert!(h.ctx.memory(|m| m.is_popup_open(popup)));
        let out = h.frame(vec![], false);
        h.click(find_text_center(&out, mode).unwrap());
        assert!(h.ctx.memory(|m| !m.is_popup_open(popup)));
        assert!(h.ctx.memory(|m| m.has_focus(h.text_edit_id())));
        assert_eq!(h.sess.active_conversation().entered_text(), draft);

        // Offline submission exercises the actual send path while retaining the draft.
        for keyboard in [true, false] {
            h.sess.active_conversation_mut().error_text = None;
            if keyboard {
                h.frame(vec![enter_event(Modifiers::SHIFT)], false);
            } else {
                h.click(send);
            }
            let conv = h.sess.active_conversation();
            assert_eq!(
                conv.error_text.as_deref(),
                Some("Not connected to F-Chat."),
                "{mode}"
            );
            assert_eq!(conv.entered_text(), draft, "{mode}");
            assert!(h.ctx.memory(|m| m.has_focus(h.text_edit_id())));
        }
    }
}

#[test]
fn shared_visualiser_setup_requires_confirmation_and_preserves_the_draft() {
    let mut h = ComposerHarness::new(true);
    h.set_draft_and_focus("still typing", 12);
    let id = h.modals.widget_id(("shared_visualiser", &h.conv_key));
    h.ctx.data_mut(|d| d.insert_temp(id, true));
    h.profiles.insert(fchat_protocol::CharacterProfile {
        name: "Bob".into(),
        description: "[i=fpm1://feathersizes=Tall:2m][/i]".into(),
        ..Default::default()
    });
    let out = h.frame(vec![], false);
    assert!(h.sess.active_conversation().sharing.is_none());
    assert!(out.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t) if t.galley.text().contains("automatically send private messages"))));
    h.click(find_text_center(&out, "Enable & invite").unwrap());
    let dm = h.sess.active_conversation();
    assert_eq!(dm.sharing.as_ref().unwrap().heights(), [170., 200.]);
    assert_eq!(dm.entered_chat, "still typing");
}

#[test]
fn picture_in_picture_moves_resizes_and_only_follows_its_dm() {
    use egui::vec2;
    use fchat_protocol::shared_visualiser::Packet;
    use fchat_storage::{LogMessageType, LogRecord, LogStore};

    let mut h = ComposerHarness::new(true);
    let logs = LogStore::new(h._dir.path());
    for (sender, packet) in [
        ("Alice", Packet::Invite(7, [170., 180.], true)),
        ("Bob", Packet::Accept(7)),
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
    h.sess = test_session(h._dir.path());
    h.sess.ensure_private_conversation("Bob");
    h.sess.select_conversation("bob");
    let id = h
        .modals
        .widget_id(("shared_visualiser", &h.conv_key))
        .with("pip");
    let rect = |h: &ComposerHarness| h.ctx.memory(|m| m.area_rect(id).unwrap());
    let drag = |h: &mut ComposerHarness, start, delta: egui::Vec2| {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.frame(vec![Event::PointerMoved(start)], false);
        h.frame(vec![button(start, true)], false);
        h.frame(vec![Event::PointerMoved(start + delta)], false);
        h.frame(vec![], false);
        h.frame(vec![button(start + delta, false)], false);
        h.frame(vec![], false);
    };
    let title = "Visualiser · Bob";
    let out = h.frame(vec![], false);
    h.click(find_text_center(&out, "Picture in Picture").unwrap());
    h.frame(vec![], false);
    let out = h.frame(vec![], false);
    assert!(find_text_center(&out, title).is_some());
    assert!(find_text_center(&out, "Picture in Picture").is_none());
    let first = rect(&h);
    drag(&mut h, first.center_top() + vec2(0., 13.), vec2(90., 60.));
    let moved = rect(&h);
    assert!(
        moved.left() > first.left() + 60. && moved.top() > first.top() + 40.,
        "{first:?} -> {moved:?}"
    );
    drag(&mut h, moved.right_bottom() - vec2(2., 2.), vec2(245., 85.));
    let resized = rect(&h);
    assert!(
        resized.width() > moved.width() + 190. && resized.height() > moved.height() + 60.,
        "{moved:?} -> {resized:?}"
    );
    h.sess.ensure_private_conversation("Carol");
    h.sess.select_conversation("carol");
    let out = h.frame(vec![], false);
    assert!(find_text_center(&out, title).is_none());
    assert!(find_text_center(&out, "Grow").is_none());
    h.sess.select_conversation("bob");
    h.frame(vec![], false);
    let out = h.frame(vec![], false);
    assert_eq!(rect(&h), resized);
    h.click(find_text_center(&out, "Dock").unwrap());
    let out = h.frame(vec![], false);
    assert!(find_text_center(&out, title).is_none());
    assert!(find_text_center(&out, "Picture in Picture").is_some());
    h.click(find_text_center(&out, "Picture in Picture").unwrap());
    h.frame(vec![], false);
    h.frame(vec![], false);
    let window = rect(&h);
    drag(
        &mut h,
        window.right_bottom() - vec2(2., 2.),
        vec2(-420., -265.),
    );
    let small = rect(&h);
    assert!(small.width() < window.width() - 300. && small.height() < window.height() - 200.);
    h.click(small.right_top() + vec2(-16., 16.));
    let out = h.frame(vec![], false);
    assert!(find_text_center(&out, "Picture in Picture").is_some());
    assert!(h
        .sess
        .active_conversation()
        .sharing
        .as_ref()
        .unwrap()
        .due()
        .is_none());
}
