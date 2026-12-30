use super::storage::SavedWork;
use super::*;
use crate::bbcode::editor::{Action, Input, Toolbar};
use crate::media::ImageCache;
use crate::modals::{render_modals, ActiveModal, ModalStates};
use crate::settings::preferences::Preferences;
use crate::theme::ThemePalette;
use egui::text::{CCursor, CCursorRange};
use egui::{Context, Id, Rect, Shape, TextEdit};
use fchat_core::{ChatSession, GlobalAdCoordinator, SharedServerState};
use fchat_storage::{LogStore, SettingsStore, ThemeKind};
use std::collections::{HashMap, HashSet};

fn set_selection(ctx: &Context, id: Id, from: usize, to: usize) {
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(from),
        CCursor::new(to),
    )));
    state.store(ctx, id);
}

fn caret_pos(ctx: &Context, id: Id) -> usize {
    TextEdit::load_state(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map(|r| r.primary.index)
        .unwrap_or(0)
}

#[test]
fn standard_toolbar_actions_wrap_and_insert_profile_tags() {
    let ctx = Context::default();
    let id = Id::new("std_bbcode_test");
    let mut toolbar = Toolbar::default();

    // Wrap selected text in [big], [center], [right]
    for (open, close) in [
        ("[big]", "[/big]"),
        ("[small]", "[/small]"),
        ("[heading]", "[/heading]"),
        ("[center]", "[/center]"),
        ("[right]", "[/right]"),
        ("[left]", "[/left]"),
        ("[justify]", "[/justify]"),
        ("[indent]", "[/indent]"),
        ("[quote]", "[/quote]"),
    ] {
        let mut draft = String::from("hello");
        set_selection(&ctx, id, 0, 5);
        let out = toolbar.apply(&ctx, id, &mut draft, Action::Wrap(open, close));
        assert!(out.changed);
        assert_eq!(draft, format!("{open}hello{close}"));
    }

    // Self-closing [hr] inserts at caret without adding a closing tag
    let mut draft = String::from("top\nbottom");
    set_selection(&ctx, id, 4, 4);
    let out = toolbar.apply(&ctx, id, &mut draft, Action::Insert("[hr]"));
    assert!(out.changed);
    assert_eq!(draft, "top\n[hr]bottom");
    assert_eq!(caret_pos(&ctx, id), 8);

    // Parameterized [collapse=] places caret right after '=' for both empty and selected text
    let mut draft = String::from("details");
    set_selection(&ctx, id, 0, 7);
    toolbar.apply(
        &ctx,
        id,
        &mut draft,
        Action::Wrap("[collapse=]", "[/collapse]"),
    );
    assert_eq!(draft, "[collapse=]details[/collapse]");
    assert_eq!(caret_pos(&ctx, id), "[collapse=".len());

    let mut empty = String::new();
    set_selection(&ctx, id, 0, 0);
    toolbar.apply(
        &ctx,
        id,
        &mut empty,
        Action::Wrap("[collapse=]", "[/collapse]"),
    );
    assert_eq!(empty, "[collapse=][/collapse]");
    assert_eq!(caret_pos(&ctx, id), "[collapse=".len());

    let mut img = String::new();
    set_selection(&ctx, id, 0, 0);
    toolbar.apply(&ctx, id, &mut img, Action::Wrap("[img=]", "[/img]"));
    assert_eq!(img, "[img=][/img]");
    assert_eq!(caret_pos(&ctx, id), "[img=".len());
}

#[test]
fn standard_rich_text_formats_sizes_and_keeps_block_tags_visible() {
    let ctx = Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(ThemeKind::DefaultNavy);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        runtime.handle().clone(),
        std::env::temp_dir(),
    );
    let mut general = Preferences::new(Default::default());
    let id = Id::new("std_rich_text_test");
    let mut draft =
        String::from("[center][big]Hello[/big][/center]\n[hr]\n[collapse=Bio]Hi[/collapse]");

    // First run in Pure BBCode so parser is stored, then switch to Rich Text via the view id
    let mut output_galley = None;
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let (out, _) = Input::Standard {
                size: egui::vec2(480.0, 200.0),
                hint: "",
            }
            .show_with_paste(ui, id, &mut draft, &mut general, &palette, &mut images);
            output_galley = Some(out.galley);
        });
    });
    assert_eq!(output_galley.unwrap().text(), draft);

    // Toggle [big] in Rich Text mode using Standard parser stored in ctx
    let mut toolbar = Toolbar::default();
    let mut plain = String::from("[big]Hello[/big]");
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            Input::Standard {
                size: egui::vec2(480.0, 200.0),
                hint: "",
            }
            .show_with_paste(ui, id, &mut plain, &mut general, &palette, &mut images);
        });
    });
    set_selection(&ctx, id, 5, 10);
    // In Pure BBCode, wrapping nests; verify Standard parser is stored for id
    let stored = ctx
        .data(|d| d.get_temp::<fchat_bbcode::BBCodeParser>(id.with("bbcode_parser")))
        .expect("standard parser stored");
    assert_eq!(stored.mode, fchat_bbcode::ParserMode::Standard);
    let _ = toolbar.apply(&ctx, id, &mut plain, Action::Insert("[hr]"));
    assert_eq!(plain, "[big][hr][/big]");
}

#[test]
fn replace_and_restore_undo_round_trip() {
    let mut state = BbcodeEditorState::default();
    state.draft = "[heading]First[/heading]".into();
    state.replace_draft(String::new());
    assert!(state.draft.is_empty());
    assert_eq!(
        state.undo_draft.as_ref().map(|d| d.text.as_str()),
        Some("[heading]First[/heading]")
    );
    assert!(state.restore_undo());
    assert_eq!(state.draft, "[heading]First[/heading]");
    assert!(state.undo_draft.is_none());
}

fn find_button(output: &egui::FullOutput, label: &str) -> (Rect, Rect) {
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
fn modal_renders_profile_and_guestbook_modes_without_clipping_across_font_sizes() {
    let sample = "[center][heading]Welcome[/heading]\n[big]Big[/big] [small]Small[/small][/center]\n[hr]\n[right][quote]Quoted[/quote][/right]\n[collapse=About]Hello![/collapse]";

    for (font_size, screen_size) in [
        (14.0_f32, egui::vec2(1280.0, 820.0)),
        (16.0_f32, egui::vec2(1280.0, 820.0)),
        (20.0_f32, egui::vec2(760.0, 520.0)),
    ] {
        for (target, signed_in) in [
            (EditorTarget::Profile, true),
            (EditorTarget::Guestbook, true),
            (EditorTarget::Profile, false),
        ] {
            let ctx = Context::default();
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
                "Alice".into(),
                String::new(),
                LogStore::new(dir.path()),
                SettingsStore::new(dir.path()),
                GlobalAdCoordinator::new(),
                SharedServerState::new(),
            );
            let mut modals = ModalStates::default();
            modals.active = ActiveModal::BbcodeEditor;
            modals.bbcode_editor.works_loaded = true;
            modals.bbcode_editor.target = target;
            modals.bbcode_editor.draft = sample.to_owned();
            modals.bbcode_editor.show_saved_panel = target == EditorTarget::Profile && signed_in;
            modals.bbcode_editor.saved_works = vec![SavedWork {
                id: "w1".into(),
                title: "Main Profile Draft".into(),
                target: EditorTarget::Profile,
                content: "[big]Saved sample[/big]".into(),
                updated_at: 1_767_111_000,
            }];
            let mut general = Preferences::new(Default::default());
            general.font_size = font_size;

            let mut run = || {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, screen_size)),
                        predicted_dt: 0.5,
                        ..Default::default()
                    },
                    |ctx| {
                        render_modals(
                            ctx,
                            &mut modals,
                            if signed_in { Some(&mut sess) } else { None },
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

            let expected_buttons: &[&str] = if signed_in {
                &["Copy BBCode", "Load My Profile", "Clear"]
            } else {
                &["Copy BBCode", "Clear"]
            };
            for label in expected_buttons {
                let (rect, clip) = find_button(&output, label);
                assert!(
                    clip.contains_rect(rect.expand(1.0)),
                    "{target:?} signed_in={signed_in} {font_size}pt {label} {rect:?} outside {clip:?}"
                );
                assert!(
                    clip.bottom() - rect.bottom() < 16.0,
                    "{target:?} {label} should stay anchored at bottom"
                );
            }

            let expected_header = format!("LIVE PREVIEW · {}", target.preview_subtitle());
            assert!(
                output.shapes.iter().any(|s| matches!(
                    &s.shape,
                    Shape::Text(t) if t.galley.text() == expected_header
                )),
                "missing preview header {expected_header}"
            );
            assert!(
                output.shapes.iter().any(|s| matches!(
                    &s.shape,
                    Shape::Text(t) if t.galley.text().contains("Welcome")
                )),
                "missing rendered heading in preview"
            );
            if target == EditorTarget::Guestbook {
                assert!(
                    output.shapes.iter().any(|s| matches!(
                        &s.shape,
                        Shape::Text(t) if t.galley.text() == "posted just now"
                    )),
                    "missing guestbook header in Guestbook mode"
                );
            }
            if target == EditorTarget::Profile && signed_in {
                assert!(
                    output.shapes.iter().any(|s| matches!(
                        &s.shape,
                        Shape::Text(t) if t.galley.text() == "Main Profile Draft"
                    )),
                    "missing saved work item in open Saved Works drawer"
                );
            }
        }
    }
}

#[test]
fn saved_works_persist_update_fork_load_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(WORKS_FILENAME);

    let mut state = BbcodeEditorState::default();
    state.works_loaded = true;
    state.title_input = "Main Profile".into();
    state.target = EditorTarget::Profile;
    state.draft = "[heading]Alice[/heading]".into();
    state.save_work_at(false, 1.0, &path);
    assert_eq!(state.saved_works.len(), 1);
    let first_id = state.active_work_id.clone().expect("active id set");
    assert!(!state.is_active_work_dirty());

    // Editing marks the active work dirty; saving updates in place
    state.draft.push_str("\n[hr]");
    assert!(state.is_active_work_dirty());
    state.save_work_at(false, 2.0, &path);
    assert_eq!(state.saved_works.len(), 1);
    assert!(!state.is_active_work_dirty());

    // Save as New creates a distinct copy without overwriting the first
    state.title_input = "Guestbook Note".into();
    state.target = EditorTarget::Guestbook;
    state.draft = "[center]Thanks for the RP![/center]".into();
    state.save_work_at(true, 3.0, &path);
    assert_eq!(state.saved_works.len(), 2);
    let second_id = state.active_work_id.clone().unwrap();
    assert_ne!(first_id, second_id);

    // Reload from disk and verify both entries round-tripped cleanly
    let reloaded = storage::load_works_from(&path).unwrap();
    assert_eq!(reloaded.len(), 2);
    assert!(reloaded
        .iter()
        .any(|w| w.id == first_id && w.content == "[heading]Alice[/heading]\n[hr]"));
    assert!(reloaded
        .iter()
        .any(|w| w.id == second_id && w.target == EditorTarget::Guestbook));

    // Loading the first work restores its target, title, content, and keeps previous text in undo
    assert!(state.load_work(&first_id, 4.0));
    assert_eq!(state.target, EditorTarget::Profile);
    assert_eq!(state.title_input, "Main Profile");
    assert_eq!(state.draft, "[heading]Alice[/heading]\n[hr]");
    assert_eq!(
        state.undo_draft.as_ref().map(|d| d.text.as_str()),
        Some("[center]Thanks for the RP![/center]")
    );

    // Deleting persists removal and clears active_work_id when active work is deleted
    assert!(state.delete_work_at(&first_id, 5.0, &path));
    assert!(state.active_work_id.is_none());
    assert_eq!(storage::load_works_from(&path).unwrap().len(), 1);

    // Starting a new blank draft clears title/draft and remains reversible
    state.draft = "[big]Unsaved[/big]".into();
    state.start_new_work(6.0);
    assert!(state.draft.is_empty());
    assert!(state.title_input.is_empty());
    assert!(state.restore_undo());
    assert_eq!(state.draft, "[big]Unsaved[/big]");
}

#[test]
fn damaged_library_blocks_changes_until_retry_and_preserves_draft() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(WORKS_FILENAME);
    let mut state = BbcodeEditorState::default();
    state.draft = "Keep this".into();
    assert!(storage::load_works_from(dir.path()).is_err());
    for invalid in ["[", r#"[{"id":"1","title":"A"},{"id":"1","title":"B"}]"#] {
        std::fs::write(&path, invalid).unwrap();
        state.load_from(&path);
        assert!(!state.works_loaded && state.load_error.is_some());
        state.save_work_at(false, 1., &path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), invalid);
        assert!(state.active_work_id.is_none());
    }
    std::fs::write(&path, "[]").unwrap();
    state.load_from(&path);
    assert!(state.works_loaded && state.load_error.is_none());
    state.save_work_at(false, 2., &path);
    assert_eq!(
        storage::load_works_from(&path).unwrap()[0].content,
        "Keep this"
    );
}

#[test]
fn failed_writes_keep_the_last_saved_version_and_current_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(WORKS_FILENAME);
    let mut state = BbcodeEditorState::default();
    state.load_from(&path);
    state.draft = "Original".into();
    state.save_work_at(false, 1., &path);
    let id = state.active_work_id.clone().unwrap();
    let original = state.saved_works.clone();
    state.draft = "Edited".into();
    state.title_input.clear();
    for changed in ["[", "[]"] {
        std::fs::write(&path, changed).unwrap();
        for fork in [false, true] {
            state.save_work_at(fork, 2., &path);
            assert!(state.active_status(2.).unwrap().1);
            assert!(state.is_active_work_dirty());
            assert!(state.title_input.is_empty());
            assert_eq!(state.draft, "Edited");
        }
        assert!(!state.delete_work_at(&id, 3., &path));
        assert_eq!(state.active_work_id.as_ref(), Some(&id));
        assert_eq!(state.saved_works, original);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), changed);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

#[test]
fn restore_returns_to_the_original_work_even_when_text_matches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(WORKS_FILENAME);
    let mut state = BbcodeEditorState::default();
    state.load_from(&path);
    state.draft = "Same text".into();
    state.title_input = "Profile".into();
    state.save_work_at(false, 1., &path);
    let first = state.active_work_id.clone().unwrap();
    state.title_input = "Note".into();
    state.target = EditorTarget::Guestbook;
    state.save_work_at(true, 2., &path);
    let second = state.active_work_id.clone().unwrap();
    state.title_input = "Renamed".into();
    assert!(state.load_work(&first, 3.));
    assert!(state.restore_undo());
    assert_eq!(state.active_work_id.as_ref(), Some(&second));
    assert_eq!(state.title_input, "Renamed");
    assert_eq!(state.target, EditorTarget::Guestbook);
    state.draft = "Updated note".into();
    state.save_work_at(false, 4., &path);
    let saved = storage::load_works_from(&path).unwrap();
    assert_eq!(
        saved.iter().find(|w| w.id == first).unwrap().content,
        "Same text"
    );
    assert_eq!(
        saved.iter().find(|w| w.id == second).unwrap().content,
        "Updated note"
    );
    state.start_new_work(5.);
    assert!(state.delete_work_at(&second, 6., &path));
    assert!(state.restore_undo());
    assert_eq!(state.draft, "Updated note");
    assert!(state.active_work_id.is_none());
}
