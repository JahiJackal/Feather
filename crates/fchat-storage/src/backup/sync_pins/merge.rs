//! Deterministic three-way merge helpers for synced settings and pins.
//! Both peers pass `(client, server)` so every merge converges identically
//! without comparing wall clocks.
use super::ordered::*;
use crate::{
    AdEntry, ChannelAdSettings, ChannelGroup, ConversationSettings, CustomTheme, EiconCategory,
    SavedAdCampaign, SavedVisualiserCharacter,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(super) fn merge_categories(
    primary: &[EiconCategory],
    secondary: &[EiconCategory],
    base: &[EiconCategory],
    merged_mosaics: &[String],
) -> Vec<EiconCategory> {
    let mut result = merge_records(
        primary,
        secondary,
        base,
        |c| c.name.to_ascii_lowercase(),
        |p, s, b| EiconCategory {
            name: p.name.clone(),
            eicons: merge_ordered_ci(&p.eicons, &s.eicons, b.map_or(&[], |c| c.eicons.as_slice())),
            mosaics: merge_ordered_ci(
                &p.mosaics,
                &s.mosaics,
                b.map_or(&[], |c| c.mosaics.as_slice()),
            ),
        },
    );

    // Keep category mosaic memberships aligned with the merged saved mosaic list while
    // preserving each category's own order.
    let canonical_mosaics: HashMap<String, &str> = merged_mosaics
        .iter()
        .map(|m| (m.to_ascii_lowercase(), m.as_str()))
        .collect();
    for cat in &mut result {
        let mut seen = std::collections::HashSet::new();
        cat.mosaics = cat
            .mosaics
            .iter()
            .filter_map(|m| {
                let key = m.to_ascii_lowercase();
                let canonical = *canonical_mosaics.get(&key)?;
                seen.insert(key).then(|| canonical.to_owned())
            })
            .collect();
    }
    result
}

pub(super) fn merge_channel_groups(
    primary: &[ChannelGroup],
    secondary: &[ChannelGroup],
    base: &[ChannelGroup],
) -> Vec<ChannelGroup> {
    let mut groups = merge_records(
        primary,
        secondary,
        base,
        |g| g.id.as_str(),
        |p, s, b| ChannelGroup {
            id: p.id.clone(),
            name: b.map_or_else(
                || p.name.clone(),
                |g| merge_scalar(&p.name, &s.name, &g.name),
            ),
            collapsed: b.map_or(p.collapsed, |g| {
                merge_scalar(&p.collapsed, &s.collapsed, &g.collapsed)
            }),
            channels: merge_ordered_ci(
                &p.channels,
                &s.channels,
                b.map_or(&[], |g| g.channels.as_slice()),
            ),
        },
    );

    // Moving an item changes one assignment, even when two different
    // folders gained it. None is also a choice (move out of a folder).
    fn assignments(groups: &[ChannelGroup]) -> HashMap<String, &str> {
        let mut map = HashMap::new();
        for group in groups {
            for item in &group.channels {
                map.entry(item.to_ascii_lowercase())
                    .or_insert(group.id.as_str());
            }
        }
        map
    }
    let p = assignments(primary);
    let s = assignments(secondary);
    let b = assignments(base);
    let mut seen = std::collections::HashSet::new();
    for group in &mut groups {
        group.channels.retain(|item| {
            let key = item.to_ascii_lowercase();
            let chosen = if p.get(&key) == b.get(&key) {
                s.get(&key)
            } else {
                p.get(&key)
            };
            chosen.copied() == Some(group.id.as_str()) && seen.insert(key)
        });
    }
    groups
}

pub(super) fn merge_ads(
    primary: &[AdEntry],
    secondary: &[AdEntry],
    base: &[AdEntry],
) -> Vec<AdEntry> {
    merge_records(
        primary,
        secondary,
        base,
        |a| a.id.as_str(),
        |p, s, b| AdEntry {
            id: p.id.clone(),
            disabled: b.map_or(p.disabled, |a| {
                merge_scalar(&p.disabled, &s.disabled, &a.disabled)
            }),
            tags: merge_ordered_ci(&p.tags, &s.tags, b.map_or(&[], |a| a.tags.as_slice())),
            content: b.map_or_else(
                || p.content.clone(),
                |a| merge_scalar(&p.content, &s.content, &a.content),
            ),
        },
    )
}

pub(super) fn merge_ad_campaigns(
    primary: &[SavedAdCampaign],
    secondary: &[SavedAdCampaign],
    base: &[SavedAdCampaign],
) -> Vec<SavedAdCampaign> {
    merge_records(
        primary,
        secondary,
        base,
        |c| c.id.as_str(),
        |p, s, b| SavedAdCampaign {
            id: p.id.clone(),
            name: b.map_or_else(
                || p.name.clone(),
                |c| merge_scalar(&p.name, &s.name, &c.name),
            ),
            use_specific_ads: b.map_or(p.use_specific_ads, |c| {
                merge_scalar(
                    &p.use_specific_ads,
                    &s.use_specific_ads,
                    &c.use_specific_ads,
                )
            }),
            tags: merge_ordered_ci(&p.tags, &s.tags, b.map_or(&[], |c| c.tags.as_slice())),
            ad_ids: merge_ordered_exact(
                &p.ad_ids,
                &s.ad_ids,
                b.map_or(&[], |c| c.ad_ids.as_slice()),
            ),
            channels: merge_ordered_ci(
                &p.channels,
                &s.channels,
                b.map_or(&[], |c| c.channels.as_slice()),
            ),
            random_order: b.map_or(p.random_order, |c| {
                merge_scalar(&p.random_order, &s.random_order, &c.random_order)
            }),
            timeout_mins: b.map_or(p.timeout_mins, |c| {
                merge_scalar(&p.timeout_mins, &s.timeout_mins, &c.timeout_mins)
            }),
            interval_mins: b.map_or(p.interval_mins, |c| {
                merge_scalar(&p.interval_mins, &s.interval_mins, &c.interval_mins)
            }),
        },
    )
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

pub(super) fn merge_custom_themes(
    primary: &[CustomTheme],
    secondary: &[CustomTheme],
    base: &[CustomTheme],
) -> Vec<CustomTheme> {
    let empty_colors = BTreeMap::new();
    merge_records(
        primary,
        secondary,
        base,
        |t| t.name.to_ascii_lowercase(),
        |p, s, b| CustomTheme {
            name: p.name.clone(),
            base: b.map_or(p.base, |t| merge_scalar(&p.base, &s.base, &t.base)),
            colors: merge_map_3way(&p.colors, &s.colors, b.map_or(&empty_colors, |t| &t.colors)),
        },
    )
}

pub(super) fn merge_visualiser_chars(
    primary: &[SavedVisualiserCharacter],
    secondary: &[SavedVisualiserCharacter],
    base: &[SavedVisualiserCharacter],
) -> Vec<SavedVisualiserCharacter> {
    merge_records(
        primary,
        secondary,
        base,
        |c| c.name.to_ascii_lowercase(),
        |p, s, b| {
            if b == Some(p) {
                s.clone()
            } else {
                p.clone()
            }
        },
    )
}
