use super::TestHarness;

#[test]
fn migrated_chat_drafts_survive_opening_the_conversation() {
    let mut h = TestHarness::new("Owner");
    h.session.char_settings.imported_drafts = [
        ("other".to_string(), "private".to_string()),
        ("#other".to_string(), "room".to_string()),
    ]
    .into();
    h.session.reload_drafts();
    h.session.ensure_private_conversation("Other");
    h.join_channel("Other", "Other");
    assert_eq!(h.session.private_convs[0].entered_chat, "private");
    assert_eq!(h.session.channel_convs[0].entered_chat, "room");
    assert!(h.session.char_settings.imported_drafts.is_empty());
    assert!(h.drain_sent().is_empty());
}
