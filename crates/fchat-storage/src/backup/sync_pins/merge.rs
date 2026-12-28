//! Deterministic three-way merge helpers for synced settings, pins, and drafts.
//! Both peers pass `(client, server)` so every merge converges identically
//! without comparing wall clocks.
use crate::drafts::SyncDraft;
use crate::{
    AdEntry, ChannelAdSettings, ChannelGroup, ConversationSettings, CustomTheme, EiconCategory,
    SavedSearch, SavedVisualiserCharacter,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub(super) fn dedup_ci(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.to_ascii_lowercase()) {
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
    if primary == secondary {
        return dedup_ci(primary);
    }
    if primary == base {
        return dedup_ci(secondary);
    }
    if secondary == base {
        return dedup_ci(primary);
    }
    let primary_keys: HashSet<String> = primary.iter().map(|s| s.to_ascii_lowercase()).collect();
    let secondary_keys: HashSet<String> =
        secondary.iter().map(|s| s.to_ascii_lowercase()).collect();
    let base_keys: HashSet<String> = base.iter().map(|s| s.to_ascii_lowercase()).collect();

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in primary {
        let key = item.to_ascii_lowercase();
        let survived = secondary_keys.contains(&key) || !base_keys.contains(&key);
        if survived && seen.insert(key) {
            out.push(item.clone());
        }
    }
    for item in secondary {
        let key = item.to_ascii_lowercase();
        let added = !primary_keys.contains(&key) && !base_keys.contains(&key);
        if added && seen.insert(key) {
            out.push(item.clone());
        }
    }
    out
}

pub(super) fn merge_ordered_exact(
    primary: &[String],
    secondary: &[String],
    base: &[String],
) -> Vec<String> {
    let dedup = |items: &[String]| {
        let mut seen = HashSet::new();
        items
            .iter()
            .filter(|s| seen.insert((*s).clone()))
            .cloned()
            .collect()
    };
    if primary == secondary {
        return dedup(primary);
    }
    if primary == base {
        return dedup(secondary);
    }
    if secondary == base {
        return dedup(primary);
    }
    let primary_set: HashSet<&str> = primary.iter().map(String::as_str).collect();
    let secondary_set: HashSet<&str> = secondary.iter().map(String::as_str).collect();
    let base_set: HashSet<&str> = base.iter().map(String::as_str).collect();

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in primary {
        let key = item.as_str();
        if (secondary_set.contains(key) || !base_set.contains(key)) && seen.insert(key) {
            out.push(item.clone());
        }
    }
    for item in secondary {
        let key = item.as_str();
        if !primary_set.contains(key) && !base_set.contains(key) && seen.insert(key) {
            out.push(item.clone());
        }
    }
    out
}

pub(super) fn merge_saved_searches(
    primary: &[SavedSearch],
    secondary: &[SavedSearch],
    base: &[SavedSearch],
) -> Vec<SavedSearch> {
    let dedup = |items: &[SavedSearch]| {
        let mut out: Vec<SavedSearch> = Vec::with_capacity(items.len());
        for item in items {
            if !out.contains(item) {
                out.push(item.clone());
            }
        }
        out
    };
    if primary == secondary {
        return dedup(primary);
    }
    if primary == base {
        return dedup(secondary);
    }
    if secondary == base {
        return dedup(primary);
    }
    let mut out = Vec::new();
    for item in primary {
        if (secondary.contains(item) || !base.contains(item)) && !out.contains(item) {
            out.push(item.clone());
        }
    }
    for item in secondary {
        if !primary.contains(item) && !base.contains(item) && !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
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

pub(super) fn merge_categories(
    primary: &[EiconCategory],
    secondary: &[EiconCategory],
    base: &[EiconCategory],
    merged_mosaics: &[String],
) -> Vec<EiconCategory> {
    let mut result = if primary == secondary {
        primary.to_vec()
    } else if primary == base {
        secondary.to_vec()
    } else if secondary == base {
        primary.to_vec()
    } else {
        let p_names: Vec<String> = primary.iter().map(|c| c.name.clone()).collect();
        let s_names: Vec<String> = secondary.iter().map(|c| c.name.clone()).collect();
        let b_names: Vec<String> = base.iter().map(|c| c.name.clone()).collect();
        let merged_names = merge_ordered_ci(&p_names, &s_names, &b_names);

        let p_map: HashMap<String, &EiconCategory> = primary
            .iter()
            .map(|c| (c.name.to_ascii_lowercase(), c))
            .collect();
        let s_map: HashMap<String, &EiconCategory> = secondary
            .iter()
            .map(|c| (c.name.to_ascii_lowercase(), c))
            .collect();
        let b_map: HashMap<String, &EiconCategory> = base
            .iter()
            .map(|c| (c.name.to_ascii_lowercase(), c))
            .collect();

        merged_names
            .into_iter()
            .filter_map(|name| {
                let key = name.to_ascii_lowercase();
                match (p_map.get(&key), s_map.get(&key)) {
                    (Some(p), Some(s)) => {
                        let b = b_map.get(&key).copied();
                        Some(EiconCategory {
                            name: p.name.clone(),
                            eicons: merge_ordered_ci(
                                &p.eicons,
                                &s.eicons,
                                b.map_or(&[], |c| c.eicons.as_slice()),
                            ),
                            mosaics: merge_set_ci(
                                &p.mosaics,
                                &s.mosaics,
                                b.map(|c| &c.mosaics),
                            ),
                        })
                    }
                    (Some(p), None) => Some((*p).clone()),
                    (None, Some(s)) => Some((*s).clone()),
                    (None, None) => None,
                }
            })
            .collect()
    };

    // Keep category mosaic memberships aligned with the merged saved mosaic list.
    let canonical_mosaics: HashMap<String, &str> = merged_mosaics
        .iter()
        .map(|m| (m.to_ascii_lowercase(), m.as_str()))
        .collect();
    for cat in &mut result {
        cat.mosaics = cat
            .mosaics
            .iter()
            .filter_map(|m| canonical_mosaics.get(&m.to_ascii_lowercase()).copied())
            .map(str::to_owned)
            .collect();
    }
    result
}

pub(super) fn merge_channel_groups(
    primary: &[ChannelGroup],
    secondary: &[ChannelGroup],
    base: &[ChannelGroup],
) -> Vec<ChannelGroup> {
    if primary == secondary {
        return primary.to_vec();
    }
    if primary == base {
        return secondary.to_vec();
    }
    if secondary == base {
        return primary.to_vec();
    }
    let p_ids: Vec<String> = primary.iter().map(|g| g.id.clone()).collect();
    let s_ids: Vec<String> = secondary.iter().map(|g| g.id.clone()).collect();
    let b_ids: Vec<String> = base.iter().map(|g| g.id.clone()).collect();
    let merged_ids = merge_ordered_exact(&p_ids, &s_ids, &b_ids);

    let p_map: HashMap<&str, &ChannelGroup> = primary.iter().map(|g| (g.id.as_str(), g)).collect();
    let s_map: HashMap<&str, &ChannelGroup> =
        secondary.iter().map(|g| (g.id.as_str(), g)).collect();
    let b_map: HashMap<&str, &ChannelGroup> = base.iter().map(|g| (g.id.as_str(), g)).collect();

    merged_ids
        .into_iter()
        .filter_map(|id| match (p_map.get(id.as_str()), s_map.get(id.as_str())) {
            (Some(p), Some(s)) => {
                let b = b_map.get(id.as_str()).copied();
                Some(ChannelGroup {
                    id,
                    name: b.map_or_else(
                        || p.name.clone(),
                        |bg| merge_scalar(&p.name, &s.name, &bg.name),
                    ),
                    collapsed: b.map_or(p.collapsed, |bg| {
                        merge_scalar(&p.collapsed, &s.collapsed, &bg.collapsed)
                    }),
                    channels: merge_ordered_ci(
                        &p.channels,
                        &s.channels,
                        b.map_or(&[], |bg| bg.channels.as_slice()),
                    ),
                })
            }
            (Some(p), None) => Some((*p).clone()),
            (None, Some(s)) => Some((*s).clone()),
            (None, None) => None,
        })
        .collect()
}

pub(super) fn merge_ads(
    primary: &[AdEntry],
    secondary: &[AdEntry],
    base: &[AdEntry],
) -> Vec<AdEntry> {
    if primary == secondary {
        return primary.to_vec();
    }
    if primary == base {
        return secondary.to_vec();
    }
    if secondary == base {
        return primary.to_vec();
    }
    let p_ids: Vec<String> = primary.iter().map(|a| a.id.clone()).collect();
    let s_ids: Vec<String> = secondary.iter().map(|a| a.id.clone()).collect();
    let b_ids: Vec<String> = base.iter().map(|a| a.id.clone()).collect();
    let merged_ids = merge_ordered_exact(&p_ids, &s_ids, &b_ids);

    let p_map: HashMap<&str, &AdEntry> = primary.iter().map(|a| (a.id.as_str(), a)).collect();
    let s_map: HashMap<&str, &AdEntry> = secondary.iter().map(|a| (a.id.as_str(), a)).collect();
    let b_map: HashMap<&str, &AdEntry> = base.iter().map(|a| (a.id.as_str(), a)).collect();

    merged_ids
        .into_iter()
        .filter_map(|id| match (p_map.get(id.as_str()), s_map.get(id.as_str())) {
            (Some(p), Some(s)) => {
                let b = b_map.get(id.as_str()).copied();
                Some(AdEntry {
                    id,
                    disabled: b.map_or(p.disabled, |ba| {
                        merge_scalar(&p.disabled, &s.disabled, &ba.disabled)
                    }),
                    tags: merge_ordered_ci(&p.tags, &s.tags, b.map_or(&[], |ba| ba.tags.as_slice())),
                    content: b.map_or_else(
                        || p.content.clone(),
                        |ba| merge_scalar(&p.content, &s.content, &ba.content),
                    ),
                })
            }
            (Some(p), None) => Some((*p).clone()),
            (None, Some(s)) => Some((*s).clone()),
            (None, None) => None,
        })
        .collect()
}

pub(super) fn merge_conv_settings(
    primary: &BTreeMap<String, ConversationSettings>,
    secondary: &BTreeMap<String, ConversationSettings>,
    base: &BTreeMap<String, ConversationSettings>,
) -> BTreeMap<String, ConversationSettings> {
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

    let default_cs = ConversationSettings::default();
    let mut out = BTreeMap::new();
    for key in keys {
        let p = primary.get(key);
        let s = secondary.get(key);
        let b = base.get(key);
        let merged = match (p, s) {
            (Some(pv), Some(sv)) => {
                let bv = b.unwrap_or(&default_cs);
                Some(ConversationSettings {
                    notify: merge_scalar(&pv.notify, &sv.notify, &bv.notify),
                    highlight: merge_scalar(&pv.highlight, &sv.highlight, &bv.highlight),
                    join_messages: merge_scalar(
                        &pv.join_messages,
                        &sv.join_messages,
                        &bv.join_messages,
                    ),
                    log_messages: merge_scalar(
                        &pv.log_messages,
                        &sv.log_messages,
                        &bv.log_messages,
                    ),
                    status_messages: merge_scalar(
                        &pv.status_messages,
                        &sv.status_messages,
                        &bv.status_messages,
                    ),
                    media_embeds: merge_scalar(
                        &pv.media_embeds,
                        &sv.media_embeds,
                        &bv.media_embeds,
                    ),
                    default_highlights: merge_scalar(
                        &pv.default_highlights,
                        &sv.default_highlights,
                        &bv.default_highlights,
                    ),
                    highlight_words: merge_ordered_ci(
                        &pv.highlight_words,
                        &sv.highlight_words,
                        &bv.highlight_words,
                    ),
                    highlight_users: merge_ordered_ci(
                        &pv.highlight_users,
                        &sv.highlight_users,
                        &bv.highlight_users,
                    ),
                    muted: merge_scalar(&pv.muted, &sv.muted, &bv.muted),
                    ad_settings: ChannelAdSettings {
                        ads: merge_ordered_exact(
                            &pv.ad_settings.ads,
                            &sv.ad_settings.ads,
                            &bv.ad_settings.ads,
                        ),
                        random_order: merge_scalar(
                            &pv.ad_settings.random_order,
                            &sv.ad_settings.random_order,
                            &bv.ad_settings.random_order,
                        ),
                        last_ad_timestamp_ms: pv
                            .ad_settings
                            .last_ad_timestamp_ms
                            .max(sv.ad_settings.last_ad_timestamp_ms),
                    },
                })
            }
            (Some(pv), None) => (b != Some(pv)).then(|| pv.clone()),
            (None, Some(sv)) => (b != Some(sv)).then(|| sv.clone()),
            (None, None) => None,
        };
        if let Some(v) = merged {
            if v != default_cs {
                out.insert(key.clone(), v);
            }
        }
    }
    out
}

pub(super) fn merge_eicon_usage(
    primary: &[(String, u64)],
    secondary: &[(String, u64)],
    base: &[(String, u64)],
) -> Vec<(String, u64)> {
    if primary == secondary {
        return primary.to_vec();
    }
    if primary == base {
        return secondary.to_vec();
    }
    if secondary == base {
        return primary.to_vec();
    }
    let to_map = |list: &[(String, u64)]| -> HashMap<String, (String, u64, usize)> {
        let mut map = HashMap::new();
        for (idx, (name, count)) in list.iter().enumerate() {
            map.entry(name.to_ascii_lowercase())
                .or_insert_with(|| (name.clone(), *count, idx));
        }
        map
    };
    let p_map = to_map(primary);
    let s_map = to_map(secondary);
    let b_map = to_map(base);

    let mut keys: BTreeSet<String> = BTreeSet::new();
    keys.extend(p_map.keys().cloned());
    keys.extend(s_map.keys().cloned());

    let mut merged: Vec<(String, u64, usize)> = Vec::new();
    for key in keys {
        let p = p_map.get(&key);
        let s = s_map.get(&key);
        let b_count = b_map.get(&key).map_or(0, |v| v.1);
        let p_count = p.map_or(0, |v| v.1);
        let s_count = s.map_or(0, |v| v.1);

        // Accumulate independent increments above the shared baseline without double counting.
        let count = if p_count >= b_count && s_count >= b_count {
            b_count
                .saturating_add(p_count - b_count)
                .saturating_add(s_count - b_count)
        } else {
            p_count.max(s_count)
        };
        if count == 0 {
            continue;
        }
        let name = p
            .map(|v| v.0.clone())
            .or_else(|| s.map(|v| v.0.clone()))
            .unwrap_or(key);
        let order = p
            .map(|v| v.2)
            .unwrap_or_else(|| primary.len() + s.map_or(0, |v| v.2));
        merged.push((name, count, order));
    }
    merged.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));
    merged.into_iter().map(|(n, c, _)| (n, c)).collect()
}

pub(super) fn merge_custom_themes(
    primary: &[CustomTheme],
    secondary: &[CustomTheme],
    base: &[CustomTheme],
) -> Vec<CustomTheme> {
    if primary == secondary {
        return primary.to_vec();
    }
    if primary == base {
        return secondary.to_vec();
    }
    if secondary == base {
        return primary.to_vec();
    }
    let p_names: Vec<String> = primary.iter().map(|t| t.name.clone()).collect();
    let s_names: Vec<String> = secondary.iter().map(|t| t.name.clone()).collect();
    let b_names: Vec<String> = base.iter().map(|t| t.name.clone()).collect();
    let merged_names = merge_ordered_ci(&p_names, &s_names, &b_names);

    let p_map: HashMap<String, &CustomTheme> = primary
        .iter()
        .map(|t| (t.name.to_ascii_lowercase(), t))
        .collect();
    let s_map: HashMap<String, &CustomTheme> = secondary
        .iter()
        .map(|t| (t.name.to_ascii_lowercase(), t))
        .collect();
    let b_map: HashMap<String, &CustomTheme> = base
        .iter()
        .map(|t| (t.name.to_ascii_lowercase(), t))
        .collect();
    let empty_colors = BTreeMap::new();

    merged_names
        .into_iter()
        .filter_map(|name| {
            let key = name.to_ascii_lowercase();
            match (p_map.get(&key), s_map.get(&key)) {
                (Some(p), Some(s)) => {
                    let b = b_map.get(&key).copied();
                    Some(CustomTheme {
                        name: p.name.clone(),
                        base: b.map_or(p.base, |bt| merge_scalar(&p.base, &s.base, &bt.base)),
                        colors: merge_map_3way(
                            &p.colors,
                            &s.colors,
                            b.map_or(&empty_colors, |bt| &bt.colors),
                        ),
                    })
                }
                (Some(p), None) => Some((*p).clone()),
                (None, Some(s)) => Some((*s).clone()),
                (None, None) => None,
            }
        })
        .collect()
}

pub(super) fn merge_visualiser_chars(
    primary: &[SavedVisualiserCharacter],
    secondary: &[SavedVisualiserCharacter],
    base: &[SavedVisualiserCharacter],
) -> Vec<SavedVisualiserCharacter> {
    if primary == secondary {
        return primary.to_vec();
    }
    if primary == base {
        return secondary.to_vec();
    }
    if secondary == base {
        return primary.to_vec();
    }
    let p_names: Vec<String> = primary.iter().map(|c| c.name.clone()).collect();
    let s_names: Vec<String> = secondary.iter().map(|c| c.name.clone()).collect();
    let b_names: Vec<String> = base.iter().map(|c| c.name.clone()).collect();
    let merged_names = merge_ordered_ci(&p_names, &s_names, &b_names);

    let p_map: HashMap<String, &SavedVisualiserCharacter> = primary
        .iter()
        .map(|c| (c.name.to_ascii_lowercase(), c))
        .collect();
    let s_map: HashMap<String, &SavedVisualiserCharacter> = secondary
        .iter()
        .map(|c| (c.name.to_ascii_lowercase(), c))
        .collect();
    let b_map: HashMap<String, &SavedVisualiserCharacter> = base
        .iter()
        .map(|c| (c.name.to_ascii_lowercase(), c))
        .collect();

    merged_names
        .into_iter()
        .filter_map(|name| {
            let key = name.to_ascii_lowercase();
            match (p_map.get(&key), s_map.get(&key)) {
                (Some(p), Some(s)) => {
                    let b = b_map.get(&key).copied();
                    if b == Some(*p) {
                        Some((*s).clone())
                    } else {
                        Some((*p).clone())
                    }
                }
                (Some(p), None) => Some((*p).clone()),
                (None, Some(s)) => Some((*s).clone()),
                (None, None) => None,
            }
        })
        .collect()
}

pub(super) fn merge_drafts(
    primary: &BTreeMap<String, SyncDraft>,
    secondary: &BTreeMap<String, SyncDraft>,
    base: &BTreeMap<String, SyncDraft>,
) -> BTreeMap<String, SyncDraft> {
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

    let empty = SyncDraft::default();
    let mut out = BTreeMap::new();
    for key in keys {
        let p = primary.get(key).unwrap_or(&empty);
        let s = secondary.get(key).unwrap_or(&empty);
        let b = base.get(key).unwrap_or(&empty);
        let merged = SyncDraft {
            message: merge_scalar(&p.message, &s.message, &b.message),
            ad: merge_scalar(&p.ad, &s.ad, &b.ad),
        };
        if !merged.is_empty() {
            out.insert(key.clone(), merged);
        }
    }
    out
}
