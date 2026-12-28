use super::*;
use fchat_core::{GlobalAdCoordinator, SharedServerState};
use fchat_storage::{ChatLayoutMode, LogRecord, LogStore, SettingsStore, ThemeKind};

#[test]
fn prepending_preserves_the_viewport_in_both_layouts() {
    for layout_mode in [ChatLayoutMode::Classic, ChatLayoutMode::Modern] {
        let ctx = egui::Context::default();
        crate::fonts::apply_fonts(&ctx, None).unwrap();
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.clone());
        let store = LogStore::new(&dir);
        let rows = vec![
            LogRecord {
                time: chrono::Utc::now(),
                msg_type: LogMessageType::Message,
                sender: "Bob".into(),
                text: "same sender across the page boundary".into(),
            };
            200
        ];
        store.write_records("Alice", "bob", "Bob", &rows).unwrap();
        let mut sess = ChatSession::new(
            String::new(),
            String::new(),
            "Alice".into(),
            String::new(),
            store,
            SettingsStore::new(&dir),
            GlobalAdCoordinator::new(),
            SharedServerState::new(),
        );
        sess.ensure_private_conversation("Bob");
        sess.select_conversation("bob");
        let settings = GeneralSettings {
            layout_mode,
            message_grouping: true,
            show_avatars: false,
            ..Default::default()
        };
        let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
        let mut cache = FeedCache::default();
        cache.begin_view("Alice", "bob", &settings);
        let mut frame = |sess: &mut ChatSession, mut scroll: bool| {
            let mut offset = 0.;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(800., 640.),
                )),
                events: vec![egui::Event::PointerMoved(egui::pos2(100., 100.))],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                if std::mem::take(&mut scroll) {
                    ctx.input_mut(|i| i.smooth_scroll_delta.y = 100000.);
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    let id = ui.make_persistent_id(egui::Id::new("msg_scroll:Alice:bob"));
                    let action = show(
                        ui,
                        &mut cache,
                        sess,
                        &settings,
                        &palette,
                        &mut images,
                        500.,
                        "",
                        false,
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut HashSet::new(),
                        &mut vec![],
                    );
                    if matches!(action, HistoryAction::Load) {
                        sess.load_older_messages();
                    }
                    offset = egui::scroll_area::State::load(ctx, id).unwrap().offset.y;
                });
            });
            offset
        };
        frame(&mut sess, false);
        let initial = frame(&mut sess, false);
        assert!(initial > 500.);
        assert_eq!(sess.active_conversation().visible_messages().len(), 100);
        assert_eq!(frame(&mut sess, true), 0.);
        assert_eq!(sess.active_conversation().visible_messages().len(), 200);
        let anchored = frame(&mut sess, false);
        assert!(
            anchored > initial && anchored < initial + 650.,
            "{layout_mode:?}: {initial} -> {anchored}"
        );
        assert_eq!(frame(&mut sess, false), anchored);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
