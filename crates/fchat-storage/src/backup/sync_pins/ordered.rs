use crate::SavedSearch;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;

// Preserve a one-sided reorder. For competing edits use the initiator's
// order, append new peer entries, and honor deletions from either side.
fn merge_ordered_by<'a, T: Clone + PartialEq, K: Eq + Hash>(
    primary: &'a [T],
    secondary: &'a [T],
    base: &'a [T],
    key: impl Fn(&'a T) -> K,
) -> Vec<T> {
    let mut seen = HashSet::new();
    if primary == base || secondary == base || primary == secondary {
        let items = if primary == base { secondary } else { primary };
        return items
            .iter()
            .filter(|item| seen.insert(key(item)))
            .cloned()
            .collect();
    }
    let remote: HashSet<_> = secondary.iter().map(&key).collect();
    let old: HashSet<_> = base.iter().map(&key).collect();
    let mut out = Vec::new();
    for item in primary {
        let id = key(item);
        if (remote.contains(&id) || !old.contains(&id)) && seen.insert(id) {
            out.push(item.clone());
        }
    }
    for item in secondary {
        let id = key(item);
        if !old.contains(&id) && seen.insert(id) {
            out.push(item.clone());
        }
    }
    out
}

pub(super) fn merge_ordered_ci(
    primary: &[String],
    secondary: &[String],
    base: &[String],
) -> Vec<String> {
    merge_ordered_by(primary, secondary, base, |s| s.to_ascii_lowercase())
}

pub(super) fn merge_ordered_exact(
    primary: &[String],
    secondary: &[String],
    base: &[String],
) -> Vec<String> {
    merge_ordered_by(primary, secondary, base, String::as_str)
}

pub(super) fn merge_saved_searches(
    primary: &[SavedSearch],
    secondary: &[SavedSearch],
    base: &[SavedSearch],
) -> Vec<SavedSearch> {
    merge_ordered_by(primary, secondary, base, |s| s)
}

pub(super) fn merge_records<'a, T: Clone + PartialEq, K: Clone + Eq + Hash>(
    primary: &'a [T],
    secondary: &'a [T],
    base: &'a [T],
    key: impl Fn(&'a T) -> K,
    combine: impl Fn(&T, &T, Option<&T>) -> T,
) -> Vec<T> {
    if primary == base {
        return secondary.to_vec();
    }
    if secondary == base || primary == secondary {
        return primary.to_vec();
    }
    let index = |items: &'a [T]| {
        let keys: Vec<_> = items.iter().map(&key).collect();
        let map: HashMap<_, _> = keys.iter().cloned().zip(items).collect();
        (keys, map)
    };
    let (pk, p) = index(primary);
    let (sk, s) = index(secondary);
    let (bk, b) = index(base);
    merge_ordered_by(&pk, &sk, &bk, |k| k)
        .into_iter()
        .filter_map(|id| match (p.get(&id), s.get(&id)) {
            (Some(a), Some(z)) => Some(combine(a, z, b.get(&id).copied())),
            (Some(item), None) | (None, Some(item)) => Some((*item).clone()),
            (None, None) => None,
        })
        .collect()
}

pub(super) fn merge_set_ci(
    primary: &BTreeSet<String>,
    secondary: &BTreeSet<String>,
    base: Option<&BTreeSet<String>>,
) -> BTreeSet<String> {
    let p_vec: Vec<String> = primary.iter().cloned().collect();
    let s_vec: Vec<String> = secondary.iter().cloned().collect();
    let b_vec: Vec<String> = base
        .map(|b| b.iter().cloned().collect())
        .unwrap_or_default();
    merge_ordered_ci(&p_vec, &s_vec, &b_vec)
        .into_iter()
        .collect()
}

pub(super) fn merge_scalar<T: PartialEq + Clone>(primary: &T, secondary: &T, base: &T) -> T {
    if primary == secondary {
        primary.clone()
    } else if primary == base {
        secondary.clone()
    } else {
        primary.clone()
    }
}

pub(super) fn merge_map_3way<V: PartialEq + Clone>(
    primary: &BTreeMap<String, V>,
    secondary: &BTreeMap<String, V>,
    base: &BTreeMap<String, V>,
) -> BTreeMap<String, V> {
    if primary == secondary {
        return primary.clone();
    }
    if primary == base {
        return secondary.clone();
    }
    if secondary == base {
        return primary.clone();
    }
    let mut keys: BTreeSet<&String> = BTreeSet::new();
    keys.extend(primary.keys());
    keys.extend(secondary.keys());
    keys.extend(base.keys());

    let mut out = BTreeMap::new();
    for key in keys {
        let p = primary.get(key);
        let s = secondary.get(key);
        let b = base.get(key);
        let val = if p == s {
            p.cloned()
        } else if p == b {
            s.cloned()
        } else if s == b {
            p.cloned()
        } else {
            p.or(s).cloned()
        };
        if let Some(v) = val {
            out.insert(key.clone(), v);
        }
    }
    out
}
