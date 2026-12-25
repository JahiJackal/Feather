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
