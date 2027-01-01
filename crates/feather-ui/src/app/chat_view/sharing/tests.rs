use super::*;
use crate::profile::cache::ProfileCache;
use fchat_protocol::{CharacterProfile, Gender};

#[test]
fn late_profile_images_and_refresh_do_not_change_the_selected_view() {
    let mut profiles = ProfileCache::default();
    let mut person = people::Person::default();
    let refresh = |p: &mut people::Person, profiles: &ProfileCache| {
        p.refresh("Bob", Gender::None, profiles, None)
    };
    refresh(&mut person, &profiles);
    person.view = CharacterViewKind::Foot;
    for image in ["first", "replacement"] {
        profiles.insert(CharacterProfile{name:"BOB".into(),
            description:format!("[i=fpm1://featherheightimg=iili.io/{image}.png;featherpenisimg=iili.io/p.png;featherfootlen=32cm][/i]"),
            ..Default::default()});
        refresh(&mut person, &profiles);
        assert_eq!(
            person.data.height_image_url,
            Some(format!("https://iili.io/{image}.png"))
        );
        assert_eq!(
            person.data.penis_image_url.as_deref(),
            Some("https://iili.io/p.png")
        );
        assert_eq!(person.view, CharacterViewKind::Foot);
        assert_eq!(person.base(), 32.);
    }
}

#[test]
fn shared_stage_keeps_both_sets_of_controls_visible() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = crate::media::ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let mut s = Sharing::invite([170.; 2], true).unwrap();
    s.undo();
    let mut panel = Panel::new(Some(s.session_id()), false);
    let names = ["Alice", "Bob"];
    for (p, name) in panel.people.iter_mut().zip(names) {
        p.refresh(name, Gender::None, &ProfileCache::default(), None);
    }
    for width in [850., 550., 380., 300.] {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 780.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let start = ui.cursor().top();
                    panel.active(
                        ui,
                        &mut s,
                        names,
                        &mut images,
                        &Default::default(),
                        &crate::theme::ThemePalette::for_settings(&Default::default()),
                        None,
                    );
                    assert!(ui.cursor().top() - start > 400.);
                });
            },
        );
        // Both toolbar groups have the same baseline, even when the right
        // group uses the icon-only end button.
        let mut top_centers = vec![];
        for shape in &output.shapes {
            if let egui::Shape::Text(t) = &shape.shape {
                if t.pos.y < 58. {
                    let bounds = egui::Rect::from_min_size(t.pos, t.galley.size());
                    assert!(
                        shape.clip_rect.expand(1.).contains_rect(bounds),
                        "{width} {:?}",
                        t.galley.text()
                    );
                    top_centers.push(bounds.center().y);
                }
            }
        }
        assert!(top_centers.len() >= 5);
        assert!(
            top_centers.iter().all(|y| (y - top_centers[0]).abs() <= 1.),
            "{width} {top_centers:?}"
        );
        for expected in ["Grow", "Shrink", "Character", "↺"] {
            let mut count = 0;
            for shape in &output.shapes {
                if let egui::Shape::Text(t) = &shape.shape {
                    if t.galley.text() == expected {
                        let bounds = egui::Rect::from_min_size(t.pos, t.galley.size());
                        assert!(
                            shape.clip_rect.expand(1.).contains_rect(bounds),
                            "{width} {expected}: {bounds:?} clipped by {:?}",
                            shape.clip_rect
                        );
                        count += 1;
                    }
                }
            }
            assert_eq!(
                count,
                if expected == "↺" { 3 } else { 2 },
                "{width} {expected}"
            );
        }
    }
}

#[test]
fn selecting_the_right_hand_view_keeps_the_other_figure_unchanged() {
    use egui::{Event, PointerButton, Pos2};
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = crate::media::ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let mut s = Sharing::invite([170.; 2], true).unwrap();
    s.undo();
    let mut panel = Panel::new(Some(s.session_id()), false);
    let names = ["Alice", "Bob"];
    for (p, name) in panel.people.iter_mut().zip(names) {
        p.refresh(name, Gender::None, &ProfileCache::default(), None);
    }
    let mut frame = |events| {
        ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(850., 760.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    panel.active(
                        ui,
                        &mut s,
                        names,
                        &mut images,
                        &Default::default(),
                        &crate::theme::ThemePalette::for_settings(&Default::default()),
                        None,
                    );
                });
            },
        )
    };
    for text in ["Character", "Foot"] {
        let output = frame(vec![]);
        let pos = output
            .shapes
            .iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(t) = &shape.shape {
                    if t.galley.text() == text {
                        return Some(t.pos + t.galley.size() * 0.5);
                    }
                }
                None
            })
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap_or_else(|| panic!("missing {text}"));
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }
    }
    assert_eq!(panel.people[0].view, CharacterViewKind::Person);
    assert_eq!(panel.people[1].view, CharacterViewKind::Foot);
    assert!(s.due().is_none());
}

#[test]
fn enter_applies_only_the_focused_height_and_consumes_submit() {
    use egui::{Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let mut fields = ["2.5".to_owned(), "180 cm".to_owned()];
    let mut submitted = [None; 2];
    let enter = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    for focus in [1, 0] {
        for events in [vec![], vec![enter.clone()]] {
            let clicking = events.is_empty();
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        for i in 0..2 {
                            ui.push_id(i, |ui| {
                                if clicking && i == focus {
                                    let id = ui.make_persistent_id("full_height");
                                    ui.memory_mut(|m| m.request_focus(id));
                                }
                                if let Some(cm) = controls::height_input(ui, &mut fields[i], 170.) {
                                    submitted[i] = Some(cm);
                                }
                            });
                        }
                        assert!(!ui.input(|i| i.key_pressed(Key::Enter)));
                    });
                },
            );
            if clicking {
                assert!(submitted[focus].is_none());
            }
        }
        assert_eq!(submitted[focus], Some([250., 180.][focus]));
        assert!(fields[focus].is_empty());
    }
}

#[test]
fn fit_button_restores_the_camera_without_changing_sizes() {
    use egui::{Event, PointerButton, Pos2, Rect, Vec2};
    let ctx = egui::Context::default();
    let palette = crate::theme::ThemePalette::for_settings(&Default::default());
    let mut panel = Panel::new(None, false);
    let stage = Rect::from_min_size(Pos2::new(20., 20.), Vec2::new(600., 360.));
    let mut canvas = stage;
    canvas.max.y -= 56.;
    panel.pan = Vec2::new(0.25, 0.5);
    panel.zoom = 3.;
    let pos = Pos2::new(stage.right() - 24., canvas.bottom() - 31.);
    let mut frame = |events| {
        let _ = ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    panel.camera_controls(ui, canvas, stage, 600., &palette);
                });
            },
        );
    };
    frame(vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }]);
    }
    assert_eq!(panel.zoom, 1.);
    assert_eq!(panel.pan, Vec2::ZERO);
}

#[test]
fn invitation_centers_title_and_pairs_heights_at_different_widths() {
    let ctx = egui::Context::default();
    crate::fonts::apply_fonts(&ctx, None).unwrap();
    let palette = crate::theme::ThemePalette::for_settings(&Default::default());
    for width in [300., 520., 980.] {
        for incoming in [false, true] {
            let mut panel = Panel::new(None, false);
            let mut slot = if incoming {
                Sharing::invite([170., 200.], false).map(Box::new)
            } else {
                None
            };
            let mut keep = true;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 650.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        panel.invitation(ui, &mut slot, ["Alice", "Bob"], &palette, &mut keep);
                    });
                },
            );
            let center = |label: &str| {
                out.shapes
                    .iter()
                    .find_map(|shape| {
                        let egui::Shape::Text(t) = &shape.shape else {
                            return None;
                        };
                        if t.galley.text() != label {
                            return None;
                        }
                        let bounds = t.galley.rect.translate(t.pos.to_vec2());
                        assert!(
                            shape.clip_rect.expand(1.).contains_rect(bounds),
                            "{width} {label} {bounds:?}"
                        );
                        Some(bounds.center())
                    })
                    .unwrap_or_else(|| panic!("missing {label} at {width}"))
            };
            let title = center("Shared Visualization");
            let left = center("Alice");
            let right = center("Bob");
            assert!((title.x - width / 2.).abs() <= 1., "{width} {title:?}");
            assert!(
                (left.x + right.x - width).abs() <= 2.,
                "{width} {left:?} {right:?}"
            );
            assert!((left.y - right.y).abs() <= 1.);
            center(if incoming {
                "Accept & enable"
            } else {
                "Enable & invite"
            });
            center(if incoming {
                "Decline & notify"
            } else {
                "Cancel"
            });
        }
    }
}

#[test]
fn bottom_edge_drag_resizes_only_the_local_stage() {
    use egui::{pos2, vec2, Event, PointerButton, Pos2, Rect};
    let ctx = egui::Context::default();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut images = crate::media::ImageCache::new(
        reqwest::Client::new(),
        rt.handle().clone(),
        dir.path().into(),
    );
    let mut s = Sharing::invite([170.; 2], true).unwrap();
    s.undo();
    let mut panel = Panel::new(Some(s.session_id()), false);
    panel.zoom = 2.;
    for (p, name) in panel.people.iter_mut().zip(["Alice", "Bob"]) {
        p.refresh(name, Gender::None, &ProfileCache::default(), None);
    }
    let mut frame = |events| {
        let mut height = 0.;
        let out = ctx.run(
            egui::RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(650., 760.))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let start = ui.cursor().top();
                    panel.active(
                        ui,
                        &mut s,
                        ["Alice", "Bob"],
                        &mut images,
                        &Default::default(),
                        &crate::theme::ThemePalette::for_settings(&Default::default()),
                        None,
                    );
                    height = ui.cursor().top() - start - ui.spacing().item_spacing.y;
                });
            },
        );
        (height, out)
    };
    let (max, _) = frame(vec![]);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Default::default(),
    };
    let origin = pos2(325., 8. + max - 4.5);
    frame(vec![Event::PointerMoved(origin)]);
    frame(vec![button(origin, true)]);
    for (target, fraction) in [(0.65, 0.65), (1.3, 1.), (0.1, 0.33)] {
        let pos = origin + vec2(0., max * (target - 1.));
        frame(vec![Event::PointerMoved(pos)]);
        let (height, out) = frame(vec![]);
        assert!(
            (height - max * fraction).abs() < 1.,
            "{height} {max} {fraction}"
        );
        if fraction == 0.33 {
            assert!(out.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text() == "Controls")));
        }
    }
    frame(vec![button(origin - vec2(0., max * 0.9), false)]);
    let controls = pos2(52., 26.);
    frame(vec![Event::PointerMoved(controls)]);
    for pressed in [true, false] {
        frame(vec![button(controls, pressed)]);
    }
    frame(vec![]);
    let (height, out) = frame(vec![]);
    assert!((height - max * 0.33).abs() < 1.);
    for label in ["Grow", "Shrink", "End sharing"] {
        assert!(
            out.shapes.iter().any(
                |shape| matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text() == label)
            ),
            "missing {label}"
        );
    }
    assert_eq!(panel.pan, egui::Vec2::ZERO);
    assert!(s.due().is_none());
}
