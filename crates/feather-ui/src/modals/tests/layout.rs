use super::*;
use egui::{Rect, Shape};
use fchat_core::{Conversation, GlobalAdCoordinator, SharedServerState};
use fchat_storage::{AdEntry, SettingsStore};

fn render(modal: ActiveModal, channel: bool, font_size: f32) -> egui::FullOutput {
    let ctx = egui::Context::default();
    let size = if font_size >= 20. {
        egui::vec2(760., 520.)
    } else {
        egui::vec2(1280., 850.)
    };
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    palette.apply_to_egui(&ctx, font_size);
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
    modals.settings_tab = 2; // The update action should be available outside Appearance.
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
        ] {
            let output = render(modal, channel, size);
            for label in labels {
                let (rect, clip) = control(&output, label);
                assert!(
                    clip.contains_rect(rect.expand(1.)),
                    "{modal:?} {size}pt {label} {rect:?} outside {clip:?}"
                );
                if modal != ImportBackup {
                    assert!(
                        clip.bottom() - rect.bottom() < 16.,
                        "{modal:?} {label} should stay at the bottom"
                    );
                }
                if *label == "Check for Updates Now" {
                    assert!(clip.right() - rect.right() < 5.);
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
