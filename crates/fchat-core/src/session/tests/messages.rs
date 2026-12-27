use super::*;

#[test]
fn test_incoming_msg_highlights_unread_ignore_and_op_warn() {
    let mut h = TestHarness::new("Alice");
    let key = h.join_channel("frontpage", "Frontpage");
    h.session.selected_key = CONSOLE_KEY.to_string();

    // Make Bob a channel op and Eve ignored.
    h.session.handle_server_command(
        ServerCommand::Col {
            channel: "frontpage".into(),
            oplist: vec!["Owner".into(), "Bob".into()],
        },
        &h.general,
        true,
    );
    h.session.handle_server_command(
        ServerCommand::Ign(IgnPayload::Add("Eve".into())),
        &h.general,
        true,
    );

    // Ignored user's message is dropped.
    h.session.handle_server_command(
        ServerCommand::Msg {
            character: "Eve".into(),
            message: "hey Alice".into(),
            channel: "frontpage".into(),
        },
        &h.general,
        true,
    );
    assert!(h
        .session
        .conversation(&key)
        .unwrap()
        .chat_messages
        .is_empty());

    h.session.console.mark_unread(true);
    let channel = h.session.conversation_mut(&key).unwrap();
    channel.mark_unread(false);
    channel.mark_activity(true, false);
    assert_eq!(h.session.character_tab_alerts(), 0);
    h.session.mark_all_read();

    // Op warning mentioning Alice sets Warn type, highlight, unread mention, and notification.
    h.session.handle_server_command(
        ServerCommand::Msg {
            character: "Bob".into(),
            message: "/warn Please check with Alice".into(),
            channel: "frontpage".into(),
        },
        &h.general,
        true,
    );
    let conv = h.session.conversation(&key).unwrap();
    assert_eq!(conv.chat_messages.len(), 1);
    let msg = &conv.chat_messages[0];
    assert_eq!(msg.msg_type, LogMessageType::Warn);
    assert!(msg.is_highlight);
    assert_eq!(conv.unread, UnreadState::Mention);
    assert_eq!(h.session.character_tab_alerts(), 1);
    assert_eq!(h.session.total_unread_mentions(), 1);
    assert_eq!(h.session.pending_notifications.len(), 1);
}

#[test]
fn test_incoming_pri_opens_pm_notifies_and_notifies_ignored() {
    let mut h = TestHarness::new("Alice");
    h.session.handle_server_command(
        ServerCommand::Ign(IgnPayload::Add("Troll".into())),
        &h.general,
        true,
    );

    // Ignored PM is dropped and sends IgnNotify.
    h.session.handle_server_command(
        ServerCommand::Pri {
            character: "Troll".into(),
            message: "spam".into(),
        },
        &h.general,
        true,
    );
    assert!(h.session.conversation("troll").is_none());
    let sent = h.drain_sent();
    assert!(matches!(&sent[0], ClientCommand::IgnNotify { character } if character == "Troll"));

    // Normal PM opens conversation, marks mention unread, and pushes notification.
    h.session.handle_server_command(
        ServerCommand::Pri {
            character: "Bob".into(),
            message: "/me waves".into(),
        },
        &h.general,
        true,
    );
    let conv = h.session.conversation("bob").unwrap();
    assert_eq!(conv.visible_messages().len(), 1);
    assert_eq!(conv.visible_messages()[0].msg_type, LogMessageType::Action);
    assert_eq!(conv.visible_messages()[0].text, "waves");
    assert_eq!(conv.unread, UnreadState::Mention);
    assert_eq!(conv.typing_status, TypingStatus::Clear);
    assert_eq!(h.session.character_tab_alerts(), 1);
    h.session.select_conversation("bob");
    assert_eq!(h.session.character_tab_alerts(), 0);
    assert_eq!(h.session.pending_notifications.len(), 1);
}
