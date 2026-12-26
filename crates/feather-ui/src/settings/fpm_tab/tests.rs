use super::*;
#[test]
fn default_timezone_uses_detected_when_empty() {
    assert_eq!(
        default_timezone_on_enable("", Some("America/Fortaleza")),
        Some("America/Fortaleza".to_string())
    );
    assert_eq!(
        default_timezone_on_enable("   ", Some("Europe/Berlin")),
        Some("Europe/Berlin".to_string())
    );
}

#[test]
fn default_timezone_preserves_existing_value() {
    assert_eq!(
        default_timezone_on_enable("Asia/Tokyo", Some("America/Fortaleza")),
        None
    );
}

#[test]
fn default_timezone_none_without_detected() {
    assert_eq!(default_timezone_on_enable("", None), None);
}

#[test]
fn sync_preserves_work_and_isolates_characters() {
    let mut state = FpmSettingsUiState::default();
    state.sync(Some("A"), None);
    state.draft.feather_foot_len = "24cm".into();
    let profile = CharacterProfile {
        description: "[i=fpm1://featherfootlen=32cm][/i]".into(),
        ..Default::default()
    };
    state.sync(Some("A"), Some(&profile));
    assert!(state.conflict);
    assert_eq!(state.draft.feather_foot_len, "24cm");
    assert_eq!(state.source.feather_foot_len, "32cm");
    state.gallery = Some(ImageField::Height);
    state.sync(Some("B"), None);
    assert!(state.gallery.is_none());
    assert_eq!(state.draft, FpmGeneratorInput::default());
    assert!(!state.conflict);
    state.sync(Some("B"), Some(&profile));
    assert_eq!(state.draft.feather_foot_len, "32cm");
}

#[test]
fn all_four_gallery_links_roundtrip_with_measurements_and_colors() {
    let mut state = FpmSettingsUiState::default();
    for (idx, field) in [
        ImageField::Portrait,
        ImageField::Height,
        ImageField::Front,
        ImageField::Side,
    ]
    .into_iter()
    .enumerate()
    {
        *field.value(&mut state.draft) = fchat_protocol::gallery_image_url(idx as u64 + 1, "png");
    }
    state.draft.include_timezone = true;
    assert!(state.generated().is_err());
    state.draft.timezone = "Europe/Paris".into();
    state.draft.namecolor = Some(CharacterColor::Green);
    state.draft.feather_foot_len = "25cm".into();
    state.draft.feather_cum_vol = "300ml".into();
    state.draft.include_skin_color = true;
    state.draft.include_nail_color = true;
    let profile = CharacterProfile {
        description: state.generated().unwrap(),
        ..Default::default()
    };
    assert_eq!(state.draft, from_profile(&profile));
}

#[test]
fn editor_link_requires_a_valid_profile_id() {
    assert_eq!(review::edit_url(None), None);
    assert_eq!(review::edit_url(Some(&CharacterProfile::default())), None);
}

#[test]
fn gallery_click_and_finish_copy_full_image_and_target_the_active_character() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::DefaultNavy);
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let name = "Thick Smoke";
    let mut state = FpmSettingsUiState::default();
    let mut profile = CharacterProfile {
        id: 4_910_936,
        name: name.into(),
        ..Default::default()
    };
    profile.images.push(fchat_protocol::CharacterImage {
        id: 17,
        extension: "png".into(),
        width: 720,
        height: 910,
        sort_order: 0,
        description: "Photo".into(),
        gallery_id: None,
    });
    images.insert_test_texture(
        &ctx,
        &fchat_protocol::gallery_thumb_url(17, "png"),
        [90, 114],
    );
    let mut actions = Vec::new();
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(760., 520.),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                assert!(state.show(
                    ctx,
                    Some(name),
                    Some(&profile),
                    false,
                    &mut images,
                    &palette,
                    &mut actions
                ));
            },
        )
    };
    let mut click = |label: &str| {
        frame(vec![]);
        let out = frame(vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    if t.galley.text() == label {
                        let pos = t.pos + t.galley.size() * 0.5;
                        assert!(s.clip_rect.contains(pos), "clipped {label} at {pos:?}");
                        return Some(pos);
                    }
                }
                None
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![egui::Event::PointerMoved(pos)]);
        frame(vec![button(true)]);
        frame(vec![button(false)])
    };
    click("Choose from gallery");
    click("720 × 910");
    click("Next  ·  Images");
    click("Next  ·  Measurements");
    click("Review BBCode");
    let out = click("Copy BBCode & open editor");
    let code = state.generated().unwrap();
    assert_eq!(
        state.draft.avatar_url,
        fchat_protocol::gallery_image_url(17, "png")
    );
    assert!(out
        .platform_output
        .commands
        .iter()
        .any(|cmd| matches!(cmd,egui::OutputCommand::CopyText(text) if text==&code)));
    let [ModalAction::OpenUrl(link)] = actions.as_slice() else {
        panic!("expected only the editor link")
    };
    assert_eq!(link, "https://www.f-list.net/character_edit.php?id=4910936");
}
