//! Local, directional profile matching. Reports contain no profile documents.
mod kinks;
mod preferences;
mod species;
use fchat_protocol::{CharacterProfile, MappingList};
use fchat_storage::{MatchCategory as Category, MatchingSettings};
pub use kinks::{choices, counterpart, Choice, Choices, Stats};
pub use species::prepare_species;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rating {
    Strong,
    Good,
    Hesitant,
    Conflict,
}
impl Rating {
    fn points(self) -> i32 {
        match self {
            Self::Strong => 2,
            Self::Good => 1,
            Self::Hesitant => -1,
            Self::Conflict => -2,
        }
    }
}

#[derive(Debug)]
pub struct Finding {
    pub category: Category,
    pub rating: Rating,
    pub reason: String,
}
#[derive(Debug, Default, PartialEq, Eq, Copy, Clone)]
pub enum Summary {
    #[default]
    Unknown,
    Limited,
    Low,
    Mixed,
    Good,
}

#[derive(Debug, Default)]
pub struct Report {
    pub sides: [Vec<Finding>; 2],
    pub stats: Option<Stats>,
    pub evaluated: usize,
    pub conflicts: usize,
    pub summary: Summary,
}

struct Profile<'a> {
    data: &'a CharacterProfile,
    choices: &'a Choices,
}
impl Profile<'_> {
    fn tag(&self, id: &str) -> Option<u64> {
        self.data.infotags.get(id)?.trim().parse().ok()
    }
    fn age(&self) -> Option<u16> {
        let age = self.data.infotags.get("1")?.trim().to_ascii_lowercase();
        let age = age
            .trim_end_matches("years old")
            .trim_end_matches("yo")
            .trim()
            .parse()
            .ok()?;
        Some(age)
    }
    fn preference(&self, id: u64, subject: &str) -> Option<(Rating, String)> {
        let choice = self.choices.get(&id)?;
        Some((
            choice.rating(),
            format!(
                "{} preference for {subject}.",
                match choice {
                    Choice::Favorite => "Favorite",
                    Choice::Yes => "Yes",
                    Choice::Maybe => "Maybe",
                    Choice::No => "No",
                }
            ),
        ))
    }
}

pub fn compare(
    you: &CharacterProfile,
    yours: &Choices,
    them: &CharacterProfile,
    theirs: &Choices,
    mappings: Option<&MappingList>,
    settings: &MatchingSettings,
) -> Report {
    let mut report = Report::default();
    if !settings.enabled {
        return report;
    }
    let enabled = |c| !settings.disabled.contains(&c);
    let excluded = mappings
        .filter(|_| enabled(Category::Kinks))
        .map(kinks::exclusions);
    let a = Profile {
        data: you,
        choices: yours,
    };
    let b = Profile {
        data: them,
        choices: theirs,
    };
    for (idx, (mine, other)) in [(&a, &b), (&b, &a)].into_iter().enumerate() {
        let side = &mut report.sides[idx];
        for category in Category::ALL {
            if !enabled(category) {
                continue;
            }
            let result = match category {
                Category::Species | Category::Pairing => continue,
                Category::Kinks => {
                    let Some(excluded) = &excluded else { continue };
                    let (stats, rating) = kinks::compare(
                        mine.choices,
                        other.choices,
                        excluded,
                        settings.complementary,
                    );
                    report.stats = Some(stats);
                    rating.map(|r| {
                        let count=stats.compared;
                        (r, format!("{count} shared entries weighted by this character’s Favorites, Yes, Maybe and No choices."))
                    })
                }
                _ => preferences::evaluate(category, mine, other),
            };
            if let Some((rating, reason)) = result {
                side.push(Finding {
                    category,
                    rating,
                    reason,
                });
            }
        }
        if enabled(Category::Species) || enabled(Category::Pairing) {
            side.extend(species::best(mine, other, settings));
        }
    }
    // Give each category one vote. Preserve the less favorable direction and
    // expose explicit conflicts separately, even when the overall fit is good.
    let mut sum = 0;
    for category in Category::ALL {
        let worst = report
            .sides
            .iter()
            .flatten()
            .filter(|f| f.category == category)
            .map(|f| f.rating.points())
            .min();
        if let Some(points) = worst {
            report.evaluated += 1;
            report.conflicts += usize::from(points == -2);
            sum += points;
        }
    }
    report.summary = if report.evaluated == 0 {
        Summary::Unknown
    } else if sum < 0 {
        Summary::Low
    } else if report.evaluated < 2 || report.sides.iter().any(Vec::is_empty) {
        Summary::Limited
    } else if sum >= report.evaluated as i32 {
        Summary::Good
    } else {
        Summary::Mixed
    };
    report
}
#[cfg(test)]
mod tests;
