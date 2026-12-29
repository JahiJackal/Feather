use super::{ChannelMode, TestHarness};
use fchat_storage::sync_pins::{PinsSnapshot, SyncUpdate};

#[test]
fn sync_updates_open_conversations_and_respects_server_modes() {
    let mut h = TestHarness::new("Alice");
    let first = h.join_channel("First", "First");
    let second = h.join_channel("Second", "Second");
    let session = &mut h.session;
    session.ensure_private_conversation("Bob");
    session.channels.get_mut("first").unwrap().mode = ChannelMode::Chat;
    session
        .channel_convs
        .iter_mut()
        .find(|c| c.key == first)
        .unwrap()
        .view_mode = ChannelMode::Chat;
    let mut after = PinsSnapshot::default();
    let pins = after.characters.entry("alice".into()).or_default();
    pins.private_order = vec!["carol".into(), "bob".into()];
    pins.pinned_private.push("Carol".into());
    pins.channel_order = vec!["second".into(), "first".into()];
    pins.channel_modes.insert(first.clone(), ChannelMode::Ads);
    pins.channel_modes.insert(second.clone(), ChannelMode::Ads);
    session.apply_sync_update(&SyncUpdate {
        before: PinsSnapshot::default(),
        after: after.clone(),
    });
    assert_eq!(session.private_convs[0].key, "carol");
    assert_eq!(session.channel_convs[0].key, second);
    assert_eq!(session.channel_convs[0].view_mode, ChannelMode::Ads);
    assert_eq!(session.channel_convs[1].view_mode, ChannelMode::Chat);

    session.apply_sync_update(&SyncUpdate {
        before: after,
        after: PinsSnapshot::default(),
    });
    assert_eq!(session.channel_convs[0].view_mode, ChannelMode::Both);
    assert_eq!(session.channel_convs[1].view_mode, ChannelMode::Chat);
}
