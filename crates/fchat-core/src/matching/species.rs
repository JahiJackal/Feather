use super::{
    Category, Finding, MatchingSettings, Profile,
    Rating::{self, *},
};
use regex::Regex;
use std::sync::LazyLock;

struct Species {
    id: u64,
    label: &'static str,
    pairing: &'static str,
    mammal: bool,
    pattern: Regex,
}

static DICTIONARY: LazyLock<Vec<Species>> = LazyLock::new(|| {
    include_str!("species.tsv")
        .lines()
        .filter(|s| !s.starts_with('#'))
        .map(|line| {
            let mut values = line.split('\t');
            let id = values.next().unwrap().parse().unwrap();
            let label = values.next().unwrap();
            let pairing = values.next().unwrap();
            let mammal = values.next() == Some("1");
            let alternatives = values.collect::<Vec<_>>().join("|");
            let pattern = Regex::new(&format!(r"(^|\b)(?:{alternatives})s?($|\b)")).unwrap();
            Species {
                id,
                label,
                pairing,
                mammal,
                pattern,
            }
        })
        .collect()
});

pub fn prepare_species() {
    LazyLock::force(&DICTIONARY);
}

fn lookup(text: &str) -> Option<&'static Species> {
    DICTIONARY
        .iter()
        .filter_map(|s| s.pattern.find(text).map(|m| (m.len(), s)))
        .max_by_key(|(n, _)| *n)
        .map(|(_, s)| s)
}

fn pairing(pref: u64, kind: &str) -> Option<(Rating, String)> {
    let (rating, desc) = match (pref, kind) {
        (_, "other") => return None,
        (40, _) => (Strong, "Welcomes both humans and anthros"),
        (39, _) => (
            if kind == "anthro" { Strong } else { Conflict },
            "Anthros only",
        ),
        (41, _) => (
            if kind == "human" { Strong } else { Conflict },
            "Humans only",
        ),
        (149, _) => (
            if kind == "anthro" { Strong } else { Good },
            "Prefers anthros, accepts humans",
        ),
        (150, _) => (
            if kind == "human" { Strong } else { Good },
            "Prefers humans, accepts anthros",
        ),
        _ => return None,
    };
    Some((
        rating,
        format!("{desc}. The other character is classified as {kind}."),
    ))
}

fn specific(a: &Profile, s: &Species, kind: &str) -> Option<(Rating, String)> {
    a.preference(s.id, s.label)
        .or_else(|| {
            if kind == "anthro" {
                a.preference(587, "Anthro characters")
            } else {
                None
            }
        })
        .or_else(|| {
            if s.mammal {
                a.preference(224, "Mammals")
            } else {
                None
            }
        })
}

// Each direction only depends on the other character's chosen form. Select
// independently so profiles with many forms don't need a Cartesian product.
pub(super) fn best(a: &Profile, b: &Profile, settings: &MatchingSettings) -> Vec<Finding> {
    let text = b
        .data
        .infotags
        .get("9")
        .map(String::as_str)
        .unwrap_or_default()
        .to_lowercase()
        .replace("optionally", ",")
        .replace("alternatively", ",")
        .replace(" or ", ",")
        .replace(['(', ')'], " ");
    let mut forms = Vec::new();
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if let Some(species) = lookup(part) {
            if !forms.iter().any(|s: &&Species| s.id == species.id) {
                forms.push(species);
            }
        }
    }
    let mut selected = Vec::new();
    let mut best_key = None;
    for i in 0..forms.len().max(1) {
        let s = forms.get(i).copied();
        let kind = match b.tag("51") {
            Some(143) => "human",
            Some(122) => "anthro",
            _ => s.map_or("other", |s| s.pairing),
        };
        let scores = [
            (
                Category::Pairing,
                a.tag("29").and_then(|p| pairing(p, kind)),
            ),
            (Category::Species, s.and_then(|s| specific(a, s, kind))),
        ];
        let mut rows = Vec::new();
        for (category, value) in scores {
            if settings.disabled.contains(&category) {
                continue;
            }
            if let Some((rating, mut reason)) = value {
                if forms.len() > 1 {
                    reason.push_str(&format!(" Best listed form: {}.", forms[i].label));
                }
                rows.push(Finding {
                    category,
                    rating,
                    reason,
                });
            }
        }
        let key = (
            !rows.is_empty(),
            !rows.iter().any(|r| r.rating == Conflict),
            rows.iter().map(|r| r.rating.points()).sum::<i32>(),
        );
        if best_key.is_none_or(|k| key > k) {
            best_key = Some(key);
            selected = rows;
        }
    }
    selected
}
