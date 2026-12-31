use super::*;
use egui::{Rect, Shape};
use fchat_core::{Conversation, GlobalAdCoordinator, SharedServerState};
use fchat_storage::{AdEntry, SettingsStore};

fn render(modal: ActiveModal, channel: bool, font_size: f32) -> egui::FullOutput {
    render_with_density(modal, channel, font_size, fchat_storage::UiDensity::Basic)
}

fn render_with_density(
    modal: ActiveModal,
    channel: bool,
    font_size: f32,
    ui_density: fchat_storage::UiDensity,
) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let size = if font_size >= 20. {
        egui::vec2(760., 520.)
    } else {
        egui::vec2(1280., 850.)
    };
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    palette.apply_to_egui_with_density(&ctx, font_size, ui_density);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let logs = LogStore::new(dir.path());
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );
    let mut sess = ChatSession::new(
        String::new(),
        String::new(),
        "Reader".into(),
        String::new(),
        LogStore::new(dir.path()),
        SettingsStore::new(dir.path()),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    for i in 0..12 {
        sess.private_convs
            .push(Conversation::private(format!("User {i}")));
    }
    sess.channel_convs.push(Conversation::channel(
        "room",
        "Room",
        fchat_protocol::ChannelMode::Both,
    ));
    sess.selected_key = if channel {
        sess.channel_convs[0].key.clone()
    } else {
        sess.private_convs[0].key.clone()
    };
    sess.char_settings.ads.push(AdEntry {
        id: "1".into(),
        disabled: false,
        tags: vec!["default".into()],
        content: "[b]Sample[/b]".into(),
    });
    let mut modals = ModalStates::default();
    modals.active = modal;
    modals.settings_tab = crate::settings::SettingsTab::Notifications;
    if modal == ActiveModal::Settings && font_size == 16. {
        modals.settings_search = "updates".into();
    }
    modals.report_text = "Details\n".repeat(30);
    modals.memo_target = "Robin".into();
    modals.backup_tab = 1;
    modals.backup_path_input = "feather-backup.zip".into();
    let memos = HashMap::from([("robin".into(), (1, "Long memo\n".repeat(30)))]);
    let mut general = Preferences::new(Default::default());
    general.font_size = font_size;
    general.ui_density = ui_density;
    let mut frame = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                predicted_dt: 0.5,
                ..Default::default()
            },
            |ctx| {
                render_modals(
                    ctx,
                    &mut modals,
                    Some(&mut sess),
                    &mut general,
                    &palette,
                    &mut images,
                    &Default::default(),
                    &HashSet::new(),
                    &memos,
                    &HashSet::new(),
                    None,
                    &Default::default(),
                    false,
                    &logs,
                    &mut HashSet::new(),
                );
            },
        )
    };
    frame();
    frame()
}

fn control(output: &egui::FullOutput, label: &str) -> (Rect, Rect) {
    let (center, clip) = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Text(t) if t.galley.text() == label => {
                Some((t.pos + t.galley.size() * 0.5, shape.clip_rect))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing text for {label}"));
    output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Rect(r)
                if shape.clip_rect == clip && r.rect.contains(center) && r.rect.height() < 50. =>
            {
                Some((r.rect, shape.clip_rect))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing button for {label}"))
}

#[test]
fn action_rows_and_restore_controls_fit_inside_the_modal() {
    use ActiveModal::*;
    for density in [
        fchat_storage::UiDensity::Basic,
        fchat_storage::UiDensity::Compact,
    ] {
        for size in [14., 16., 20.] {
            for (modal, channel, labels) in [
                (UserMemo, false, &["💾 Save Memo", "Clear", "Cancel"][..]),
                (
                    ConversationSettings,
                    false,
                    &["✓ Done", "Reset to Defaults"],
                ),
                (ConversationSettings, true, &["✓ Done", "Reset to Defaults"]),
                (ReportDialog, false, &["Submit Report"]),
                (Settings, false, &["✓ Done", "Check for Updates Now"]),
                (ImportBackup, false, &["📂 Browse...", "Inspect"]),
                (
                    AdLauncher,
                    false,
                    &["💾 Save Campaign", "▶ Start Campaign", "Close"],
                ),
            ] {
                let output = render_with_density(modal, channel, size, density);
                for label in labels {
                    let (rect, clip) = control(&output, label);
                    assert!(
                        clip.contains_rect(rect.expand(1.)),
                        "{density:?} {modal:?} {size}pt {label} {rect:?} outside {clip:?}"
                    );
                    if modal != ImportBackup {
                        assert!(
                            clip.bottom() - rect.bottom() < 16.,
                            "{density:?} {modal:?} {label} should stay at the bottom"
                        );
                    }
                    if *label == "Check for Updates Now" {
                        assert!(clip.right() - rect.right() < 5.);
                    }
                }
            }
        }
    }
}

#[test]
fn quick_jump_uses_the_list_width_and_remaining_height() {
    let output = render(ActiveModal::QuickJump, false, 16.);
    let (row, clip) = control(&output, "💬 User 0");
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let modal = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Rect(r) if r.fill == palette.body_bg => Some(r.rect),
            _ => None,
        })
        .unwrap();
    assert!(row.width() >= modal.width() - 40.);
    assert!(modal.bottom() - clip.bottom() <= 16.);
}

#[test]
fn ad_editor_frame_keeps_its_right_border() {
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    for size in [16., 20.] {
        let output = render(ActiveModal::AdCenter, false, size);
        let (editor, clip) = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Rect(r) if r.fill == palette.panel_bg && r.rect.height() > 200. => {
                    Some((r.rect, shape.clip_rect))
                }
                _ => None,
            })
            .expect("editor card");
        assert!(
            (1.0..=3.).contains(&(clip.right() - editor.right())),
            "{editor:?} vs {clip:?}"
        );
    }
}

#[test]
fn ad_launcher_with_active_campaigns_and_error_fits_inside_modal() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    palette.apply_to_egui(&ctx, 16.);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let logs = LogStore::new(dir.path());
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );
    let mut sess = ChatSession::new(
        String::new(),
        String::new(),
        "Reader".into(),
        String::new(),
        LogStore::new(dir.path()),
        SettingsStore::new(dir.path()),
        GlobalAdCoordinator::new(),
        SharedServerState::new(),
    );
    sess.channel_convs.push(Conversation::channel(
        "room1",
        "Frontpage",
        fchat_protocol::ChannelMode::Both,
    ));
    sess.channel_convs.push(Conversation::channel(
        "room2",
        "RP Lounge",
        fchat_protocol::ChannelMode::Ads,
    ));
    sess.char_settings.ads.push(AdEntry {
        id: "ad1".into(),
        disabled: false,
        tags: vec!["fantasy".into()],
        content: "[b]Fantasy Ad[/b]".into(),
    });
    let saved_id = sess.save_ad_campaign(fchat_storage::SavedAdCampaign {
        id: String::new(),
        name: "Evening Fantasy".into(),
        use_specific_ads: false,
        tags: vec!["fantasy".into()],
        ad_ids: vec![],
        channels: vec!["room1".into()],
        random_order: false,
        timeout_mins: 180,
        interval_mins: 10,
    });
    sess.launch_saved_ad_campaign(&saved_id).unwrap();

    let mut modals = ModalStates::default();
    modals.active = ActiveModal::AdLauncher;
    modals.launcher_campaign_id = Some(saved_id);
    modals.launcher_name = "Evening Fantasy".into();
    modals.launcher_channels.insert("room1".into());
    modals.launcher_error = Some(
        "Cannot start campaign: ads are already running in Frontpage (Evening Fantasy).".into(),
    );

    let mut general = Preferences::new(Default::default());
    general.font_size = 16.;
    let mut run = || {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 850.),
                )),
                predicted_dt: 0.5,
                ..Default::default()
            },
            |ctx| {
                render_modals(
                    ctx,
                    &mut modals,
                    Some(&mut sess),
                    &mut general,
                    &palette,
                    &mut images,
                    &Default::default(),
                    &HashSet::new(),
                    &HashMap::new(),
                    &HashSet::new(),
                    None,
                    &Default::default(),
                    false,
                    &logs,
                    &mut HashSet::new(),
                );
            },
        )
    };
    run();
    let output = run();

    for label in [
        "💾 Update Campaign",
        "Save as New",
        "▶ Start Campaign",
        "Close",
    ] {
        let (rect, clip) = control(&output, label);
        assert!(
            clip.contains_rect(rect.expand(1.)),
            "AdLauncher active+error {label} {rect:?} outside {clip:?}"
        );
        assert!(
            clip.bottom() - rect.bottom() < 16.,
            "AdLauncher active+error {label} should stay at the bottom"
        );
    }
}

#[test]
fn settings_sidebar_routes_to_chat_display_and_syncing_commits_edits() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    palette.apply_to_egui_with_density(&ctx, 14., fchat_storage::UiDensity::Basic);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        dir.path().into(),
    );
    let mut modals = ModalStates::default();
    modals.active = ActiveModal::Settings;
    modals.hl_words_buf = "sample".into();
    let mut general = fchat_storage::GeneralSettings::default();
    let updates = general.check_for_updates;
    let seconds = general.show_seconds;
    let mut actions = vec![];
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 850.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                crate::settings_modal::show_settings(
                    ctx,
                    &mut modals,
                    &mut general,
                    &mut images,
                    &palette,
                    &mut actions,
                );
            },
        )
    };
    let mut click = |label: &str| {
        frame(vec![]);
        let output = frame(vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == label => {
                    let center = t.pos + t.galley.size() * 0.5;
                    assert!(s.clip_rect.contains(center), "clipped {label}");
                    Some(center)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }
    };
    click("Automatically check for updates");
    click("Chat Display");
    click("Show seconds in timestamps");
    click("Data & Storage");
    click("Syncing…");
    assert_ne!(general.check_for_updates, updates);
    assert_ne!(general.show_seconds, seconds);
    assert_eq!(modals.active, ActiveModal::ImportBackup);
    assert_eq!(modals.backup_tab, crate::backup_modal::SYNC_TAB);
    assert_eq!(general.highlight_words, ["sample"]);
    assert!(actions
        .iter()
        .any(|a| matches!(a, ModalAction::SaveGeneralSettings)));
}

#[test]
fn profile_metadata_escape_closes_the_tool() {
    let mut modals = ModalStates::default();
    modals.active = ActiveModal::ProfileMetadata;
    dismiss_topmost(&egui::Context::default(), &mut modals);
    assert_eq!(modals.active, ActiveModal::None);
}
