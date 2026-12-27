use super::*;
use fchat_protocol::CustomKink;

fn profile(tags: &[(&str, &str)], prefs: &[(u64, &str)]) -> CharacterProfile {
    CharacterProfile {
        infotags: tags.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        kinks: prefs
            .iter()
            .map(|&(k, v)| (k.to_string(), v.into()))
            .collect(),
        ..Default::default()
    }
}

fn run(a: &CharacterProfile, b: &CharacterProfile) -> Report {
    compare(
        a,
        &choices(a),
        b,
        &choices(b),
        Some(&MappingList::default()),
        &MatchingSettings::default(),
    )
}

#[test]
fn multiple_species_and_explicit_gender_override() {
    let a = profile(
        &[("2", "4"), ("3", "1"), ("29", "39")],
        &[(553, "yes"), (226, "fave")],
    );
    let b = profile(&[("3", "1"), ("9", "Human or Arctic Wolf")], &[]);
    let r = run(&a, &b);
    assert_eq!(r.evaluated, 3);
    assert_eq!(r.conflicts, 0);
    assert!(r.sides[1].is_empty());
    assert!(r.sides[0].iter().any(|f| f.reason.contains("Canine")));
    assert_eq!(run(&profile(&[], &[]), &profile(&[], &[])).evaluated, 0);
}

#[test]
fn complementary_and_inherited_choices_and_minimum_overlap() {
    let mut a = profile(&[], &[(577, "favorite")]);
    let mut b = profile(&[], &[(578, "fave")]);
    a.custom_kinks.push(CustomKink {
        id: 1,
        name: String::new(),
        description: String::new(),
        choice: "yes".into(),
        children: (1000..1009).collect(),
    });
    for id in 1000..1008 {
        b.kinks.insert(id.to_string(), "yes".into());
    }
    let r = run(&a, &b);
    assert_eq!(r.stats.unwrap().favorites, 1);
    assert_eq!(r.evaluated, 0);
    b.kinks.insert("1008".into(), "no".into());
    let r = run(&a, &b);
    assert_eq!(r.stats.unwrap().conflicts, 1);
    assert_eq!(r.evaluated, 1);
    assert_eq!(counterpart(577, false), 577);
    assert_eq!(counterpart(578, true), 577);
}

#[test]
fn missing_evidence_is_neutral_and_disabled_categories_are_ignored() {
    let a = profile(&[("2", "6"), ("29", "41")], &[]);
    let b = profile(&[("51", "122")], &[]);
    let report = run(&a, &b);
    assert_eq!((report.evaluated, report.conflicts), (1, 1));
    let mut options = MatchingSettings::default();
    options.disabled.push(Category::Pairing);
    assert_eq!(
        compare(&a, &choices(&a), &b, &choices(&b), None, &options).evaluated,
        0
    );
}

#[test]
fn directional_roles_posts_age_and_body() {
    let a = profile(
        &[("1", "27"), ("15", "11"), ("41", "88"), ("24", "26")],
        &[(109, "yes"), (68, "fave"), (408, "yes")],
    );
    let b = profile(
        &[
            ("1", "38 years old"),
            ("15", "11"),
            ("41", "85"),
            ("24", "28"),
            ("51", "145"),
        ],
        &[],
    );
    let r = run(&a, &b);
    assert_eq!((r.evaluated, r.conflicts), (5, 1));
    let value = |i: usize, c| {
        r.sides[i]
            .iter()
            .find(|row| row.category == c)
            .map(|row| row.rating)
    };
    assert_eq!(value(0, Category::Role), Some(Rating::Strong));
    assert_eq!(value(1, Category::Role), Some(Rating::Conflict));
    assert_eq!(value(0, Category::Position), Some(Rating::Strong));
    assert_eq!(value(0, Category::Posts), Some(Rating::Hesitant));
    assert_eq!(value(1, Category::Posts), Some(Rating::Good));
    assert_eq!(value(0, Category::Age), Some(Rating::Good));
    assert_eq!(value(1, Category::Age), None);
}

#[test]
fn conflict_is_visible_without_vetoing_other_matches() {
    let a = profile(
        &[
            ("2", "6"),
            ("3", "1"),
            ("41", "85"),
            ("15", "11"),
            ("24", "27"),
            ("29", "41"),
        ],
        &[],
    );
    let b = profile(
        &[
            ("2", "6"),
            ("3", "2"),
            ("41", "88"),
            ("15", "7"),
            ("24", "26"),
            ("51", "122"),
        ],
        &[],
    );
    let r = run(&a, &b);
    assert_eq!(r.summary, Summary::Good);
    assert_eq!(r.conflicts, 1);
    assert_eq!(r.evaluated, 5);
}

#[test]
fn exclusions_and_strong_kink_scores() {
    let mut map = MappingList::default();
    map.kinks.push(fchat_protocol::MappingKink {
        id: 553,
        name: String::new(),
        description: String::new(),
        group_id: 29,
    });
    let excluded = kinks::exclusions(&map);
    let ids = (1000..1030).chain([553, 587]);
    let mine = ids.clone().map(|i| (i, Choice::Favorite)).collect();
    let theirs = ids.map(|i| (i, Choice::No)).collect();
    let (stats, rating) = kinks::compare(&mine, &theirs, &excluded, true);
    assert_eq!(stats.compared, 30);
    assert_eq!(rating, Some(Rating::Conflict));
    assert_eq!(
        kinks::compare(&mine, &mine, &excluded, true).1,
        Some(Rating::Strong)
    );
}

#[test]
fn logarithmic_threshold_and_pairing_toggle() {
    for (n, expected) in [(20, Rating::Good), (30, Rating::Strong)] {
        let favorites = (1000..1000 + n).map(|id| (id, Choice::Favorite)).collect();
        let (_, rating) = kinks::compare(&favorites, &favorites, &Default::default(), true);
        assert_eq!(rating, Some(expected));
    }
    let a = Choices::from([(577, Choice::Favorite)]);
    let b = Choices::from([(578, Choice::Favorite)]);
    assert_eq!(
        kinks::compare(&a, &b, &Default::default(), false)
            .0
            .compared,
        0
    );
}
