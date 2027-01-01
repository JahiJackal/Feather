use super::super::tests::{frame, tap};
use super::*;
use fchat_protocol::MappingKink;

#[test]
fn criteria_keep_order_and_revalidate_saved_ids() {
    let mut s = SavedSearch::default();
    for id in [4, 2, 5, 3, 1, 6] {
        criteria::toggle(&mut s, 0, (id, "same".into()));
    }
    assert_eq!(criteria::request(&mut s).kinks, [4, 2, 5, 3, 1]);
    criteria::toggle(&mut s, 0, (5, "same".into()));
    criteria::toggle(&mut s, 0, (6, "new".into()));
    for value in ["Switch", "Dominant"] {
        criteria::toggle(&mut s, 5, (0, value.into()));
    }
    let request = criteria::request(&mut s);
    assert_eq!(request.kinks, [4, 2, 3, 1, 6]);
    assert_eq!(request.roles, ["Dominant", "Switch"]);
    let mut map = MappingList::default();
    map.kinks.push(MappingKink {
        id: 2,
        name: "renamed".into(),
        description: String::new(),
        group_id: 1,
    });
    assert!(criteria::reconcile(&mut s, &map));
    assert_eq!(s.kinks, [(2, "renamed".to_owned())]);
    assert!(s.roles.is_empty());
}

#[test]
fn history_promotes_nonempty_selections_and_deletes_by_identity() {
    let mut h = vec![];
    let saved = |i| SavedSearch {
        languages: vec![format!("language {i}")],
        ..Default::default()
    };
    for i in 0..21 {
        HistoryEdit::Save(saved(i)).apply(&mut h);
    }
    HistoryEdit::Save(saved(3)).apply(&mut h);
    HistoryEdit::Save(Default::default()).apply(&mut h);
    assert_eq!(h.len(), 20);
    assert_eq!(h[0], saved(3));
    assert!(!h.contains(&saved(0)));
    h.reverse();
    HistoryEdit::Delete(saved(3)).apply(&mut h);
    assert!(!h.contains(&saved(3)));
    assert_eq!(h.len(), 19);
}

#[test]
fn friends_search_returns_from_profile_and_pm_with_filters_intact() {
    let dir = tempfile::tempdir().unwrap();
    let mut live = Live::new(dir.path(), "acct".into(), String::new(), "Aster".into());
    let ctx = egui::Context::default();
    crate::rich::install_fonts(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(360., 780.));
    live.screen = Screen::Friends;
    live.people_query = "old".into();
    tap(&mut live, &ctx, rect, "Search online");
    tap(&mut live, &ctx, rect, "Genders  ·  0");
    live.finish(Prompt::Search(1, String::new()), "Sfemale");
    assert!(live.back(&ctx));
    assert!(live.screen == Screen::Search);
    assert_eq!(live.search.queries[1], "female");
    live.search.submitted = Some((Default::default(), Instant::now()));
    {
        let mut session = live.session.lock().unwrap();
        session.chat.search_results = vec!["Birch".into(), "Cedar".into()];
        session.chat.with_character_mut("Cedar", |ch| {
            ch.status = Status::Looking;
            ch.status_text = "OPEN".into();
        });
    }
    tap(&mut live, &ctx, rect, "Results");
    live.finish(Prompt::Search(7, String::new()), "Sopen");
    let output = frame(&mut live, &ctx, rect, vec![]);
    let has = |label: &str| {
        output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()==label))
    };
    assert!(has("Cedar") && !has("Birch"));
    tap(&mut live, &ctx, rect, "Profile");
    assert!(live.screen == Screen::Profile);
    assert!(live.back(&ctx));
    assert!(live.screen == Screen::Search);
    tap(&mut live, &ctx, rect, "PM");
    assert!(live.screen == Screen::Feed);
    assert!(live.back(&ctx));
    assert!(live.screen == Screen::Search);
    assert_eq!(live.search.queries[7], "open");
    tap(&mut live, &ctx, rect, "Back");
    assert!(live.screen == Screen::Friends);
    assert_eq!(live.people_query, "old");
}
