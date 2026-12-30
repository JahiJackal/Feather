use fchat_protocol::EIconIndex;
use std::collections::HashSet;

/// Keep only one query. The protocol index is already lowercase and deduplicated.
#[derive(Default)]
pub struct Search {
    query: String,
    pin_count: usize,
    character: Vec<String>,
    global: Vec<String>,
    category: Option<Vec<String>>,
    leading: Vec<(String, bool, bool)>,
    matches: Vec<u32>,
}

impl Search {
    pub(super) fn pin_count(&self, character: &[String], global: &[String]) -> usize {
        if self.character == character && self.global == global {
            return self.pin_count;
        }
        character
            .iter()
            .chain(global)
            .map(|s| s.to_lowercase())
            .collect::<HashSet<_>>()
            .len()
    }

    pub(super) fn update(
        &mut self,
        query: &str,
        character: &[String],
        global: &[String],
        index: &EIconIndex,
        category: Option<&[String]>,
    ) -> bool {
        let category = category.filter(|_| query.trim().is_empty());
        let reset = self.query != query;
        if !reset
            && self.character == character
            && self.global == global
            && self.category.as_deref() == category
        {
            return false;
        }
        let q = query.trim().to_lowercase();
        let keys = |pins: &[String]| {
            pins.iter()
                .map(|s| s.to_lowercase())
                .collect::<HashSet<_>>()
        };
        let local = keys(character);
        let shared = keys(global);
        let mut leading = Vec::new();
        let mut seen = HashSet::new();
        if category.is_none() && !q.is_empty() {
            let exact = character
                .iter()
                .chain(global)
                .find(|s| s.to_lowercase() == q)
                .unwrap_or(&q);
            leading.push((exact.clone(), local.contains(&q), shared.contains(&q)));
            seen.insert(q.clone());
        }
        let (first, second) = match category {
            Some(names) => (names, &[][..]),
            None => (character, global),
        };
        for name in first.iter().chain(second) {
            let key = name.to_lowercase();
            if key.contains(&q) && seen.insert(key.clone()) {
                leading.push((name.clone(), local.contains(&key), shared.contains(&key)));
            }
        }
        let mut matches = Vec::new();
        if category.is_none() && !q.is_empty() {
            for prefix in [true, false] {
                matches.extend((0u32..).zip(index.iter()).filter_map(|(i, name)| {
                    let hit = if prefix {
                        name.starts_with(&q)
                    } else {
                        !name.starts_with(&q) && name.contains(&q)
                    };
                    (hit && !seen.contains(name)).then_some(i)
                }));
            }
        }
        *self = Self {
            query: query.to_owned(),
            pin_count: local.union(&shared).count(),
            character: character.to_vec(),
            global: global.to_vec(),
            category: category.map(<[String]>::to_vec),
            leading,
            matches,
        };
        reset
    }

    pub(super) fn len(&self) -> usize {
        self.leading.len() + self.matches.len()
    }

    pub(super) fn item<'a>(&'a self, i: usize, index: &'a EIconIndex) -> (&'a str, bool, bool) {
        if let Some((name, local, global)) = self.leading.get(i) {
            (name, *local, *global)
        } else {
            (
                index.name(self.matches[i - self.leading.len()]),
                false,
                false,
            )
        }
    }
}

/// Match a saved mosaic against a search query.
/// Normal queries match whitespace-separated terms against the mosaic's eicon names
/// (so typing `eicon` does not match the `[eicon]` wrapper tags). Queries containing `[`
/// fall back to case-insensitive substring matching on the raw BBCode.
pub(super) fn matches_mosaic(code: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    if q.contains('[') {
        return code.to_lowercase().contains(&q);
    }
    if let Some(mosaic) = fchat_bbcode::mosaic::Mosaic::parse(code) {
        let names: Vec<String> = mosaic
            .rows
            .iter()
            .flat_map(|row| row.iter())
            .map(|name| name.to_lowercase())
            .collect();
        q.split_whitespace()
            .all(|term| names.iter().any(|name| name.contains(term)))
    } else {
        code.to_lowercase().contains(&q)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_eicon_search_results(
        query: &str,
        character: &[String],
        global: &[String],
        index: &[String],
    ) -> Vec<String> {
        let packed = EIconIndex::from_names(index).unwrap();
        let index = &packed;
        let mut search = Search::default();
        search.update(query, character, global, index, None);
        (0..search.len())
            .map(|i| search.item(i, index).0.to_owned())
            .collect()
    }

    #[test]
    fn search_ignores_categories_and_clearing_it_restores_the_category() {
        let index = EIconIndex::from_names(["cat", "cats"]).unwrap();
        let mut search = Search::default();
        let global = ["Catnap".into()];
        let names = ["catnap".into(), "dog".into()];
        search.update("cat", &global, &global, &index, Some(&names));
        assert_eq!(search.len(), 3);
        assert_eq!(search.pin_count(&global, &global), 1);
        search.update("", &global, &global, &index, Some(&names));
        assert_eq!(search.len(), 2);
        assert_eq!(search.item(0, &index), ("catnap", true, true));
    }

    #[test]
    fn compact_results_keep_utf8_names_and_large_positions() {
        let index = EIconIndex::from_names((0..70_000).map(|i| format!("猫{i}"))).unwrap();
        let mut search = Search::default();
        search.update("猫", &[], &[], &index, None);
        assert_eq!(search.matches.len(), 70_000);
        assert_eq!(std::mem::size_of_val(search.matches.as_slice()), 70_000 * 4);
        assert_eq!(search.item(70_000, &index).0, "猫69999");
    }

    #[test]
    fn scroll_past_first_page_and_refresh_pins() {
        let index = EIconIndex::from_names((0..1000).map(|i| format!("cat{i}"))).unwrap();
        let mut search = Search::default();
        assert!(search.update("cat", &[], &[], &index, None));
        assert_eq!(search.item(1000, &index).0, "cat999");
        let storage = search.matches.as_ptr();
        assert!(!search.update("cat", &[], &[], &index, None));
        assert_eq!(storage, search.matches.as_ptr());
        let pins = ["Cat999".to_owned()];
        assert!(!search.update("cat", &pins, &pins, &index, None));
        assert_eq!(search.item(1, &index), ("Cat999", true, true));
        assert_eq!(search.len(), 1001);
        assert!(search.update("", &pins, &[], &index, None));
        assert_eq!(search.len(), 1);
    }
    #[test]
    fn test_empty_query_returns_char_then_global_pinned_eicons() {
        let char_pinned = vec!["smile".to_string(), "wave".to_string()];
        let global_pinned = vec!["wave".to_string(), "party".to_string()];
        let index = vec![
            "apple".to_string(),
            "banana".to_string(),
            "smile".to_string(),
        ];
        assert_eq!(
            build_eicon_search_results("", &char_pinned, &global_pinned, &index),
            vec!["smile", "wave", "party"]
        );
        assert_eq!(
            build_eicon_search_results("   ", &char_pinned, &global_pinned, &index),
            vec!["smile", "wave", "party"]
        );
    }

    #[test]
    fn test_search_prioritizes_exact_then_char_pin_then_global_pin_then_prefix_then_substring() {
        let char_pinned = vec!["mycat".to_string()];
        let global_pinned = vec!["supercat".to_string()];
        let index = vec![
            "bobcat".to_string(),
            "catnip".to_string(),
            "cat".to_string(),
            "mycat".to_string(),
        ];
        let res = build_eicon_search_results("cat", &char_pinned, &global_pinned, &index);
        assert_eq!(res, vec!["cat", "mycat", "supercat", "catnip", "bobcat"]);
    }

    #[test]
    fn test_search_includes_unindexed_exact_name() {
        let char_pinned = vec!["smile".to_string()];
        let global_pinned: Vec<String> = Vec::new();
        let index = vec!["smile".to_string(), "wave".to_string()];
        let res = build_eicon_search_results("brandneweicon", &char_pinned, &global_pinned, &index);
        assert_eq!(res, vec!["brandneweicon"]);
    }
}
