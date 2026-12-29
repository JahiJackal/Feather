//! Each device owns one monotonically increasing counter per eicon. A retry
//! or a third peer can forward that counter, but cannot add it a second time.
use super::CharacterPins;
use std::collections::{BTreeMap, HashMap};

type Sources = BTreeMap<String, BTreeMap<String, u64>>;
type Usage = Vec<(String, u64)>;

fn totals(sources: &Sources) -> HashMap<String, u64> {
    let mut result = HashMap::new();
    for counts in sources.values() {
        for (key, count) in counts {
            let n = result.entry(key.clone()).or_insert(0u64);
            *n = n.saturating_add(*count);
        }
    }
    result
}

fn counts(pins: &CharacterPins) -> HashMap<String, u64> {
    pins.eicon_usage
        .iter()
        .map(|(name, n)| (name.to_ascii_lowercase(), *n))
        .collect()
}

pub(super) fn attribute(pins: &mut CharacterPins, base: Option<&CharacterPins>, device: &str) {
    if pins.eicon_usage.is_empty() {
        return;
    }
    let current = counts(pins);
    let sources = &mut pins.eicon_usage_sources;
    let known = totals(sources);
    // Old checkpoints only have aggregate counts. Both peers must give the
    // shared part the same identity, even if their local totals now differ.
    let legacy = base
        .filter(|b| b.eicon_usage_sources.is_empty() && sources.is_empty())
        .map(counts)
        .unwrap_or_default();
    for (key, n) in current {
        let shared = legacy.get(&key).copied().unwrap_or(0).min(n);
        if shared > 0 {
            sources
                .entry("legacy".into())
                .or_default()
                .insert(key.clone(), shared);
        }
        let delta = n.saturating_sub(known.get(&key).copied().unwrap_or(shared));
        if delta > 0 {
            let own = sources
                .entry(device.into())
                .or_default()
                .entry(key)
                .or_default();
            *own = own.saturating_add(delta);
        }
    }
}

pub(super) fn merge(p: &CharacterPins, s: &CharacterPins, b: &CharacterPins) -> (Usage, Sources) {
    let mut sources = p.eicon_usage_sources.clone();
    for (device, incoming) in &s.eicon_usage_sources {
        let own = sources.entry(device.clone()).or_default();
        for (key, n) in incoming {
            let count = own.entry(key.clone()).or_default();
            *count = (*count).max(*n);
        }
    }
    let mut merged = totals(&sources);
    if sources.is_empty() {
        // Standalone snapshots have no device identity.
        let old = counts(b);
        let other = counts(s);
        for (key, n) in counts(p) {
            let prior = old.get(&key).copied().unwrap_or(0);
            let remote = other.get(&key).copied().unwrap_or(0);
            let count = n
                .max(remote)
                .saturating_add(n.min(remote).saturating_sub(prior));
            merged.insert(key, count);
        }
        for (key, n) in other {
            merged.entry(key).or_insert(n);
        }
    } else if p.eicon_usage_sources == b.eicon_usage_sources && p.eicon_usage != b.eicon_usage {
        // Live edits since the worker sampled the UI have no source yet.
        // Leave this delta unattributed until the next outbound snapshot.
        let old = counts(b);
        for (key, n) in counts(p) {
            let extra = n.saturating_sub(old.get(&key).copied().unwrap_or(0));
            let total = merged.entry(key).or_default();
            *total = total.saturating_add(extra);
        }
    }
    let (first, second) = if p.eicon_usage == b.eicon_usage {
        (s, p)
    } else {
        (p, s)
    };
    let mut usage = Vec::new();
    for (name, _) in first.eicon_usage.iter().chain(&second.eicon_usage) {
        if let Some(n) = merged.remove(&name.to_ascii_lowercase()).filter(|n| *n > 0) {
            usage.push((name.clone(), n));
        }
    }
    usage.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    (usage, sources)
}
