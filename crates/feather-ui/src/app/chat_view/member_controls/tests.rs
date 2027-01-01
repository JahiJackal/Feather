use super::*;

#[test]
fn members_top_controls_never_expand_right_side_panel_over_frames() {
    let ctx = egui::Context::default();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::Dark);
    let statuses = HashSet::new();
    let genders = HashSet::new();
    let mut show_overlay = false;

    for mut filter in [String::new(), "alice".to_string()] {
        let panel_id = Id::new(("test_right_sidebar", filter.len()));
        let mut widths = Vec::new();
        for _ in 0..15 {
            let mut input = egui::RawInput::default();
            input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0)));
            let _ = ctx.run(input, |ctx| {
                let resp = egui::SidePanel::right(panel_id)
                    .resizable(true)
                    .default_width(210.0)
                    .width_range(190.0..=380.0)
                    .frame(
                        egui::Frame::new()
                            .fill(palette.sidebar_bg)
                            .inner_margin(egui::Margin::same(8))
                            .stroke(Stroke::new(1.0_f32, palette.border)),
                    )
                    .show(ctx, |ui| {
                        render_top_controls(
                            ui,
                            &mut filter,
                            false,
                            &statuses,
                            &genders,
                            &mut show_overlay,
                            &palette,
                        );
                    });
                widths.push(resp.response.rect.width());
            });
        }
        let settled = widths[1];
        for (frame, &w) in widths.iter().enumerate().skip(1) {
            assert!(
                (w - settled).abs() < 0.5,
                "right sidebar width crept on frame {frame} (filter={filter:?}): {widths:?}"
            );
        }
        assert!(
            settled < 220.0,
            "right sidebar unexpectedly widened beyond default (filter={filter:?}): {settled}"
        );
    }
}

#[test]
fn choosing_a_sort_pins_it_until_reset_even_if_it_matches_the_default() {
    let ctx = egui::Context::default();
    let palette = ThemePalette::for_theme(fchat_storage::ThemeKind::Dark);
    let mut open = true;
    let mut frame = |choice: &mut Option<MemberSortMode>, events| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            render_sort_overlay(
                ctx,
                1,
                TopControlsOutput {
                    sort_btn_rect: Rect::from_min_size(Pos2::new(500.0, 20.0), Vec2::splat(30.0)),
                    toggled_this_frame: false,
                },
                choice,
                MemberSortMode::Gender,
                &mut HashSet::new(),
                &mut HashSet::new(),
                &mut open,
                &palette,
            );
        })
    };
    let mut choice = None;
    frame(&mut choice, vec![]);
    for (label, expected) in [
        ("Gender", Some(MemberSortMode::Gender)),
        ("Normal", Some(MemberSortMode::Normal)),
        ("Reset", None),
    ] {
        let output = frame(&mut choice, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == label => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {label}"));
        for pressed in [true, false] {
            frame(
                &mut choice,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        assert_eq!(choice, expected, "clicked {label}");
    }
}
