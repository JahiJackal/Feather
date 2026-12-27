use super::Rating;
use fchat_protocol::{CharacterProfile, MappingList};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Favorite,
    Yes,
    Maybe,
    No,
}
impl Choice {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "favorite" | "fave" => Self::Favorite,
            "yes" => Self::Yes,
            "maybe" => Self::Maybe,
            "no" => Self::No,
            _ => return None,
        })
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Favorite => "fave",
            Self::Yes => "yes",
            Self::Maybe => "maybe",
            Self::No => "no",
        }
    }
    pub fn rating(self) -> Rating {
        [
            Rating::Strong,
            Rating::Good,
            Rating::Hesitant,
            Rating::Conflict,
        ][self as usize]
    }
}

pub type Choices = BTreeMap<u64, Choice>;

pub fn choices(profile: &CharacterProfile) -> Choices {
    let mut result = Choices::new();
    for custom in &profile.custom_kinks {
        if let Some(choice) = Choice::parse(&custom.choice) {
            for &id in &custom.children {
                result.insert(id, choice);
            }
        }
    }
    // Explicit stock choices take precedence over inherited preferences.
    for (id, value) in &profile.kinks {
        if let (Ok(id), Some(choice)) = (id.parse(), Choice::parse(value)) {
            result.insert(id, choice);
        }
    }
    result
}

pub fn counterpart(id: u64, complementary: bool) -> u64 {
    if complementary {
        for (a, b) in [
            (137, 157),
            (163, 16),
            (229, 340),
            (513, 515),
            (141, 158),
            (512, 514),
            (422, 423),
            (577, 578),
        ] {
            if a == id {
                return b;
            }
            if b == id {
                return a;
            }
        }
    }
    id
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub compared: usize,
    pub favorites: usize,
    pub compatible: usize,
    pub conflicts: usize,
}

// Rows and columns are Favorite, Yes, Maybe, No. The penalties are directional.
const WEIGHTS: [[f64; 4]; 4] = [
    [1., 0.35, -0.5, -1.5],
    [0.35, 0.35, -0.125, -0.35],
    [-0.35, -0.125, 0., 0.],
    [-1.5, -0.5, 0., 0.],
];

pub(super) fn exclusions(map: &MappingList) -> HashSet<u64> {
    let mut excluded: HashSet<_> = map
        .kinks
        .iter()
        .filter(|k| matches!(k.group_id, 29 | 30))
        .map(|k| k.id)
        .collect();
    excluded.extend([
        585, 587, 588, 589, 458, 605, 590, 531, 592, 109, 600, 601, 584, 616, 603, 532, 720, 354,
        183, 85, 84, 197, 487, 68, 196, 207,
    ]);
    excluded
}

pub(super) fn compare(
    mine: &Choices,
    theirs: &Choices,
    excluded: &HashSet<u64>,
    complementary: bool,
) -> (Stats, Option<Rating>) {
    use Choice::*;
    let mut stats = Stats::default();
    let mut buckets = [(0usize, 0f64); 4];
    for (&id, &a) in mine {
        if excluded.contains(&id) {
            continue;
        }
        let (total, score) = &mut buckets[a as usize];
        *total += 1;
        let Some(&b) = theirs.get(&counterpart(id, complementary)) else {
            continue;
        };
        *score += 7. * WEIGHTS[a as usize][b as usize];
        stats.compared += 1;
        match (a, b) {
            (Favorite, Favorite) => stats.favorites += 1,
            (Favorite | Yes, Favorite | Yes) => stats.compatible += 1,
            (No, Favorite | Yes) | (Favorite | Yes, No) => stats.conflicts += 1,
            _ => {}
        }
    }
    let weighted: f64 = buckets
        .into_iter()
        .filter(|(_, v)| v.abs() >= 1.)
        .map(|(n, v)| (n as f64).ln() * v.abs().ln() * v.signum())
        .sum();
    let rating = if stats.compared < 10 || weighted == 0. {
        None
    } else if weighted >= 16. {
        Some(Rating::Strong)
    } else if weighted > 0. {
        Some(Rating::Good)
    } else if weighted > -16. {
        Some(Rating::Hesitant)
    } else {
        Some(Rating::Conflict)
    };
    (stats, rating)
}
