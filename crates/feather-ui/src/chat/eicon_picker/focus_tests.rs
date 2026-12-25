use super::*;
use crate::bbcode::editor::eicon;
use crate::modals::ActiveModal;
use fchat_core::{GlobalAdCoordinator, SharedServerState};
use fchat_storage::{LogStore, SettingsStore, ThemeKind};

#[test]
fn picker_focus_routes_typing_and_arrow_keys_to_the_opening_editor() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let mut images = ImageCache::new(reqwest::Client::new(), rt.handle().clone(), dir.clone());
    let mut session = ChatSession::new(
        String::new(),
        String::new(),
        "Alice".into(),
        String::new(),
        LogStore::new(&dir),
        SettingsStore::new(&dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    session
        .active_conversation_mut()
        .entered_text_mut()
        .push_str("🌙!");
    let mut dialogs = ModalStates::default();
    let mut general = GeneralSettings::default();
    let id = eicon::chat_id(&dialogs, &session.selected_key);
    let mut frame = |dialogs: &mut ModalStates,
                     general: &mut GeneralSettings,
                     session: &mut ChatSession,
                     events| {
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(
                            session.active_conversation_mut().entered_text_mut(),
                        )
                        .id(id),
                    );
                });
                show_eicon_picker(
                    ctx,
                    dialogs,
                    Some(session),
                    general,
                    &palette,
                    &mut images,
                    &Default::default(),
                    false,
                    &mut vec![],
                );
            },
        );
    };
    for source in [
        ActiveModal::None,
        ActiveModal::AdCenter,
        ActiveModal::StatusSwitcher,
    ] {
        dialogs.active = source;
        general.keep_chat_focus_in_eicon_picker = source != ActiveModal::None;
        dialogs.eicon_query.clear();
        eicon::open(&mut dialogs);
        frame(&mut dialogs, &mut general, &mut session, vec![]);
        frame(
            &mut dialogs,
            &mut general,
            &mut session,
            vec![egui::Event::Text("cat".into())],
        );
        assert_eq!(dialogs.eicon_query, "cat");
    }
    dialogs.active = ActiveModal::None;
    general.keep_chat_focus_in_eicon_picker = true;
    eicon::open(&mut dialogs);
    frame(&mut dialogs, &mut general, &mut session, vec![]);
    assert!(ctx.memory(|memory| memory.has_focus(id)));
    frame(
        &mut dialogs,
        &mut general,
        &mut session,
        vec![egui::Event::Key {
            key: egui::Key::ArrowLeft,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    eicon::pick(&ctx, &mut dialogs, Some(&mut session), "cat", false);
    assert_eq!(
        session.active_conversation().entered_text(),
        "🌙[eicon]cat[/eicon]!"
    );
    let _ = std::fs::remove_dir_all(dir);
}
