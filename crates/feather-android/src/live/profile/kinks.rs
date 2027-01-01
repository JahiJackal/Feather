use fchat_core::matching::{choices, counterpart, Choice, Choices};
use fchat_protocol::CharacterProfile;
use std::collections::{HashMap, HashSet};

pub(super) struct Card {
    pub parent: Option<u64>,
    pub name: String,
    pub detail: String,
    pub stock: Vec<(u64, Choice)>,
}

pub(super) fn highlight(
    mine: Option<Choice>,
    theirs: Choice,
) -> Option<(&'static str, egui::Color32)> {
    use Choice::*;
    match (mine?, theirs) {
        (Favorite, Favorite) => Some(("Mutual favorite", super::widgets::MINT)),
        (Favorite | Yes, No) => Some(("You want it · they say no", super::CORAL)),
        (No, Favorite | Yes) => Some(("They want it · you say no", super::CORAL)),
        _ => None,
    }
}

pub(super) fn render_stock(
    ui: &mut egui::Ui,
    card: &Card,
    names: &HashMap<u64, &str>,
    compare: Option<(&Choices, bool)>,
) {
    for &(id, choice) in &card.stock {
        let label = names.get(&id).copied().unwrap_or("Label unavailable");
        if card.parent.is_some() {
            ui.colored_label(super::MUTED, format!("{label} · {}", choice.key()));
        }
        if let Some((mine, complementary)) = compare {
            if let Some((text, color)) =
                highlight(mine.get(&counterpart(id, complementary)).copied(), choice)
            {
                ui.colored_label(color, text);
            }
        }
    }
}

pub(super) fn buckets(profile: &CharacterProfile, names: &HashMap<u64, &str>) -> [Vec<Card>; 4] {
    let mut buckets: [Vec<Card>; 4] = Default::default();
    let mut nested = HashSet::new();
    let all = choices(profile);
    for custom in &profile.custom_kinks {
        let index = match custom.choice.as_str() {
            "fave" | "favorite" => 0,
            "yes" => 1,
            "maybe" => 2,
            "no" => 3,
            _ => continue,
        };
        let stock = custom
            .children
            .iter()
            .filter_map(|id| {
                let choice = *all.get(id)?;
                nested.insert(*id);
                Some((*id, choice))
            })
            .collect();
        buckets[index].push(Card {
            parent: Some(custom.id),
            name: custom.name.clone(),
            detail: custom.description.trim().into(),
            stock,
        });
    }
    for (id, choice) in all {
        if nested.contains(&id) {
            continue;
        }
        buckets[choice as usize].push(Card {
            parent: None,
            name: names
                .get(&id)
                .copied()
                .unwrap_or("Label unavailable")
                .into(),
            detail: String::new(),
            stock: vec![(id, choice)],
        });
    }
    for bucket in &mut buckets {
        bucket.sort_by_cached_key(|v| v.name.to_lowercase());
    }
    buckets
}

#[cfg(test)]
mod tests {
    use super::*;
    use Choice::*;
    #[test]
    fn inherited_children_keep_overrides_without_duplicate_rows() {
        let mut p = CharacterProfile::default();
        p.custom_kinks.push(fchat_protocol::CustomKink {
            id: 1,
            name: "Group".into(),
            choice: "yes".into(),
            description: String::new(),
            children: vec![42, 43],
        });
        p.kinks.insert("43".into(), "no".into());
        let cards = buckets(&p, &HashMap::new());
        assert!(cards[3].is_empty());
        assert_eq!(cards[1][0].stock, [(42, Yes), (43, No)]);
        assert_eq!(
            highlight(Some(Favorite), Favorite).unwrap().0,
            "Mutual favorite"
        );
        assert_ne!(highlight(Some(No), Yes), highlight(Some(Yes), No));
        assert!(highlight(Some(Maybe), No).is_none());
    }
}
