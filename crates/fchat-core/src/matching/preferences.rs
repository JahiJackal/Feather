use super::{
    Category, Profile,
    Rating::{self, *},
};

type ResultRow = Option<(Rating, String)>;

pub(super) fn evaluate(category: Category, a: &Profile, b: &Profile) -> ResultRow {
    match category {
        Category::Gender => gender(a, b),
        Category::Role => role(a, b, false),
        Category::Position => role(a, b, true),
        Category::Body => match b.tag("51")? {
            121 => a.preference(487, "Feral body type"),
            145 => a.preference(68, "Taur body type"),
            _ => None,
        },
        Category::Age => {
            let (own, other) = (a.age()?, b.age()?);
            if !(18..=80).contains(&own) || !(18..=80).contains(&other) || own.abs_diff(other) < 8 {
                return None;
            }
            if own < other {
                a.preference(109, "Older characters")
            } else {
                a.preference(197, "Younger characters")
            }
        }
        Category::Posts => posts(a.tag("24")?, b.tag("24")?),
        _ => None,
    }
}

fn gender(a: &Profile, b: &Profile) -> ResultRow {
    let target = b.tag("3")?;
    let (id, label) = match target {
        1 => (553, "Male"),
        2 => (554, "Female"),
        3 => (551, "Transgender"),
        32 => (132, "Herm"),
        51 => (552, "Male herm"),
        69 => (231, "Cunt-boy"),
        141 => (356, "Shemale"),
        105 => (712, "Nonbinary"),
        _ => return None,
    };
    if let Some(pref) = a.preference(id, label) {
        return Some(pref);
    }
    if target != 1 && target != 2 {
        if let Some(pref) = a.preference(712, "Nonbinary") {
            return Some(pref);
        }
    }
    let orientation = a.tag("2")?;
    let (rating, description) = match orientation {
        6 | 127 => (Strong, "Orientation includes all genders"),
        89 | 90 => {
            let preferred = if orientation == 89 { 1 } else { 2 };
            (
                if target == preferred { Strong } else { Good },
                if preferred == 1 {
                    "Bisexual, prefers men"
                } else {
                    "Bisexual, prefers women"
                },
            )
        }
        4 | 5 | 128 => {
            let own = a.tag("3")?;
            if !matches!(own, 1 | 2) || !matches!(target, 1 | 2) {
                return None;
            }
            let same = own == target;
            match orientation {
                128 if same => (Hesitant, "Bi-curious"),
                4 => (if same { Conflict } else { Strong }, "Straight"),
                5 => (if same { Strong } else { Conflict }, "Gay"),
                _ => return None,
            }
        }
        _ => return None,
    };
    Some((
        rating,
        format!(
            "{description}. The other profile lists {label}. No explicit gender preference is set."
        ),
    ))
}

fn role(a: &Profile, b: &Profile, position: bool) -> ResultRow {
    let (tag, ids, names) = if position {
        (
            "41",
            [85, 86, 91, 87, 88],
            [
                "Always bottom",
                "Usually bottom",
                "Switch",
                "Usually top",
                "Always top",
            ],
        )
    } else {
        (
            "15",
            [7, 8, 9, 10, 11],
            [
                "Always submissive",
                "Usually submissive",
                "Switch",
                "Usually dominant",
                "Always dominant",
            ],
        )
    };
    let index = |p: &Profile| ids.iter().position(|id| Some(*id) == p.tag(tag));
    let (x, y) = (index(a)?, index(b)?);
    let mut reason = format!("{} compared with {}.", names[x], names[y]);
    let rating = if x == 2 || x.abs_diff(2) == 1 && y == 2 {
        Strong
    } else if y == 2 {
        Good
    } else if (x < 2) != (y < 2) {
        Strong
    } else if !position && a.choices.get(&408).is_some_and(|c| c.rating().points() > 0) {
        reason.push_str(" Role reversal is welcome.");
        Strong
    } else if x == y && matches!(x, 0 | 4) {
        Conflict
    } else {
        Hesitant
    };
    Some((rating, reason))
}

fn posts(a: u64, b: u64) -> ResultRow {
    // Horizon treats short-to-long differently from long-to-short.
    const SCORES: [[Rating; 6]; 6] = [
        [Strong, Strong, Hesitant, Conflict, Conflict, Conflict],
        [Strong, Strong, Strong, Hesitant, Conflict, Conflict],
        [Good, Strong, Strong, Strong, Hesitant, Conflict],
        [Conflict, Conflict, Strong, Strong, Strong, Good],
        [Conflict, Conflict, Good, Strong, Strong, Strong],
        [Conflict, Conflict, Hesitant, Good, Strong, Strong],
    ];
    let index = |v| [26, 27, 28, 60, 61, 62].iter().position(|&id| id == v);
    let (x, y) = (index(a)?, index(b)?);
    let ranges = ["1–2", "2–4", "4–7", "7–10", "10–14", "14–25"];
    Some((
        SCORES[x][y],
        format!(
            "Prefers {} lines per post. The other character prefers {}.",
            ranges[x], ranges[y]
        ),
    ))
}
