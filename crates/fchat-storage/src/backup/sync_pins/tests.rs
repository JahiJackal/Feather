use super::*;
use crate::drafts::{Drafts, SyncDraft};
use crate::{ChannelAdSettings, GeneralSettings, SavedVisualiserCharacter, ThemeKind, TriState};

#[test]
fn first_sync_unions_all_pins_without_losing_data() {
    let mut left = PinsSnapshot {
        pinned_characters: vec!["Alice".into()],
        pinned_eicons: vec!["wave".into()],
        eicon_mosaics: vec!["[eicon]a[/eicon][eicon]b[/eicon]".into()],
        eicon_categories: vec![EiconCategory {
            name: "Favorites".into(),
            eicons: vec!["wave".into()],
            mosaics: vec!["[eicon]a[/eicon][eicon]b[/eicon]".into()],
        }],
        ..Default::default()
    };
    left.characters.insert(
        "Alice".into(),
        CharacterPins {
            pinned_channels: vec!["Frontpage".into()],
            pinned_private: vec!["Bob".into()],
            favorite_eicons: vec!["cat".into()],
            ..Default::default()
        },
    );

    let mut right = PinsSnapshot {
        pinned_characters: vec!["Bob".into()],
        pinned_eicons: vec!["WAVE".into(), "heart".into()],
        eicon_mosaics: vec!["[eicon]c[/eicon][eicon]d[/eicon]".into()],
        eicon_categories: vec![EiconCategory {
            name: "favorites".into(),
            eicons: vec!["heart".into()],
            mosaics: vec!["[eicon]c[/eicon][eicon]d[/eicon]".into()],
        }],
        ..Default::default()
    };
    right.characters.insert(
        "Alice".into(),
        CharacterPins {
            pinned_channels: vec!["Lounge".into()],
            pinned_private: vec!["Carol".into()],
            favorite_eicons: vec!["dog".into()],
            ..Default::default()
        },
    );

    let merged = PinsSnapshot::merge(&left, &right, None);
    assert_eq!(merged.pinned_characters, ["Alice", "Bob"]);
    assert_eq!(merged.pinned_eicons, ["wave", "heart"]);
    assert_eq!(
        merged.eicon_mosaics,
        [
            "[eicon]a[/eicon][eicon]b[/eicon]",
            "[eicon]c[/eicon][eicon]d[/eicon]"
        ]
    );
    assert_eq!(merged.eicon_categories.len(), 1);
    assert_eq!(merged.eicon_categories[0].eicons, ["wave", "heart"]);
    assert_eq!(
        merged.eicon_categories[0].mosaics,
        [
            "[eicon]a[/eicon][eicon]b[/eicon]",
            "[eicon]c[/eicon][eicon]d[/eicon]",
        ]
    );

    let alice = merged.for_character("Alice");
    assert_eq!(alice.pinned_channels, ["Frontpage", "Lounge"]);
    assert_eq!(alice.pinned_private, ["Bob", "Carol"]);
    assert_eq!(alice.favorite_eicons, ["cat", "dog"]);
}

#[test]
fn subsequent_sync_propagates_removals_and_reorders_without_clocks() {
    let base = PinsSnapshot {
        pinned_characters: vec!["Alice".into(), "Bob".into()],
        pinned_eicons: vec!["a".into(), "b".into(), "c".into()],
        ..Default::default()
    };
    // Left unpinned Bob and reordered eicons; right added Carol and removed "a".
    let left = PinsSnapshot {
        pinned_characters: vec!["Alice".into()],
        pinned_eicons: vec!["c".into(), "a".into(), "b".into()],
        ..Default::default()
    };
    let right = PinsSnapshot {
        pinned_characters: vec!["Alice".into(), "Bob".into(), "Carol".into()],
        pinned_eicons: vec!["b".into(), "c".into()],
        ..Default::default()
    };

    let merged_lr = PinsSnapshot::merge(&left, &right, Some(&base));
    assert_eq!(merged_lr.pinned_characters, ["Alice", "Carol"]);
    assert_eq!(merged_lr.pinned_eicons, ["c", "b"]);
}

#[test]
fn category_mosaic_and_eicon_reorders_survive_three_way_merge() {
    let m1 = "[eicon]a1[/eicon][eicon]a2[/eicon]".to_string();
    let m2 = "[eicon]b1[/eicon][eicon]b2[/eicon]".to_string();
    let m3 = "[eicon]c1[/eicon][eicon]c2[/eicon]".to_string();
    let base = PinsSnapshot {
        eicon_mosaics: vec![m1.clone(), m2.clone(), m3.clone()],
        eicon_categories: vec![EiconCategory {
            name: "Fun".into(),
            eicons: vec!["alpha".into(), "beta".into(), "gamma".into()],
            mosaics: vec![m1.clone(), m2.clone(), m3.clone()],
        }],
        ..Default::default()
    };
    // Secondary reordered category eicons and mosaics without changing All's mosaic order.
    let mut right = base.clone();
    right.eicon_categories[0].eicons = vec!["gamma".into(), "alpha".into(), "beta".into()];
    right.eicon_categories[0].mosaics = vec![m3.clone(), m1.clone(), m2.clone()];

    let merged = PinsSnapshot::merge(&base, &right, Some(&base));
    assert_eq!(merged.eicon_mosaics, [m1.clone(), m2.clone(), m3.clone()]);
    assert_eq!(
        merged.eicon_categories[0].eicons,
        ["gamma", "alpha", "beta"]
    );
    assert_eq!(
        merged.eicon_categories[0].mosaics,
        [m3.clone(), m1.clone(), m2.clone()]
    );
}

#[test]
fn merges_extended_global_and_character_state_symmetrically() {
    let mut left = PinsSnapshot {
        vanished_users: vec!["TrollA".into()],
        character_prefixes: [("bob".into(), "VIP".into())].into(),
        highlight_words: vec!["dragon".into()],
        highlight_users: vec!["FriendA".into()],
        disallowed_tags: vec!["spoiler".into()],
        custom_themes: vec![CustomTheme {
            name: "Midnight".into(),
            base: ThemeKind::Dark,
            colors: [("accent".into(), [10, 20, 30, 255])].into(),
        }],
        saved_visualiser_characters: vec![SavedVisualiserCharacter {
            name: "Hero".into(),
            height_cm: Some(180.0),
            ..Default::default()
        }],
        custom_dictionary: vec!["FListWord".into()],
        search_history: vec![SavedSearch {
            genders: vec!["Male".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    left.characters.insert(
        "Alice".into(),
        CharacterPins {
            channel_order: vec!["#frontpage".into()],
            private_order: vec!["bob".into()],
            channel_groups: vec![ChannelGroup {
                id: "g1".into(),
                name: "RP".into(),
                collapsed: false,
                channels: vec!["#room1".into()],
            }],
            pm_groups: vec![ChannelGroup {
                id: "p1".into(),
                name: "Close".into(),
                collapsed: false,
                channels: vec!["bob".into()],
            }],
            status_pins: vec!["Looking for RP".into()],
            status_history: vec!["In scene".into()],
            ads: vec![AdEntry {
                id: "ad1".into(),
                disabled: false,
                tags: vec!["rp".into()],
                content: "Left ad".into(),
            }],
            hidden_users: vec!["HiddenA".into()],
            highlight_words: vec!["magic".into()],
            highlight_users: vec!["PartnerA".into()],
            channel_modes: [("#room1".into(), ChannelMode::Chat)].into(),
            conversation_settings: [(
                "#room1".into(),
                ConversationSettings {
                    muted: true,
                    notify: TriState::False,
                    ad_settings: ChannelAdSettings {
                        ads: vec!["ad1".into()],
                        random_order: true,
                        last_ad_timestamp_ms: 1000,
                    },
                    ..Default::default()
                },
            )]
            .into(),
            recent_eicons: vec!["wave".into()],
            eicon_usage: vec![("wave".into(), 5), ("smile".into(), 2)],
            drafts: [(
                "bob".into(),
                SyncDraft {
                    message: "Hey Bob".into(),
                    ad: String::new(),
                },
            )]
            .into(),
            ..Default::default()
        },
    );

    let mut right = PinsSnapshot {
        vanished_users: vec!["TrollB".into()],
        character_prefixes: [("carol".into(), "★".into())].into(),
        highlight_words: vec!["wolf".into()],
        highlight_users: vec!["FriendB".into()],
        disallowed_tags: vec!["big".into()],
        custom_themes: vec![CustomTheme {
            name: "Sunset".into(),
            base: ThemeKind::Dracula,
            colors: [("bg".into(), [40, 20, 20, 255])].into(),
        }],
        saved_visualiser_characters: vec![SavedVisualiserCharacter {
            name: "Giant".into(),
            height_cm: Some(250.0),
            ..Default::default()
        }],
        custom_dictionary: vec!["MacWord".into()],
        search_history: vec![SavedSearch {
            genders: vec!["Female".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    right.characters.insert(
        "Alice".into(),
        CharacterPins {
            channel_order: vec!["#lounge".into()],
            private_order: vec!["carol".into()],
            channel_groups: vec![ChannelGroup {
                id: "g1".into(),
                name: "RP".into(),
                collapsed: false,
                channels: vec!["#room2".into()],
            }],
            pm_groups: vec![ChannelGroup {
                id: "p2".into(),
                name: "New".into(),
                collapsed: true,
                channels: vec!["carol".into()],
            }],
            status_pins: vec!["Open for PMs".into()],
            status_history: vec!["Busy".into()],
            ads: vec![AdEntry {
                id: "ad2".into(),
                disabled: false,
                tags: vec!["casual".into()],
                content: "Right ad".into(),
            }],
            hidden_users: vec!["HiddenB".into()],
            highlight_words: vec!["quest".into()],
            highlight_users: vec!["PartnerB".into()],
            channel_modes: [("#room2".into(), ChannelMode::Ads)].into(),
            conversation_settings: [(
                "#room1".into(),
                ConversationSettings {
                    muted: true,
                    notify: TriState::False,
                    ad_settings: ChannelAdSettings {
                        ads: vec!["ad2".into()],
                        random_order: true,
                        last_ad_timestamp_ms: 2500,
                    },
                    ..Default::default()
                },
            )]
            .into(),
            recent_eicons: vec!["heart".into()],
            eicon_usage: vec![("wave".into(), 3), ("heart".into(), 4)],
            drafts: [(
                "#room1".into(),
                SyncDraft {
                    message: String::new(),
                    ad: "Looking for scene".into(),
                },
            )]
            .into(),
            ..Default::default()
        },
    );

    let merged = PinsSnapshot::merge(&left, &right, None);
    assert_eq!(merged.vanished_users, ["TrollA", "TrollB"]);
    assert_eq!(merged.character_prefixes.len(), 2);
    assert_eq!(merged.highlight_words, ["dragon", "wolf"]);
    assert_eq!(merged.highlight_users, ["FriendA", "FriendB"]);
    assert_eq!(merged.disallowed_tags, ["spoiler", "big"]);
    assert_eq!(merged.custom_themes.len(), 2);
    assert_eq!(merged.saved_visualiser_characters.len(), 2);
    assert_eq!(merged.custom_dictionary, ["FListWord", "MacWord"]);
    assert_eq!(merged.search_history.len(), 2);

    let alice = merged.for_character("Alice");
    assert_eq!(alice.channel_order, ["#frontpage", "#lounge"]);
    assert_eq!(alice.private_order, ["bob", "carol"]);
    assert_eq!(alice.channel_groups.len(), 1);
    assert_eq!(alice.channel_groups[0].channels, ["#room1", "#room2"]);
    assert_eq!(alice.pm_groups.len(), 2);
    assert_eq!(alice.status_pins, ["Looking for RP", "Open for PMs"]);
    assert_eq!(alice.status_history, ["In scene", "Busy"]);
    assert_eq!(alice.ads.len(), 2);
    assert_eq!(alice.hidden_users, ["HiddenA", "HiddenB"]);
    assert_eq!(alice.highlight_words, ["magic", "quest"]);
    assert_eq!(alice.highlight_users, ["PartnerA", "PartnerB"]);
    assert_eq!(alice.channel_modes.len(), 2);
    assert_eq!(
        alice.conversation_settings["#room1"].ad_settings.ads,
        ["ad1", "ad2"]
    );
    assert_eq!(
        alice.conversation_settings["#room1"]
            .ad_settings
            .last_ad_timestamp_ms,
        2500
    );
    assert_eq!(alice.recent_eicons, ["wave", "heart"]);
    // First sync accumulates counts from empty base: wave 5+3=8, heart 4, smile 2
    assert_eq!(
        alice.eicon_usage,
        [
            ("wave".to_string(), 8),
            ("heart".to_string(), 4),
            ("smile".to_string(), 2)
        ]
    );
    assert_eq!(alice.drafts["bob"].message, "Hey Bob");
    assert_eq!(alice.drafts["#room1"].ad, "Looking for scene");

    // Subsequent sync: eicon usage adds deltas without double counting,
    // and deleting a prefix / clearing a draft propagates.
    let mut left2 = merged.clone();
    left2.character_prefixes.remove("carol");
    left2.characters.get_mut("Alice").unwrap().eicon_usage = vec![
        ("wave".into(), 10), // +2 on left
        ("heart".into(), 4),
        ("smile".into(), 2),
    ];
    left2
        .characters
        .get_mut("Alice")
        .unwrap()
        .drafts
        .remove("bob");

    let mut right2 = merged.clone();
    right2.characters.get_mut("Alice").unwrap().eicon_usage = vec![
        ("wave".into(), 9), // +1 on right
        ("heart".into(), 4),
        ("smile".into(), 2),
    ];

    let merged2 = PinsSnapshot::merge(&left2, &right2, Some(&merged));
    assert!(!merged2.character_prefixes.contains_key("carol"));
    assert_eq!(merged2.character_prefixes.get("bob").unwrap(), "VIP");
    let alice2 = merged2.for_character("Alice");
    assert_eq!(alice2.eicon_usage[0], ("wave".to_string(), 11)); // 8 + 2 + 1
    assert!(!alice2.drafts.contains_key("bob"));
    assert_eq!(alice2.drafts["#room1"].ad, "Looking for scene");
}

#[test]
fn apply_preserves_unrelated_settings_and_active_custom_theme_index() {
    let dir = tempfile::tempdir().unwrap();
    let store = SettingsStore::new(dir.path());

    let mut gen = GeneralSettings::default();
    gen.font_size = 19.0;
    gen.play_sound = false;
    gen.custom_themes = vec![CustomTheme {
        name: "Mine".into(),
        base: ThemeKind::Dark,
        colors: BTreeMap::new(),
    }];
    gen.active_custom_theme = Some(0);
    store.save_general(&gen).unwrap();

    let mut drafts = Drafts::default();
    drafts.update("bob", "old draft", "");
    store.save_drafts("Alice", &mut drafts).unwrap();

    let prev = PinsSnapshot::read(&store).unwrap();
    let mut next = prev.clone();
    // Insert a peer theme before "Mine" so "Mine" shifts from index 0 to index 1.
    next.custom_themes.insert(
        0,
        CustomTheme {
            name: "PeerTheme".into(),
            base: ThemeKind::Dracula,
            colors: BTreeMap::new(),
        },
    );
    next.custom_dictionary.push("SyncedWord".into());
    next.characters
        .entry("Alice".into())
        .or_default()
        .drafts
        .insert(
            "carol".into(),
            SyncDraft {
                message: "from peer".into(),
                ad: String::new(),
            },
        );
    next.characters
        .get_mut("Alice")
        .unwrap()
        .drafts
        .remove("bob");

    assert!(next.apply(&store, &prev).unwrap());

    let loaded = store.load_general();
    assert_eq!(loaded.font_size, 19.0);
    assert!(!loaded.play_sound);
    assert_eq!(loaded.custom_themes.len(), 2);
    // Active theme index followed "Mine" to index 1!
    assert_eq!(loaded.active_custom_theme, Some(1));
    assert_eq!(loaded.custom_dictionary, ["SyncedWord"]);

    let loaded_drafts = store.load_drafts("Alice").unwrap().to_sync_map();
    assert!(!loaded_drafts.contains_key("bob"));
    assert_eq!(loaded_drafts["carol"].message, "from peer");
}

#[test]
fn folder_moves_choose_one_destination_including_ungrouped() {
    fn groups(folder: Option<&str>, item: &str) -> Vec<ChannelGroup> {
        ["old", "other", "mine"]
            .into_iter()
            .map(|id| ChannelGroup {
                id: id.into(),
                name: id.into(),
                collapsed: false,
                channels: if folder == Some(id) {
                    vec![item.into()]
                } else {
                    vec![]
                },
            })
            .collect()
    }
    for item in ["#Frontpage", "Bob"] {
        let base = groups(Some("old"), item);
        let mine = groups(Some("mine"), item);
        let other = groups(Some("other"), &item.to_ascii_lowercase());
        let none = groups(None, item);
        assert_eq!(merge_channel_groups(&mine, &other, &base), mine);
        assert_eq!(merge_channel_groups(&mine, &other, &[]), mine);
        assert_eq!(merge_channel_groups(&base, &other, &base), other);
        assert_eq!(merge_channel_groups(&none, &other, &base), none);
        let mut duplicate = base.clone();
        duplicate[1].channels.push(item.to_ascii_lowercase());
        assert_eq!(merge_channel_groups(&duplicate, &duplicate, &[]), base);
    }
}

#[test]
fn old_usage_baseline_and_late_ui_increments_are_counted_once() {
    let mut old = CharacterPins::default();
    old.eicon_usage = vec![("wave".into(), 5)];
    let mut one = old.clone();
    one.eicon_usage[0].1 += 1;
    let mut two = one.clone();
    assert_eq!(
        CharacterPins::merge_settings(&one, &two, &old).eicon_usage[0].1,
        7
    );
    let before = one.clone();
    usage::attribute(&mut one, Some(&old), "one");
    usage::attribute(&mut two, Some(&old), "two");
    let result = CharacterPins::merge_settings(&one, &two, &old);
    assert_eq!(result.eicon_usage[0].1, 7);
    let retry = CharacterPins::merge_settings(&result, &two, &old);
    assert_eq!(retry, result);
    let mut live = before.clone();
    live.eicon_usage[0].1 += 1;
    let mut merged = CharacterPins::merge_settings(&live, &result, &before);
    assert_eq!(merged.eicon_usage[0].1, 8);
    usage::attribute(&mut merged, Some(&result), "one");
    assert_eq!(merged.eicon_usage_sources["one"]["wave"], 2);
}

#[test]
fn restored_counters_with_distinct_origins_outweigh_a_stale_pair_checkpoint() {
    let mut left = CharacterPins::default();
    left.eicon_usage.push(("wave".into(), 3));
    let mut right = left.clone();
    usage::attribute(&mut left, None, "one");
    usage::attribute(&mut right, None, "two");
    let merged = CharacterPins::merge_settings(&left, &right, &left);
    assert_eq!(merged.eicon_usage[0].1, 6);
    assert_eq!(merged, CharacterPins::merge_settings(&right, &left, &left));
}

/// 22-D & 22-K: Legacy peer without ad_campaigns support preserves local presets across
/// two syncs with matching checkpoint hashes; upgrading the peer propagates presets and
/// later explicit deletion works between capable peers.
#[test]
fn acceptance_22k_legacy_peer_preserves_presets_and_upgrade_enables_explicit_delete() {
    use crate::SavedAdCampaign;

    let preset = SavedAdCampaign {
        id: "preset-1".into(),
        name: "Evening".into(),
        use_specific_ads: true,
        tags: vec![],
        ad_ids: vec!["ad-1".into()],
        channels: vec!["Frontpage".into()],
        random_order: false,
        timeout_mins: 180,
        interval_mins: 15,
    };

    let mut modern = PinsSnapshot {
        supports_ad_campaigns: true,
        ..Default::default()
    };
    modern.characters.insert(
        "Aster".into(),
        CharacterPins {
            pinned_channels: vec!["Frontpage".into()],
            ads: vec![AdEntry {
                id: "ad-1".into(),
                disabled: false,
                tags: vec!["rp".into()],
                content: "My ad".into(),
            }],
            ad_campaigns: vec![preset.clone()],
            ..Default::default()
        },
    );

    // Legacy 0.20 peer has no supports_ad_campaigns and no ad_campaigns.
    let mut legacy = PinsSnapshot::default();
    legacy.characters.insert(
        "Aster".into(),
        CharacterPins {
            pinned_channels: vec!["Frontpage".into()],
            ..Default::default()
        },
    );

    // Sync 1 with legacy peer: local preset preserved, campaigns_unsupported flagged,
    // baseline omits ad_campaigns so both sides compute identical checkpoint hashes.
    let base0 = SyncBaseline::default();
    let m1 = base0.merge(&modern, &legacy, true);
    assert!(m1.campaigns_unsupported);
    assert_eq!(m1.desired.for_character("Aster").ad_campaigns, vec![preset.clone()]);

    // Legacy side's baseline (without ad_campaigns support) matches modern's baseline hash.
    let legacy_base1 = base0.merge(&legacy, &modern, false).baseline;
    assert_eq!(m1.baseline.hash().unwrap(), legacy_base1.hash().unwrap());

    // Sync 2 with the same legacy peer: still preserved, no false deletion.
    let m2 = m1.baseline.merge(&m1.desired, &legacy, true);
    assert!(m2.campaigns_unsupported);
    assert_eq!(m2.desired.for_character("Aster").ad_campaigns, vec![preset.clone()]);

    // Peer upgrades to 0.22+ (sets supports_ad_campaigns = true, still empty locally).
    let mut upgraded = legacy.clone();
    upgraded.supports_ad_campaigns = true;
    let m3 = m2.baseline.merge(&m2.desired, &upgraded, true);
    assert!(!m3.campaigns_unsupported);
    assert_eq!(
        m3.desired.for_character("Aster").ad_campaigns,
        vec![preset.clone()],
        "earlier omission by legacy peer must not delete preset after upgrade"
    );

    // Now both peers are capable and have preset-1 in the baseline.
    // Modern explicitly deletes its last preset -> deletion propagates!
    let mut deleted_local = m3.desired.clone();
    deleted_local
        .characters
        .get_mut("Aster")
        .unwrap()
        .ad_campaigns
        .clear();
    let m4 = m3.baseline.merge(&deleted_local, &m3.desired, true);
    assert!(!m4.campaigns_unsupported);
    assert!(m4.desired.for_character("Aster").ad_campaigns.is_empty());
}
