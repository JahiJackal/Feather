use super::*;
use fchat_core::{GlobalAdCoordinator, SharedServerState};
use fchat_protocol::CharacterProfile;
use fchat_storage::SettingsStore;

fn rendered_labels(output: &egui::FullOutput) -> Vec<String> {
    output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

fn new_session(dir: &std::path::Path, own: &str) -> ChatSession {
    ChatSession::new(
        String::new(),
        String::new(),
        own.into(),
        String::new(),
        LogStore::new(dir),
        SettingsStore::new(dir),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    )
}

fn render_profile_viewer(
    sess: &mut ChatSession,
    profiles: &crate::profile::cache::ProfileCache,
    target: &str,
) -> Vec<String> {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::ProfileViewer;
    dialogs.profile_target = target.into();
    let mut general = Default::default();
    let mut revealed = HashSet::new();
    let mut actions = Vec::new();
    let mut frame = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960., 640.),
                )),
                predicted_dt: 0.2,
                ..Default::default()
            },
            |ctx| {
                crate::profile::viewer::show(
                    ctx,
                    &mut dialogs,
                    Some(sess),
                    &mut general,
                    &palette,
                    &mut images,
                    profiles,
                    &HashSet::new(),
                    None,
                    &mut revealed,
                    &mut actions,
                );
            },
        )
    };
    frame();
    rendered_labels(&frame())
}

fn render_user_menu(
    sess: &mut ChatSession,
    profiles: &crate::profile::cache::ProfileCache,
    target: &str,
) -> Vec<String> {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );
    let mut dialogs = ModalStates::default();
    dialogs.active = ActiveModal::UserMenu;
    dialogs.user_menu_target = target.into();
    let mut general = Default::default();
    let mut revealed = HashSet::new();
    let mut actions = Vec::new();
    let mut frame = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(960., 640.),
                )),
                predicted_dt: 0.2,
                ..Default::default()
            },
            |ctx| {
                user_menu::show_user_menu(
                    ctx,
                    &mut dialogs,
                    sess,
                    &mut general,
                    &palette,
                    &mut images,
                    profiles,
                    &mut revealed,
                    &mut actions,
                );
            },
        )
    };
    frame();
    rendered_labels(&frame())
}

#[test]
fn profile_viewer_hides_bookmark_button_for_unbookmarkable_and_self_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let mut sess = new_session(dir.path(), "Viewer");
    let mut profiles = crate::profile::cache::ProfileCache::default();
    profiles.insert(CharacterProfile {
        id: 1,
        name: "Alice".into(),
        prevent_bookmarks: false,
        ..Default::default()
    });
    profiles.insert(CharacterProfile {
        id: 2,
        name: "PrivateChar".into(),
        prevent_bookmarks: true,
        ..Default::default()
    });
    profiles.insert(CharacterProfile {
        id: 3,
        name: "StaleChar".into(),
        prevent_bookmarks: true,
        ..Default::default()
    });
    profiles.insert(CharacterProfile {
        id: 4,
        name: "OwnAlt".into(),
        is_self: true,
        ..Default::default()
    });
    sess.with_character_mut("StaleChar", |c| c.is_bookmarked = true);

    let normal = render_profile_viewer(&mut sess, &profiles, "Alice");
    assert!(normal.iter().any(|t| t == "☆ Bookmark"));
    assert!(normal.iter().any(|t| t == "+ Friend"));

    let blocked = render_profile_viewer(&mut sess, &profiles, "PrivateChar");
    assert!(!blocked.iter().any(|t| t.contains("Bookmark")));
    assert!(!blocked.iter().any(|t| t.contains("Unbookmark")));
    assert!(blocked.iter().any(|t| t == "+ Friend"));

    // Existing bookmarks can still be removed even if the character later enabled prevent_bookmarks.
    let stale = render_profile_viewer(&mut sess, &profiles, "StaleChar");
    assert!(stale.iter().any(|t| t == "★ Unbookmark"));

    let own = render_profile_viewer(&mut sess, &profiles, "OwnAlt");
    assert!(!own.iter().any(|t| t.contains("Bookmark")));
    assert!(!own.iter().any(|t| t.contains("Friend")));
}

#[test]
fn user_menu_hides_add_bookmark_when_cached_profile_prevents_bookmarks() {
    let dir = tempfile::tempdir().unwrap();
    let mut sess = new_session(dir.path(), "Viewer");
    let mut profiles = crate::profile::cache::ProfileCache::default();
    profiles.insert(CharacterProfile {
        id: 2,
        name: "PrivateChar".into(),
        prevent_bookmarks: true,
        ..Default::default()
    });
    profiles.insert(CharacterProfile {
        id: 3,
        name: "StaleChar".into(),
        prevent_bookmarks: true,
        ..Default::default()
    });
    sess.with_character_mut("StaleChar", |c| c.is_bookmarked = true);

    // Uncached characters still show Add Bookmark until F-List reports otherwise.
    let uncached = render_user_menu(&mut sess, &profiles, "Stranger");
    assert!(uncached.iter().any(|t| t == "☆ Add Bookmark"));

    let blocked = render_user_menu(&mut sess, &profiles, "PrivateChar");
    assert!(!blocked.iter().any(|t| t.contains("Bookmark")));

    let stale = render_user_menu(&mut sess, &profiles, "StaleChar");
    assert!(stale.iter().any(|t| t == "★ Remove Bookmark"));

    let own = render_user_menu(&mut sess, &profiles, "Viewer");
    assert!(!own.iter().any(|t| t.contains("Bookmark")));
}
