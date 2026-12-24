use super::*;
use fchat_core::{Conversation, GlobalAdCoordinator, SharedServerState};
use fchat_storage::{ChatLayoutMode, LogStore, SettingsStore, ThemeKind};

// Exercise the real group renderers with no server or media downloads. Each
// distinct eicon request records which messages had their content rendered.
#[test]
fn warm_feed_only_requests_nearby_eicons_in_both_layouts() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.clone());
    let mut sess = ChatSession::new(
        String::new(),
        String::new(),
        "Alice".into(),
        String::new(),
        LogStore::new(&dir),
        SettingsStore::new(&dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    let mut conv = Conversation::private("Bob");
    for i in 1..=500 {
        conv.push_message(ChatMessage::new(
            i,
            LogMessageType::Message,
            "Bob",
            format!("[b]Message {i}[/b] [eicon]icon{i}[/eicon]"),
            false,
        ));
    }
    sess.selected_key = conv.key.clone();
    sess.private_convs.push(conv);
    let mut cache = FeedCache::default();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    for layout_mode in [ChatLayoutMode::Modern, ChatLayoutMode::Classic] {
        let settings = GeneralSettings {
            layout_mode,
            message_grouping: false,
            show_avatars: false,
            ..Default::default()
        };
        cache.begin_view(&sess.own_character, &sess.selected_key, &settings);
        let mut frame = |width| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(width, 640.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                images.poll(ctx);
                egui::CentralPanel::default().show(ctx, |ui| {
                    show(
                        ui,
                        &mut cache,
                        &sess,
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
                });
            });
            images.memory_stats().pending_fetches
        };
        for width in [800., 400.] {
            frame(width);
            let visits = frame(width);
            eprintln!("{layout_mode:?} width {width}: {visits} pending eicons");
            assert!((1..30).contains(&visits));
        }
    }
}
