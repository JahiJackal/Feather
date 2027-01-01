use super::*;
use fchat_storage::SavedVisualiserCharacter;

#[test]
fn visualiser_bbcode_roundtrips_full_state_and_parses_in_bbcode() {
    let mut vis = VisualizeState::default();
    vis.mode = VisualizeMode::Length;
    vis.penis_layout = StageLayoutMode::OppositeSides;
    vis.target_view = CharacterViewKind::PenisSide;
    vis.ui_options.background = StageBackground::Transparent;
    vis.ui_options.show_target_line = false;
    vis.ui_options.show_grid_lines = false;
    vis.subject = Some("Alex's Penis".into());
    vis.target_cm = 24.0;
    vis.target_width_cm = Some(6.0);
    vis.target_shape = TargetShape::Phallic;
    vis.front_image_url = Some("https://iili.io/front.png".into());
    vis.side_image_url = Some("https://iili.io/side.png".into());
    vis.selected_refs = HashSet::from(["soda_bottle_2l"]);

    vis.remote_image_url = vis.side_image_url.clone();
    vis.use_remote_image = true;
    let bb = encode_visualiser_bbcode(&vis, &GeneralSettings::default());
    assert!(bb.starts_with("[i=fvis1://"));
    assert!(bb.ends_with("[/i]"));

    // Verify fchat_bbcode parses it as VisualiserCompare
    let nodes = fchat_bbcode::BBCodeParser::chat().parse(&bb);
    assert_eq!(nodes.len(), 1);
    let fchat_bbcode::BBCodeNode::VisualiserCompare { payload, summary } = &nodes[0] else {
        panic!("expected VisualiserCompare node, got {:?}", nodes);
    };
    assert!(summary.contains("Alex's Penis"));

    let snap = decode_visualiser_snapshot(payload).expect("valid snapshot");
    let mut restored = VisualizeState::default();
    apply_snapshot_to_state(&mut restored, snap);
    assert_eq!(restored.penis_layout, StageLayoutMode::OppositeSides);
    assert!(restored.target_view.is_horizontal_source());
    assert_eq!(restored.ui_options.background, StageBackground::Transparent);
    assert!(!restored.ui_options.show_target_line);
    assert!(!restored.ui_options.show_grid_lines);
    assert!(restored.ui_options.show_cards);
    assert_eq!(restored.subject.as_deref(), Some("Alex's Penis"));
    assert!((restored.target_cm - 24.0).abs() < 0.01);
    assert_eq!(
        restored.remote_image_url.as_deref(),
        Some("https://iili.io/side.png")
    );
    assert_eq!(restored.selected_refs, HashSet::from(["soda_bottle_2l"]));
}

fn saved(name: &str) -> SavedVisualiserCharacter {
    SavedVisualiserCharacter {
        name: name.into(),
        height_cm: Some(175.),
        height_image_url: Some("https://example.org/height".into()),
        penis_length_cm: Some(20.),
        penis_diameter_cm: Some(4.),
        penis_image_url: Some("https://example.org/front".into()),
        penis_side_image_url: Some("https://example.org/side".into()),
        volume_liters: Some(2.),
        ..Default::default()
    }
}

fn roundtrip(vis: &VisualizeState, saved: &GeneralSettings) -> VisualizeState {
    let tag = encode_visualiser_bbcode(vis, saved);
    let payload = tag.strip_prefix("[i=").unwrap().split_once(']').unwrap().0;
    let mut result = VisualizeState::default();
    apply_snapshot_to_state(&mut result, decode_visualiser_snapshot(payload).unwrap());
    result
}

#[test]
fn mixed_views_and_small_weights_survive_without_local_library() {
    let mut vis = VisualizeState::default();
    vis.set_target_view(CharacterViewKind::PenisSide, saved("Target"));
    vis.switch_mode(VisualizeMode::Weight);
    vis.target_kg = 0.05;
    vis.selected_saved_chars.insert("Front".into());
    vis.saved_char_views
        .insert("Front".into(), CharacterViewKind::Penis);
    let library = GeneralSettings {
        saved_visualiser_characters: vec![saved("Front"), saved("Hidden")],
        ..Default::default()
    };
    let snap = snapshot_from_state(&vis, &library);
    assert!(snap.url.is_none());
    assert_eq!(snap.inps.len(), 1);
    assert!(snap.inps[0].surl.is_none());
    assert_eq!(snap.inps[0].side, Some(false));
    let restored = roundtrip(&vis, &library);
    assert_eq!(restored.target_kg, 0.05);
    assert_eq!(restored.target_view, CharacterViewKind::PenisSide);
    let scene = Comparison::for_inline(&restored);
    assert_eq!(scene.figures[1].title, "Front");
    assert_eq!(
        scene.figures[1].url.as_deref(),
        Some("https://example.org/front")
    );
    assert!(!scene.figures[1].side);
    assert_eq!(scene.figures[1].width, Some(4.));
    assert_eq!(scene.figures[1].cm, 20.);
}

#[test]
fn legacy_inputs_inherit_side_view() {
    let snap:VisualiserSnapshot=serde_json::from_value(serde_json::json!({
        "m":0,"sv":true,"lbl":"A","cm":20,"sh":shape_to_u8(TargetShape::Phallic),
        "inps":[{"lbl":"B","cm":21,"sh":shape_to_u8(TargetShape::Phallic),"url":"front","surl":"side"}]
    })).unwrap();
    let mut vis = VisualizeState::default();
    apply_snapshot_to_state(&mut vis, snap);
    assert_eq!(vis.custom_inputs[0].image_url.as_deref(), Some("side"));
    assert_eq!(vis.custom_inputs[0].view_kind, CharacterViewKind::PenisSide);
}

#[test]
fn only_visible_mode_and_enabled_images_are_exported() {
    let mut vis = VisualizeState::default();
    vis.set_target_view(CharacterViewKind::Person, saved("Target"));
    vis.use_remote_image = false;
    vis.target_volume_tier = "hidden".into();
    vis.target_kg = 99.9;
    vis.volume_inputs.push(VolumeStageEntry {
        title: "Private".into(),
        amount: VolumeAmount::Infinite,
        tier_label: "Private".into(),
        character: false,
        is_target: false,
        avatar: None,
    });
    let snap = snapshot_from_state(&vis, &GeneralSettings::default());
    assert!(
        snap.url.is_none()
            && snap.surl.is_none()
            && snap.vins.is_empty()
            && snap.vt.is_empty()
            && snap.va.is_none()
    );
    vis.switch_mode(VisualizeMode::Volume);
    vis.use_remote_image = true;
    vis.selected_saved_chars.insert("Saved".into());
    let library = GeneralSettings {
        saved_visualiser_characters: vec![saved("Saved")],
        ..Default::default()
    };
    let snap = snapshot_from_state(&vis, &library);
    assert!(snap.url.is_none() && snap.refs.is_empty() && snap.inps.is_empty());
    let restored = roundtrip(&vis, &library);
    assert_eq!(restored.volume_inputs.len(), 2);
    assert_eq!(restored.volume_inputs[1].title, "Saved");
    assert_eq!(restored.volume_inputs[1].amount, VolumeAmount::Liters(2.));
}

#[test]
fn new_comparison_drops_previous_data_and_pending_capture() {
    use crate::visualiser::capture::ShareCapturePhase;
    let mut vis = VisualizeState::default();
    vis.set_target_view(CharacterViewKind::Person, saved("First"));
    vis.target_volume = VolumeAmount::Infinite;
    vis.share_capture = ShareCapturePhase::DelayFirst;
    vis.open_for("Second".into(), 150., None, None, None, None);
    assert!(!vis.is_capturing());
    assert!(vis.front_image_url.is_none() && vis.remote_image_url.is_none());
    assert_eq!(vis.target_volume, VisualizeState::default().target_volume);
    let snap = snapshot_from_state(&vis, &GeneralSettings::default());
    vis.share_capture = ShareCapturePhase::DelayFirst;
    apply_snapshot_to_state(&mut vis, snap);
    assert!(!vis.is_capturing());
}

#[test]
fn removing_inputs_preserves_selection_identity_until_cleared() {
    let mut vis = VisualizeState::default();
    for name in ["A", "B"] {
        vis.custom_inputs.push(
            CustomStageInput::from_character(saved(name), CharacterViewKind::Person).unwrap(),
        );
    }
    vis.selected = Some(ItemRef::Input(1));
    vis.remove_input(0);
    assert_eq!(vis.selected, Some(ItemRef::Input(0)));
    assert_eq!(vis.custom_inputs[0].label, "B");
    vis.clear_references();
    assert!(vis.selected.is_none());
    vis.remove_input(0);
    assert!(vis.custom_inputs.is_empty());
}

#[test]
fn local_models_replace_only_phallic_images_and_keep_their_urls_private() {
    let mut general: GeneralSettings = serde_json::from_str("{}").unwrap();
    general.saved_visualiser_characters = vec![saved("A"), saved("B")];
    let mut vis = VisualizeState::default();
    vis.set_target_view(CharacterViewKind::PenisSide, saved("Target"));
    vis.custom_inputs
        .push(CustomStageInput::from_character(saved("Input"), CharacterViewKind::Penis).unwrap());
    vis.selected_saved_chars.extend(["A".into(), "B".into()]);
    vis.saved_char_views
        .insert("B".into(), CharacterViewKind::Person);
    let before = snapshot_from_state(&vis, &general);
    assert!(before.surl.is_some());
    assert!(before.inps[0].url.is_some() && before.inps[1].surl.is_some());
    vis.custom_inputs[0].force_model = true;
    let mixed = snapshot_from_state(&vis, &general);
    assert!(mixed.surl.is_some() && mixed.inps[0].url.is_none() && mixed.inps[1].surl.is_some());
    vis.use_remote_image = false;
    vis.saved_char_models.insert("A".into());
    general.visualiser_skin_tone = [92, 65, 45];
    general.visualiser_tip_tone = Some([210, 103, 93]);
    general.visualiser_base_tone = Some([105, 80, 78]);
    let stored = serde_json::to_string(&general).unwrap();
    let general: GeneralSettings = serde_json::from_str(&stored).unwrap();
    assert_eq!(general.visualiser_skin_tone, [92, 65, 45]);
    assert_eq!(general.visualiser_tip_tone, Some([210, 103, 93]));
    assert_eq!(general.visualiser_base_tone, Some([105, 80, 78]));
    let snap = snapshot_from_state(&vis, &general);
    assert!(snap.surl.is_none() && snap.url.is_none());
    assert!(snap.inps[0].url.is_none() && snap.inps[1].surl.is_none());
    assert_eq!(
        snap.inps[2].url.as_deref(),
        Some("https://example.org/height")
    );
    assert_eq!(snap.w, Some(4.));
    assert_eq!(vis.side_image_url, before.surl);
    vis.set_penis_side_view(false);
    let restored = snapshot_from_state(&vis, &general);
    assert!(
        restored.url.is_some() && restored.inps[0].url.is_some() && restored.inps[1].url.is_some()
    );
}

#[test]
fn model_colors_roundtrip_independently_for_targets_inputs_and_saved_characters() {
    let mut general = GeneralSettings::default();
    let mut vis = VisualizeState::default();
    let mut target = saved("Target");
    vis.selected_refs.clear();
    target.skin_tone = Some([245, 220, 185]);
    vis.set_target_view(CharacterViewKind::Penis, target);
    vis.use_remote_image = false;
    let mut own = saved("You");
    own.skin_tone = Some([90, 60, 35]);
    own.penis_image_url = None;
    vis.custom_inputs
        .push(CustomStageInput::from_character(own, CharacterViewKind::Penis).unwrap());
    let mut other = saved("Other");
    other.skin_tone = Some([135, 80, 45]);
    other.penis_image_url = None;
    vis.selected_saved_chars.insert(other.name.clone());
    general.saved_visualiser_characters.push(other);
    general.visualiser_tip_tone = Some([180, 110, 95]);
    general.visualiser_base_tone = Some([40, 12, 17]);
    let scene = Comparison::for_dialog(&vis, &general);
    for (figure, color) in scene
        .figures
        .iter()
        .zip([[245, 220, 185], [90, 60, 35], [135, 80, 45]])
    {
        let tones = figure.model_tones.unwrap();
        assert_eq!(tones[0], color);
        assert_eq!(Some(tones[1]), general.visualiser_tip_tone);
    }
    let restored = roundtrip(&vis, &general);
    let receiver = GeneralSettings::default();
    for preview in [
        Comparison::for_inline(&restored),
        Comparison::for_dialog(&restored, &receiver),
    ] {
        assert_eq!(preview.figures.len(), 3);
        for (before, after) in scene.figures.iter().zip(preview.figures) {
            assert_eq!(before.model_tones, after.model_tones);
        }
    }
    assert_eq!(
        snapshot_from_state(&vis, &general).rgb,
        snapshot_from_state(&restored, &receiver).rgb
    );
}

#[test]
fn foot_colors_survive_sharing_but_unused_colors_are_omitted() {
    let mut vis = VisualizeState::default();
    let mut ch = saved("Target");
    ch.skin_tone = Some([65, 32, 0]);
    ch.nail_color = Some([255, 0, 192]);
    vis.set_target_view(CharacterViewKind::FootTop, ch);
    let mut general = GeneralSettings::default();
    general.visualiser_tip_tone = Some([11, 22, 33]);
    vis.custom_inputs
        .push(CustomStageInput::from_character(saved("Friend"), CharacterViewKind::Penis).unwrap());
    let snap = snapshot_from_state(&vis, &general);
    assert!(snap.rgb.is_some());
    assert!(snap.inps[0].url.is_some() && snap.inps[0].rgb.is_none());
    let restored = roundtrip(&vis, &general);
    let expected = super::super::model::foot_tones_from_skin([65, 32, 0], Some([255, 0, 192]));
    for preview in [
        Comparison::for_inline(&restored),
        Comparison::for_dialog(&restored, &GeneralSettings::default()),
    ] {
        assert_eq!(preview.figures[0].model_tones, Some(expected));
        assert_eq!(preview.figures[0].foot_pose, FootPose::Top);
        assert!(preview.figures[1].model_tones.is_none());
    }
}

#[test]
fn legacy_model_snapshots_get_default_colors() {
    for shape in [TargetShape::Phallic, TargetShape::Foot] {
        let snap = serde_json::from_value(serde_json::json!({
            "m":0,"lbl":"A","cm":20,"sh":shape_to_u8(shape)
        }))
        .unwrap();
        let mut vis = VisualizeState::default();
        apply_snapshot_to_state(&mut vis, snap);
        let scene = Comparison::for_inline(&vis);
        assert_eq!(
            scene.figures[0].model_tones.unwrap()[0],
            GeneralSettings::default().visualiser_skin_tone
        );
    }
}

#[test]
fn foot_views_and_side_toggle_roundtrip_cleanly() {
    let general = GeneralSettings::default();
    let mut vis = VisualizeState::default();
    let target = saved("Target");
    let expected_foot = super::super::saved_chars::estimate_foot_length_cm(&target);
    vis.set_target_view(CharacterViewKind::Foot, target);
    assert_eq!(vis.target_shape, TargetShape::Foot);
    assert_eq!(vis.target_cm, expected_foot);
    assert!(!vis.target_view.is_horizontal_source());

    vis.set_penis_side_view(true);
    assert_eq!(vis.target_view, CharacterViewKind::FootSide);

    let restored = roundtrip(&vis, &general);
    assert_eq!(restored.target_shape, TargetShape::Foot);
    assert_eq!(restored.target_view, CharacterViewKind::FootSide);
    assert_eq!(restored.target_cm, expected_foot);

    // SideDown (flat on the ground) roundtrips cleanly for both target and inputs
    vis.set_target_view(CharacterViewKind::FootSideDown, saved("Target"));
    vis.custom_inputs.push(
        CustomStageInput::from_character(saved("Friend"), CharacterViewKind::FootSideDown).unwrap(),
    );
    let snap = snapshot_from_state(&vis, &general);
    assert!(snap.fd);
    assert!(snap.inps[0].fd);
    let restored_down = roundtrip(&vis, &general);
    assert_eq!(restored_down.target_view, CharacterViewKind::FootSideDown);
    assert_eq!(
        restored_down.custom_inputs[0].view_kind,
        CharacterViewKind::FootSideDown
    );

    // Top view (looking down while standing) roundtrips cleanly for both target and inputs
    vis.set_target_view(CharacterViewKind::FootTop, saved("Target"));
    vis.set_input_view(0, CharacterViewKind::FootTop);
    let snap_top = snapshot_from_state(&vis, &general);
    assert!(snap_top.ft && !snap_top.fd);
    assert!(snap_top.inps[0].ft && !snap_top.inps[0].fd);
    let restored_top = roundtrip(&vis, &general);
    assert_eq!(restored_top.target_view, CharacterViewKind::FootTop);
    assert_eq!(
        restored_top.custom_inputs[0].view_kind,
        CharacterViewKind::FootTop
    );
}

#[test]
fn micro_and_macro_sizes_and_reference_ids_survive_sharing() {
    use crate::visualiser::measurements::{MAX_CM, MIN_CM};
    let mut vis = VisualizeState::default();
    vis.open_for("large".into(), MAX_CM, None, None, None, None);
    assert_eq!(vis.selected_refs, HashSet::from(["observable_universe"]));
    vis.open_for("tiny".into(), MIN_CM, Some(MIN_CM / 4.), None, None, None);
    assert_eq!(vis.selected_refs, HashSet::from(["dust"]));
    vis.selected_refs.extend([
        "hair",
        "jupiter",
        "burj_khalifa",
        "sun",
        "milky_way",
        "observable_universe",
    ]);
    let mut input =
        CustomStageInput::from_character(saved("Large"), CharacterViewKind::Person).unwrap();
    input.apply_scale(MAX_CM / input.height_cm);
    vis.custom_inputs.push(input);
    let restored = roundtrip(&vis, &GeneralSettings::default());
    assert_eq!(restored.target_cm, MIN_CM);
    assert_eq!(restored.target_width_cm, Some(MIN_CM / 4.));
    assert_eq!(restored.selected_refs, vis.selected_refs);
    assert_eq!(restored.custom_inputs[0].height_cm, MAX_CM);
}

#[test]
fn camera_zoom_and_pan_roundtrip_and_omit_defaults() {
    let general = GeneralSettings::default();
    let mut vis = VisualizeState::default();
    let default_snap = snapshot_from_state(&vis, &general);
    assert!(default_snap.z.is_none());
    assert!(default_snap.p.is_none());

    vis.stage_zoom = 4.25;
    vis.stage_pan = egui::Vec2::new(0.35, -0.8);
    let zoomed_snap = snapshot_from_state(&vis, &general);
    assert_eq!(zoomed_snap.z, Some(4.25));
    assert_eq!(zoomed_snap.p, Some([0.35, -0.8]));

    let restored = roundtrip(&vis, &general);
    assert!((restored.stage_zoom - 4.25).abs() < 1e-4);
    assert!((restored.stage_pan.x - 0.35).abs() < 1e-4);
    assert!((restored.stage_pan.y + 0.8).abs() < 1e-4);

    let inline = Comparison::for_inline(&restored);
    assert!((inline.zoom - 4.25).abs() < 1e-4);
    assert!((inline.pan.x - 0.35).abs() < 1e-4);
    assert!((inline.pan.y + 0.8).abs() < 1e-4);

    // Out-of-range zoom/pan values are clamped safely on restore.
    let clamped_snap: VisualiserSnapshot = serde_json::from_value(serde_json::json!({
        "m": 0, "lbl": "A", "cm": 175.0, "sh": 0, "z": 99.0, "p": [-5.0, 2.5]
    }))
    .unwrap();
    let mut clamped = VisualizeState::default();
    apply_snapshot_to_state(&mut clamped, clamped_snap);
    assert_eq!(clamped.stage_zoom, super::super::zoom::STAGE_ZOOM_MAX);
    assert_eq!(clamped.stage_pan, egui::Vec2::new(-1.0, 1.0));

    // Legacy snapshots without z/p default cleanly to 1.0x centered.
    let legacy_snap: VisualiserSnapshot = serde_json::from_value(serde_json::json!({
        "m": 0, "lbl": "A", "cm": 175.0, "sh": 0
    }))
    .unwrap();
    let mut legacy = VisualizeState::default();
    legacy.stage_zoom = 5.0;
    legacy.stage_pan = egui::Vec2::new(0.5, -0.5);
    apply_snapshot_to_state(&mut legacy, legacy_snap);
    assert_eq!(legacy.stage_zoom, super::super::zoom::STAGE_ZOOM_MIN);
    assert_eq!(legacy.stage_pan, egui::Vec2::ZERO);
}

#[test]
fn scene_color_edits_follow_each_model_and_reset_independently() {
    let mut vis = VisualizeState::default();
    let mut general = GeneralSettings::default();
    let mut ch = saved("Target");
    ch.skin_tone = Some([15, 25, 35]);
    ch.penis_image_url = None;
    vis.clear_references();
    vis.set_target_view(CharacterViewKind::Penis, ch.clone());
    for name in ["One", "Two"] {
        ch.name = name.into();
        vis.custom_inputs
            .push(CustomStageInput::from_character(ch.clone(), CharacterViewKind::Penis).unwrap());
    }
    ch.name = "Saved".into();
    vis.selected_saved_chars.insert(ch.name.clone());
    let saved_id = ItemRef::SavedChar(ch.name.clone());
    general.saved_visualiser_characters.push(ch);
    let original = Comparison::for_dialog(&vis, &general).figures[0].model_tones;
    let shape = TargetShape::Phallic;
    let target = Some([[1, 2, 3]; 3]);
    let input = Some([[4, 5, 6]; 3]);
    let saved = Some([[7, 8, 9]; 3]);
    vis.set_model_colors(&ItemRef::Target, shape, target);
    vis.set_model_colors(&ItemRef::Input(0), shape, input);
    vis.set_model_colors(&saved_id, shape, saved);
    vis.custom_inputs.swap(0, 1);
    vis.set_input_view(1, CharacterViewKind::Foot);
    let foot = Some([[10, 11, 12]; 3]);
    vis.set_model_colors(&ItemRef::Input(1), TargetShape::Foot, foot);
    let restored = roundtrip(&vis, &general);
    let colors: Vec<_> = Comparison::for_inline(&restored)
        .figures
        .iter()
        .map(|f| f.model_tones)
        .collect();
    assert_eq!(colors, [target, original, foot, saved]);
    vis.remove_input(0);
    vis.set_input_view(0, CharacterViewKind::Penis);
    vis.set_model_colors(&ItemRef::Target, shape, None);
    let scene = Comparison::for_dialog(&vis, &general);
    assert_eq!(scene.figures[0].model_tones, original);
    assert_eq!(scene.figures[1].model_tones, input);
    assert_eq!(scene.figures[2].model_tones, saved);
    vis.remove_item(&saved_id);
    assert!(vis.model_colors(&saved_id).is_none());
}
