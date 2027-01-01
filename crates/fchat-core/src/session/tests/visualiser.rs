use super::*;
use crate::shared_visualiser::{Edit, Phase, Sharing, WINDOW};
use fchat_protocol::shared_visualiser::Packet;

fn receive(h: &mut TestHarness, name: &str, message: String) {
    h.session.handle_server_command(
        ServerCommand::Pri {
            character: name.into(),
            message,
        },
        &h.general,
        true,
    );
}

fn state(h: &mut TestHarness) -> &mut Sharing {
    h.session.private_convs[0].sharing.as_deref_mut().unwrap()
}

fn dispatch(h: &mut TestHarness, now: Instant) -> String {
    assert!(h.session.send_visualiser(&h.general, now));
    let sent = h.drain_sent();
    let [ClientCommand::Pri { recipient, message }] = sent.as_slice() else {
        panic!("{sent:?}")
    };
    assert_eq!(recipient, &h.session.private_convs[0].name);
    message.clone()
}

fn pair(both: bool) -> (TestHarness, TestHarness) {
    pair_with_logging(both, false)
}

fn pair_with_logging(both: bool, log: bool) -> (TestHarness, TestHarness) {
    let mut alice = TestHarness::new("Alice");
    let mut bob = TestHarness::new("Bob");
    alice.general.log_messages = log;
    bob.general.log_messages = log;
    alice.session.ensure_private_conversation("Bob");
    alice.session.private_convs[0].sharing = Sharing::invite([170., 185.], both).map(Box::new);
    let invite = dispatch(&mut alice, Instant::now());
    receive(&mut bob, "Alice", invite);
    assert_eq!(state(&mut bob).phase(), Phase::Offered);
    assert!(!bob
        .session
        .send_visualiser(&bob.general, Instant::now() + WINDOW));
    state(&mut bob).accept();
    let accept = dispatch(&mut bob, Instant::now());
    receive(&mut alice, "Bob", accept);
    assert_eq!(state(&mut alice).phase(), Phase::Active);
    assert_eq!(state(&mut bob).heights(), [185., 170.]);
    (alice, bob)
}

#[test]
fn batches_from_first_click_and_keeps_composer_independent() {
    let (mut a, mut b) = pair(true);
    let dm = &mut a.session.private_convs[0];
    dm.entered_chat = "unfinished 🪶".into();
    dm.last_sent = "manual".into();
    let now = Instant::now();
    let s = state(&mut a);
    s.edit(0, Edit::Multiply(2.), now);
    s.edit(0, Edit::Multiply(2.), now + Duration::from_secs(4));
    for _ in 0..3 {
        s.edit(1, Edit::Add(100.), now + Duration::from_millis(4999));
    }
    let action = "quadrupled in size and made Bob grow by 3 m.";
    assert_eq!(s.preview("Bob").unwrap(), action);
    assert!(!a
        .session
        .send_visualiser(&a.general, now + Duration::from_millis(4999)));
    let msg = dispatch(&mut a, now + WINDOW);
    assert!(msg.starts_with(&format!("/me {action}[i=fcv1://")));
    let dm = &a.session.private_convs[0];
    assert_eq!(dm.entered_chat, "unfinished 🪶");
    assert_eq!(dm.last_sent, "manual");
    assert_eq!(dm.visible_messages().back().unwrap().text, action);
    receive(&mut b, "Alice", msg);
    assert_eq!(state(&mut b).heights(), [485., 680.]);
    assert_eq!(
        b.session.private_convs[0]
            .visible_messages()
            .back()
            .unwrap()
            .text,
        action
    );
    assert!(b
        .session
        .pending_notifications
        .iter()
        .all(|n| !n.body.contains("fcv1")));
    assert!(!b.session.send_visualiser(&b.general, now + WINDOW * 2));
    state(&mut a).end();
    assert!(!a
        .session
        .send_visualiser(&a.general, now + WINDOW * 2 - Duration::from_millis(1)));
    receive(&mut b, "Alice", dispatch(&mut a, now + WINDOW * 2));
    assert!(b.session.private_convs[0].sharing.is_none());
}

#[test]
fn arithmetic_cancellation_reset_and_undo() {
    let (mut a, _) = pair(true);
    let now = Instant::now();
    let s = state(&mut a);
    for (edit, count, text) in [
        (Edit::Multiply(2.), 2, "quadrupled in size."),
        (Edit::Multiply(0.5), 2, "shrank to a quarter of their size."),
        (Edit::Add(100.), 3, "grew by 3 m."),
        (Edit::Percent(10.), 2, "grew by 21%."),
        (Edit::Set(250.), 1, "grew from 1.7 m to 2.5 m."),
    ] {
        for _ in 0..count {
            s.edit(0, edit, now);
        }
        assert_eq!(s.preview("Bob").unwrap(), text);
        s.undo();
        assert!(s.due().is_none());
    }
    s.edit(0, Edit::Multiply(2.), now);
    s.edit(0, Edit::Multiply(0.5), now);
    assert!(s.due().is_none());
    s.edit(0, Edit::Multiply(2.), now);
    s.edit(0, Edit::Add(100.), now);
    assert_eq!(s.preview("Bob").unwrap(), "grew from 1.7 m to 4.4 m.");
    dispatch(&mut a, now + WINDOW);
    state(&mut a).edit(0, Edit::Reset, now + WINDOW);
    assert_eq!(state(&mut a).heights(), [170., 185.]);
}

#[test]
fn simultaneous_edits_converge_and_pending_edits_rebase() {
    let (mut a, mut b) = pair(true);
    let now = Instant::now();
    state(&mut a).edit(0, Edit::Multiply(2.), now);
    state(&mut b).edit(1, Edit::Add(100.), now);
    state(&mut b).edit(0, Edit::Add(30.), now);
    let ma = dispatch(&mut a, now + WINDOW);
    let mb = dispatch(&mut b, now + WINDOW);
    receive(&mut a, "Bob", mb);
    receive(&mut b, "Alice", ma.clone());
    assert_eq!(state(&mut a).heights(), [340., 215.]);
    assert_eq!(state(&mut b).heights(), [215., 340.]);
    state(&mut b).edit(1, Edit::Add(100.), now + WINDOW);
    state(&mut a).edit(0, Edit::Multiply(2.), now + WINDOW);
    receive(&mut b, "Alice", dispatch(&mut a, now + WINDOW * 2));
    receive(&mut b, "Alice", ma);
    assert_eq!(state(&mut b).heights(), [215., 780.]);
    receive(&mut a, "Bob", dispatch(&mut b, now + WINDOW * 2));
    assert_eq!(state(&mut a).heights(), [780., 215.]);
}

#[test]
fn permissions_and_session_identity_are_enforced_on_receive() {
    let mut h = TestHarness::new("Bob");
    receive(
        &mut h,
        "Alice",
        Packet::Invite(14, [170., 185.], false).encode("invited Bob."),
    );
    state(&mut h).accept();
    dispatch(&mut h, Instant::now());
    state(&mut h).edit(1, Edit::Multiply(2.), Instant::now());
    assert!(state(&mut h).due().is_none());
    for id in [13, 14] {
        receive(
            &mut h,
            "Alice",
            Packet::Update(id, [Some((1, 200.)), Some((1, 300.))], None).encode("changed size."),
        );
        assert_eq!(
            state(&mut h).heights(),
            [185., if id == 13 { 170. } else { 200. }]
        );
    }
}

#[test]
fn throttle_failures_and_disconnect_never_replay_a_draft() {
    let (mut a, _) = pair(true);
    let now = Instant::now();
    state(&mut a).edit(0, Edit::Multiply(2.), now);
    a.session.private_convs[0].entered_chat = "manual".into();
    a.session.send_input("bob", &a.general);
    assert!(!a.session.send_visualiser(&a.general, now + WINDOW));
    a.session.last_post_at = None;
    assert!(a.session.process_pending_sends(&a.general));
    assert!(
        matches!(a.drain_sent().as_slice(),[ClientCommand::Pri{message,..}] if message=="manual")
    );
    a.session.vars.priv_max = 2;
    assert!(a.session.send_visualiser(&a.general, now + WINDOW));
    assert!(state(&mut a).paused.is_some());
    assert!(a.drain_sent().is_empty());
    state(&mut a).paused = None;
    a.session.disconnect();
    assert!(state(&mut a).paused.is_some());
    assert!(!a.session.send_visualiser(&a.general, now + WINDOW * 4));
}

fn from_history(h: &TestHarness, partner: &str) -> TestHarness {
    let mut fresh = TestHarness::new(&h.session.own_character);
    fresh
        .session
        .set_log_store(LogStore::new(h.dir.join("logs")));
    fresh.session.ensure_private_conversation(partner);
    fresh
}

#[test]
fn visualiser_replays_both_sides_across_pages_without_sending() {
    let (mut a, mut b) = pair_with_logging(true, true);
    let now = Instant::now();
    let id = state(&mut a).session_id();
    state(&mut a).edit(0, Edit::Multiply(2.), now);
    receive(&mut b, "Alice", dispatch(&mut a, now + WINDOW));
    for _ in 0..110 {
        receive(&mut a, "Bob", "ordinary chat".into());
    }
    state(&mut b).edit(0, Edit::Add(10.), now);
    receive(&mut a, "Bob", dispatch(&mut b, now + WINDOW));
    receive(
        &mut a,
        "Bob",
        Packet::End(id.wrapping_add(1)).encode("unrelated."),
    );
    let mut restored = from_history(&a, "Bob");
    assert_eq!(state(&mut restored).session_id(), id);
    assert_eq!(state(&mut restored).initial_heights(), [170., 185.]);
    assert_eq!(state(&mut restored).heights(), [340., 195.]);
    assert_eq!(
        state(&mut from_history(&b, "Alice")).heights(),
        [195., 340.]
    );
    assert!(!restored
        .session
        .send_visualiser(&restored.general, now + WINDOW * 3));
    assert!(restored.drain_sent().is_empty());
    restored.session.selected_key = "bob".into();
    assert!(restored.session.load_older_messages());
    assert!(restored
        .session
        .active_conversation()
        .visible_messages()
        .iter()
        .all(|m| !m.text.contains("fcv1")));
    state(&mut restored).edit(0, Edit::Reset, now);
    let sent = dispatch(&mut restored, now + WINDOW);
    assert_eq!(
        Packet::extract(&sent).unwrap().1,
        Packet::Update(id, [Some((2, 170.)), None], None)
    );
    state(&mut a).end();
    receive(&mut b, "Alice", dispatch(&mut a, now + WINDOW * 2));
    assert!(from_history(&a, "Bob").session.private_convs[0]
        .sharing
        .is_none());
    assert!(from_history(&b, "Alice").session.private_convs[0]
        .sharing
        .is_none());
}

#[test]
fn visualiser_cutoff_uses_last_change_even_with_older_invitation() {
    let (mut a, _) = pair_with_logging(false, true);
    state(&mut a).edit(0, Edit::Add(10.), Instant::now());
    dispatch(&mut a, Instant::now() + WINDOW);
    receive(&mut a, "Bob", "recent chat".into());
    let logs = &a.session.log_store;
    let mut page = logs.backlog_page("Alice", "bob", None, 100).unwrap();
    let now = chrono::Utc::now();
    for (_, r) in &mut page.records[..2] {
        r.time = now - chrono::Duration::hours(20);
    }
    page.records[2].1.time = now - chrono::Duration::hours(12);
    let recover = |at| Sharing::recover(logs, "Alice", "bob", &page, at);
    let current = recover(now.timestamp()).unwrap();
    assert!(!current.both());
    assert_eq!(current.heights(), [180., 185.]);
    assert!(recover(now.timestamp() + 1).is_none());
    page.records[1].1.sender = "Alice".into();
    assert!(Sharing::recover(logs, "Alice", "bob", &page, now.timestamp()).is_none());
}

#[test]
fn visualiser_close_without_logging_preserves_only_committed_sizes() {
    let (mut a, _) = pair(false);
    state(&mut a).edit(0, Edit::Add(100.), Instant::now());
    dispatch(&mut a, Instant::now() + WINDOW);
    state(&mut a).edit(0, Edit::Multiply(2.), Instant::now());
    a.session.close_conversation("bob");
    a.session.ensure_private_conversation("Bob");
    assert_eq!(state(&mut a).heights(), [270., 185.]);
    assert!(state(&mut a).due().is_none());
    assert!(from_history(&a, "Bob").session.private_convs[0]
        .sharing
        .is_none());
    state(&mut a).end();
    a.session.close_conversation("bob");
    a.session.ensure_private_conversation("Bob");
    assert!(a.session.private_convs[0].sharing.is_none());
}

#[test]
fn reference_is_shared_without_resize_permission_and_recovers_with_history() {
    let (mut a, mut b) = pair_with_logging(false, true);
    let now = Instant::now();
    let id = state(&mut a).session_id();
    assert_eq!(state(&mut a).reference(), None);
    state(&mut a).set_reference(Some(3), now);
    state(&mut a).set_reference(Some(0), now + Duration::from_secs(2));
    assert_eq!(state(&mut a).due(), Some(now + WINDOW));
    let add = dispatch(&mut a, now + WINDOW);
    assert_eq!(
        Packet::extract(&add),
        Some((
            "/me added a reference object.",
            Packet::Update(id, [None; 2], Some((1, Some(0))))
        ))
    );
    receive(&mut b, "Alice", add.clone());
    assert_eq!(state(&mut b).reference(), Some(0));
    assert_eq!(state(&mut b).heights(), [185., 170.]);
    state(&mut b).set_reference(Some(18), now + WINDOW);
    state(&mut b).edit(0, Edit::Multiply(2.), now + WINDOW);
    let change = dispatch(&mut b, now + WINDOW * 2);
    assert_eq!(
        Packet::extract(&change).unwrap().1,
        Packet::Update(id, [Some((1, 370.)), None], Some((2, Some(18))))
    );
    receive(&mut a, "Bob", change);
    receive(&mut b, "Alice", add);
    assert_eq!(state(&mut b).reference(), Some(18));
    assert_eq!(state(&mut a).heights(), [170., 370.]);
    assert_eq!(state(&mut from_history(&a, "Bob")).reference(), Some(18));
    assert_eq!(state(&mut from_history(&b, "Alice")).reference(), Some(18));
    state(&mut a).set_reference(None, now + WINDOW * 2);
    receive(&mut b, "Alice", dispatch(&mut a, now + WINDOW * 3));
    assert_eq!(state(&mut b).reference(), None);
    assert_eq!(state(&mut from_history(&b, "Alice")).reference(), None);
}

#[test]
fn competing_reference_changes_converge_and_undo_keeps_latest_received_choice() {
    let (mut a, mut b) = pair(true);
    let now = Instant::now();
    state(&mut a).set_reference(Some(2), now);
    state(&mut a).set_reference(None, now);
    assert!(state(&mut a).due().is_none());
    state(&mut a).set_reference(Some(3), now);
    state(&mut b).set_reference(Some(1), now);
    let first = dispatch(&mut a, now + WINDOW);
    let second = dispatch(&mut b, now + WINDOW);
    receive(&mut a, "Bob", second);
    receive(&mut b, "Alice", first);
    assert_eq!(state(&mut a).reference(), state(&mut b).reference());
    state(&mut a).set_reference(None, now + WINDOW);
    state(&mut b).set_reference(Some(8), now + WINDOW);
    receive(&mut a, "Bob", dispatch(&mut b, now + WINDOW * 2));
    assert_eq!(state(&mut a).reference(), None);
    state(&mut a).undo();
    assert_eq!(state(&mut a).reference(), Some(8));
    assert!(state(&mut a).due().is_none());
}
