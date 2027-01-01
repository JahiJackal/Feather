use super::*;

fn reply(id: u64, name: &str) -> WsEvent {
    WsEvent::SocketCommand(
        id,
        ServerCommand::Fks {
            characters: vec![name.into()],
            kinks: vec![],
        },
    )
}

#[test]
fn search_rejection_keeps_last_results_and_reconnect_retires_ownership() {
    let mut h = TestHarness::new("Aster");
    let s = &mut h.session;
    let event = |s: &mut ChatSession, e| s.handle_ws_event(e, &h.general, true);
    event(s, WsEvent::SocketOpened(1));
    assert!(s.start_search(Default::default()));
    assert!(!s.start_search(Default::default()));
    assert!(matches!(h.ctrl_rx.try_recv(), Ok(WsControl::Search(1, _))));
    assert!(h.ctrl_rx.try_recv().is_err());
    event(
        s,
        WsEvent::StatusChanged(ConnectionStatus::Reconnecting {
            attempt: 1,
            wait_secs: 5,
        }),
    );
    assert!(!s.search_in_progress && s.search_error.is_some());
    event(s, WsEvent::SocketOpened(2));
    s.status = ConnectionStatus::Connected;
    assert!(s.start_search(Default::default()));
    event(s, reply(1, "stale"));
    event(
        s,
        WsEvent::SocketCommand(
            1,
            ServerCommand::Err {
                number: 18,
                message: "old".into(),
            },
        ),
    );
    assert!(s.search_in_progress && s.search_results.is_empty());
    event(s, reply(2, "Cedar"));
    event(s, reply(2, "unsolicited"));
    assert_eq!(s.search_results, ["Cedar"]);
    h.ctrl_rx.close();
    assert!(!s.start_search(Default::default()));
    assert_eq!(s.search_results, ["Cedar"]);
    assert!(!s.search_in_progress);
}

#[test]
fn search_errors_and_empty_success_are_distinct() {
    let mut h = TestHarness::new("Birch");
    let s = &mut h.session;
    s.handle_ws_event(WsEvent::SocketOpened(7), &h.general, true);
    for number in [18, 50, 72] {
        assert!(s.start_search(Default::default()));
        s.handle_ws_event(
            WsEvent::SocketCommand(
                7,
                ServerCommand::Err {
                    number,
                    message: "rejected".into(),
                },
            ),
            &h.general,
            true,
        );
        assert_eq!(s.search_error.as_deref(), Some("rejected"));
        assert!(!s.search_in_progress);
    }
    assert!(s.start_search(Default::default()));
    s.handle_ws_event(
        WsEvent::SocketCommand(
            7,
            ServerCommand::Fks {
                characters: vec![],
                kinks: vec![],
            },
        ),
        &h.general,
        true,
    );
    assert!(s.search_results.is_empty() && s.search_error.is_none() && !s.search_in_progress);
    assert!(s.start_search(Default::default()));
    s.handle_ws_event(
        WsEvent::StatusChanged(ConnectionStatus::FatalError("closed".into())),
        &h.general,
        true,
    );
    assert!(!s.search_in_progress && s.search_error.is_some());
}
