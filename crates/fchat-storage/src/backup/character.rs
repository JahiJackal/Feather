use super::*;

pub(super) fn apply_character_setting(
    cs: &mut crate::CharacterSettings,
    sub: &str,
    val: &Value,
    options: &BackupImportOptions,
) -> bool {
    let mut applied = false;
    match sub {
        "pinned" if options.include_pinned => {
            if let Some(chans) = val.get("channels").and_then(Value::as_array) {
                for c in chans.iter().filter_map(Value::as_str) {
                    if !cs.pinned_channels.iter().any(|x| x.eq_ignore_ascii_case(c)) {
                        cs.pinned_channels.push(c.to_string());
                    }
                }
                applied = true;
            }
            if let Some(privs) = val.get("private").and_then(Value::as_array) {
                for p in privs.iter().filter_map(Value::as_str) {
                    if !cs.pinned_private.iter().any(|x| x.eq_ignore_ascii_case(p)) {
                        cs.pinned_private.push(p.to_string());
                    }
                }
                applied = true;
            }
        }
        "channelGroups" if options.include_pinned || options.include_character_settings => {
            if let Some(arr) = val.get("groups").unwrap_or(val).as_array() {
                for item in arr {
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Group")
                        .to_string();
                    let id = item
                        .get("id")
                        .and_then(Value::as_str)
                        .map(String::from)
                        .unwrap_or_else(|| Uuid::new_v4().to_string());
                    let collapsed = item
                        .get("collapsed")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let mut channels: Vec<String> = item
                        .get("channels")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(assignments) = val.get("assignments").and_then(Value::as_object) {
                        for (channel, group) in assignments {
                            if group.as_str() == Some(&id) && !channels.contains(channel) {
                                channels.push(channel.clone());
                            }
                        }
                    }
                    if let Some(group) = cs
                        .channel_groups
                        .iter_mut()
                        .find(|g| g.id == id || g.name == name)
                    {
                        for channel in channels {
                            if !group.channels.contains(&channel) {
                                group.channels.push(channel);
                            }
                        }
                    } else {
                        cs.channel_groups.push(ChannelGroup {
                            id,
                            name,
                            collapsed,
                            channels,
                        });
                    }
                }
                applied = true;
            }
        }
        "favoriteEIcons" if options.include_eicons => {
            // Horizon stores pinned eicons as a JSON object `{ "eicon": true, ... }`
            // (its favorites list is `Object.keys(favoriteEIcons)`). Feather's own
            // export previously wrote a plain JSON array, so accept both shapes.
            if let Some(arr) = val.as_array() {
                for e in arr.iter().filter_map(Value::as_str) {
                    if !cs.favorite_eicons.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                        cs.favorite_eicons.push(e.to_string());
                    }
                }
                applied = true;
            } else if let Some(obj) = val.as_object() {
                for (name, v) in obj {
                    // Every key is a favorite; skip any explicitly `false` marker
                    // defensively in case Horizon ever stores unpinned entries.
                    if v.as_bool() == Some(false) {
                        continue;
                    }
                    if !cs
                        .favorite_eicons
                        .iter()
                        .any(|x| x.eq_ignore_ascii_case(name))
                    {
                        cs.favorite_eicons.push(name.clone());
                    }
                }
                applied = true;
            }
        }
        "recentEIcons" if options.include_eicons => {
            if let Some(arr) = val.as_array() {
                for e in arr.iter().filter_map(Value::as_str) {
                    if !cs.recent_eicons.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                        cs.recent_eicons.push(e.to_string());
                    }
                }
                cs.recent_eicons.truncate(30);
                applied = true;
            }
        }
        "recent" if options.include_recents => {
            if let Some(arr) = val.as_array() {
                for r in arr
                    .iter()
                    .filter_map(|item| item.get("character").unwrap_or(item).as_str())
                {
                    if !cs.recent_private.iter().any(|x| x.eq_ignore_ascii_case(r)) {
                        cs.recent_private.push(r.to_string());
                    }
                }
                cs.recent_private.truncate(50);
                applied = true;
            }
        }
        "recentChannels" if options.include_recents => {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    let pair = if let Some(s) = item.as_str() {
                        Some((s.to_string(), s.to_string()))
                    } else {
                        item.get("channel")
                            .or_else(|| item.get("id"))
                            .and_then(Value::as_str)
                            .map(|id| {
                                let name = item.get("name").and_then(Value::as_str).unwrap_or(id);
                                (id.to_string(), name.to_string())
                            })
                    };
                    if let Some((id, name)) = pair {
                        if !cs
                            .recent_channels
                            .iter()
                            .any(|(x, _)| x.eq_ignore_ascii_case(&id))
                        {
                            cs.recent_channels.push((id, name));
                        }
                    }
                }
                cs.recent_channels.truncate(50);
                applied = true;
            }
        }
        "hiddenUsers" if options.include_hidden => {
            if let Some(arr) = val.as_array() {
                for u in arr.iter().filter_map(Value::as_str) {
                    if !cs.hidden_users.iter().any(|x| x.eq_ignore_ascii_case(u)) {
                        cs.hidden_users.push(u.to_string());
                    }
                }
                applied = true;
            }
        }
        "ads" if options.include_ads || options.include_character_settings => {
            if let Some(arr) = val.as_array() {
                for item in arr {
                    let content = item
                        .get("content")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    if content.is_empty() {
                        continue;
                    }
                    if cs.ads.iter().any(|a| a.content.trim() == content) {
                        continue;
                    }
                    let disabled = item
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let tags: Vec<String> = item
                        .get("tags")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .map(String::from)
                                .collect()
                        })
                        .filter(|v: &Vec<String>| !v.is_empty())
                        .unwrap_or_else(|| vec!["default".into()]);
                    cs.ads.push(AdEntry {
                        id: Uuid::new_v4().to_string(),
                        disabled,
                        tags,
                        content,
                    });
                }
                applied = true;
            }
        }
        "conversationSettings" if options.include_character_settings => {
            if let Some(map) = val.as_object() {
                for (key, data) in map {
                    if data.is_object() {
                        cs.conversation_settings
                            .entry(key.to_lowercase())
                            .or_insert_with(|| conversation(data));
                    }
                }
                applied = true;
            }
        }
        "modes" if options.include_character_settings => {
            if let Some(obj) = val.as_object() {
                for (k, v) in obj {
                    if let Some(ms) = v.as_str() {
                        cs.channel_modes
                            .entry(fchat_protocol::channel_conv_key(k))
                            .or_insert_with(|| ChannelMode::from_protocol_str(ms));
                    }
                }
                applied = true;
            }
        }
        "statusHistory" if options.include_character_settings => {
            if let Some(arr) = val.as_array() {
                for st in arr.iter().filter_map(Value::as_str) {
                    if !cs.status_history.iter().any(|x| x == st) {
                        cs.status_history.push(st.to_string());
                    }
                }
                cs.status_history.truncate(25);
                applied = true;
            }
        }
        "statusPins" if options.include_character_settings => {
            if let Some(arr) = val.as_array() {
                for st in arr.iter().filter_map(Value::as_str) {
                    if !cs.status_pins.iter().any(|x| x == st) {
                        cs.status_pins.push(st.to_string());
                    }
                }
                applied = true;
            }
        }
        "settings" if options.include_character_settings => {
            if let Some(arr) = val.get("highlightWords").and_then(Value::as_array) {
                for w in arr.iter().filter_map(Value::as_str) {
                    if !cs.highlight_words.iter().any(|x| x.eq_ignore_ascii_case(w)) {
                        cs.highlight_words.push(w.to_string());
                    }
                }
                applied = true;
            }
            if let Some(arr) = val.get("horizonHighlightUsers").and_then(Value::as_array) {
                for u in arr.iter().filter_map(Value::as_str) {
                    if !cs.highlight_users.iter().any(|x| x.eq_ignore_ascii_case(u)) {
                        cs.highlight_users.push(u.to_string());
                    }
                }
                applied = true;
            }
        }
        _ => {}
    }

    applied
}

fn conversation(data: &Value) -> crate::ConversationSettings {
    use crate::TriState;
    let flag = |key: &str| match data[key].as_u64() {
        Some(0) => TriState::True,
        Some(1) => TriState::False,
        _ => TriState::Default,
    };
    let strings = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect()
    };
    let ads = &data["adSettings"];
    crate::ConversationSettings {
        notify: flag("notify"),
        highlight: flag("highlight"),
        join_messages: flag("joinMessages"),
        log_messages: flag("logMessages"),
        default_highlights: data["defaultHighlights"].as_bool().unwrap_or(true),
        muted: data["muted"].as_bool().unwrap_or_default(),
        highlight_words: strings(&data["highlightWords"]),
        highlight_users: strings(&data["horizonHighlightUsers"]),
        ad_settings: crate::ChannelAdSettings {
            ads: strings(&ads["ads"]),
            random_order: ads["randomOrder"].as_bool().unwrap_or_default(),
            last_ad_timestamp_ms: ads["lastAdTimestamp"].as_i64().unwrap_or_default(),
        },
        ..Default::default()
    }
}
