use super::{ChannelMode, ServerCommand, TestHarness};
use fchat_protocol::{ChaEntry, OrsEntry};

#[test]
fn both_lists_order_by_population_then_display_name_on_each_update() {
    let mut h = TestHarness::new("Reader");
    for (count, expected) in [(1, ["alpha", "Beta", "A"]), (10, ["A", "alpha", "Beta"])] {
        let entries = [("A", count), ("Beta", 5), ("alpha", 5)];
        h.session.handle_server_command(
            ServerCommand::Cha {
                channels: entries
                    .iter()
                    .map(|&(name, characters)| ChaEntry {
                        name: name.into(),
                        characters,
                        mode: ChannelMode::Both,
                    })
                    .collect(),
            },
            &h.general,
            true,
        );
        h.session.handle_server_command(
            ServerCommand::Ors {
                channels: entries
                    .iter()
                    .enumerate()
                    .map(|(i, &(title, characters))| OrsEntry {
                        name: format!("room-{i}"),
                        title: title.into(),
                        characters,
                    })
                    .collect(),
            },
            &h.general,
            true,
        );
        assert_eq!(
            h.session
                .official_channels
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(
            h.session
                .open_rooms
                .iter()
                .map(|c| c.title.as_str())
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn missing_channel_is_removed_from_saved_auto_joins() {
    let mut h = TestHarness::new("Reader");
    h.session.char_settings.pinned_channels = vec!["Room".into(), "Room Two".into()];
    h.session
        .char_settings
        .channel_groups
        .push(fchat_storage::ChannelGroup {
            id: "g".into(),
            name: "Favorites".into(),
            collapsed: false,
            channels: vec!["ROOM TWO".into(), "Other".into()],
        });
    h.session.save_char_settings();
    h.session.was_connected = false;
    h.session.handle_server_command(
        ServerCommand::Nln {
            identity: "Reader".into(),
            gender: super::Gender::Female,
            status: super::Status::Online,
        },
        &h.general,
        true,
    );
    h.session.tick(&h.general, true);
    assert_eq!(h.session.pending_join.as_deref(), Some("Room"));
    let delayed = || std::time::Instant::now() - std::time::Duration::from_millis(500);
    h.session.last_join_sent = Some(delayed());
    h.session.tick(&h.general, true);
    assert_eq!(h.session.pending_join.as_deref(), Some("Room"));
    h.join_channel("room", "Room");
    h.session.tick(&h.general, true);
    assert_eq!(h.session.pending_join.as_deref(), Some("Room Two"));
    h.session
        .handle_server_command(missing_channel(), &h.general, true);

    let saved = h.session.settings_store.load_character("Reader");
    assert_eq!(saved.pinned_channels, ["Room"]);
    assert_eq!(saved.channel_groups[0].channels, ["Other"]);
    assert_eq!(
        h.session.char_settings.pinned_channels,
        saved.pinned_channels
    );
    assert!(h.session.active_conversation().error_text.is_some());
    h.session.last_join_sent = Some(delayed());
    h.session.tick(&h.general, true);
    assert_eq!(h.session.pending_join.as_deref(), Some("Other"));
}

fn missing_channel() -> ServerCommand {
    ServerCommand::Err {
        number: 26,
        message: "Could not locate the requested channel.".into(),
    }
}

#[test]
fn unrelated_errors_and_stale_replies_keep_pins() {
    let mut h = TestHarness::new("Reader");
    h.session.char_settings.pinned_channels = vec!["Room".into()];
    for outcome in ["error", "success", "timeout", "disconnect"] {
        h.session.send_protocol(super::ClientCommand::Jch {
            channel: "Room".into(),
        });
        match outcome {
            "error" => h.session.handle_server_command(
                ServerCommand::Err {
                    number: 1,
                    message: "Temporary failure".into(),
                },
                &h.general,
                true,
            ),
            "success" => {
                h.join_channel("Room", "Room");
            }
            "timeout" => {
                h.session.last_join_sent =
                    Some(std::time::Instant::now() - std::time::Duration::from_secs(11));
                h.session.tick(&h.general, true);
            }
            _ => h.session.disconnect(),
        }
        h.session
            .handle_server_command(missing_channel(), &h.general, true);
        assert_eq!(
            h.session.char_settings.pinned_channels,
            ["Room"],
            "{outcome}"
        );
    }
}
