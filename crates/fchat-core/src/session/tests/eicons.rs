use super::TestHarness;

#[test]
fn sent_eicons_rank_by_frequency_then_recency_and_survive_reload() {
    let mut h = TestHarness::new("Alice");
    let key = h.join_channel("frontpage", "Frontpage");
    h.session.conversation_mut(&key).unwrap().entered_chat =
        "[eicon]Cat[/eicon][b][eicon]cat[/eicon][/b][eicon]dog[/eicon][eicon]fox[/eicon][noparse][eicon]skip[/eicon][/noparse]".into();
    h.session.send_input(&key, &h.general);
    h.session.conversation_mut(&key).unwrap().entered_chat = "[eicon]queued[/eicon]".into();
    h.session.send_input(&key, &h.general);
    let saved = h.session.settings_store.load_character("Alice");
    assert_eq!(
        saved.eicon_usage,
        [("cat".into(), 2), ("fox".into(), 1), ("dog".into(), 1)]
    );
}
