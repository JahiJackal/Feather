use super::*;

/// Execute an import of a Horizon Backup `.zip` archive into Horizon-RS's `LogStore` & `SettingsStore`.
/// Supports both Horizon v2 JSON-log backups and v1 raw binary-log backups.
pub fn import_horizon_backup(
    zip_path: &Path,
    options: &BackupImportOptions,
    log_store: &LogStore,
    settings_store: &SettingsStore,
    general: &mut GeneralSettings,
) -> Result<BackupImportReport, BackupError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut report = BackupImportReport::default();

    // First pass: read `conversation-names.json` and `.idx` display names per character
    let mut conv_names: HashMap<String, HashMap<String, String>> = HashMap::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(norm) = normalize_zip_path(entry.name()) else {
            continue;
        };
        if let Some(rest) = norm.strip_prefix("characters/") {
            let mut parts = rest.splitn(3, '/');
            let Some(char_name) = parts.next() else {
                continue;
            };
            let Some(category) = parts.next() else {
                continue;
            };
            let sub = parts.next().unwrap_or("");

            if category == "conversation-names.json" {
                let mut s = String::new();
                if entry.read_to_string(&mut s).is_ok() {
                    if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&s) {
                        conv_names
                            .entry(char_name.to_string())
                            .or_default()
                            .extend(map);
                    }
                }
            } else if category == "logs" && sub.ends_with(".idx") {
                let key = sub.trim_end_matches(".idx").to_string();
                let mut bytes = Vec::new();
                if entry.read_to_end(&mut bytes).is_ok() {
                    if let Some(name) = read_index_header_name(&bytes) {
                        conv_names
                            .entry(char_name.to_string())
                            .or_default()
                            .insert(key, name);
                    }
                }
            }
        }
    }

    let mut imported_chars: HashSet<String> = HashSet::new();
    let mut modified_char_settings: HashMap<String, crate::CharacterSettings> = HashMap::new();
    let mut has_native_general = false;
    let mut native_char_settings_present: HashSet<String> = HashSet::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            if let Some(norm) = normalize_zip_path(entry.name()) {
                if norm == "fchat_rs_general_settings.json" {
                    has_native_general = true;
                } else if let Some(rest) = norm.strip_prefix("characters/") {
                    let mut parts = rest.splitn(3, '/');
                    if let (Some(ch), Some("fchat_rs_settings.json")) = (parts.next(), parts.next())
                    {
                        native_char_settings_present.insert(ch.to_string());
                    }
                }
            }
        }
    }

    // Second pass: extract logs and settings
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(norm) = normalize_zip_path(entry.name()) else {
            continue;
        };

        // Root general settings (`fchat_rs_general_settings.json` from F-Chat RS or `settings` from Horizon)
        if norm == "fchat_rs_general_settings.json" && options.include_general_settings {
            let mut s = String::new();
            if entry.read_to_string(&mut s).is_ok() {
                if let Ok(mut restored) = serde_json::from_str::<GeneralSettings>(&s) {
                    // A backup may come from another machine. Keep the viewer and
                    // future appends on the same local store used by this restore.
                    restored.custom_log_dir.clone_from(&general.custom_log_dir);
                    let keep_last_auto = general.auto_backup.last_backup_unix;
                    *general = restored;
                    if general.auto_backup.last_backup_unix.is_none() {
                        general.auto_backup.last_backup_unix = keep_last_auto;
                    }
                    report.general_settings_imported = true;
                }
            }
            continue;
        }

        if norm == "settings" && options.include_general_settings && !has_native_general {
            let mut s = String::new();
            if entry.read_to_string(&mut s).is_ok() {
                if let Ok(val) = serde_json::from_str::<Value>(&s) {
                    apply_horizon_general_settings(&val, general);
                    report.general_settings_imported = true;
                }
            }
            continue;
        }

        let Some(rest) = norm.strip_prefix("characters/") else {
            continue;
        };
        let mut parts = rest.splitn(3, '/');
        let Some(char_name) = parts.next() else {
            continue;
        };
        let Some(category) = parts.next() else {
            continue;
        };
        let sub = parts.next().unwrap_or("");

        // Horizon global chat settings live under `characters/_/settings/settings`
        if char_name == "_" {
            if category == "settings" && sub == "settings" && options.include_general_settings {
                let mut s = String::new();
                if entry.read_to_string(&mut s).is_ok() {
                    if let Ok(val) = serde_json::from_str::<Value>(&s) {
                        apply_horizon_global_chat_settings(&val, general);
                        report.general_settings_imported = true;
                    }
                }
            }
            continue;
        }

        if !options.selected_characters.contains(char_name) {
            continue;
        }

        match category {
            "drafts.txt" if sub.is_empty() && options.include_drafts => {
                let mut bytes = Vec::new();
                match entry
                    .read_to_end(&mut bytes)
                    .and_then(|_| settings_store.import_drafts(char_name, &bytes))
                {
                    Ok(count) => {
                        report.drafts_imported += count;
                        imported_chars.insert(char_name.to_owned());
                    }
                    Err(err) => report
                        .warnings
                        .push(format!("Drafts for {char_name} — {err}")),
                }
            }
            "fchat_rs_settings.json" => {
                let mut s = String::new();
                if entry.read_to_string(&mut s).is_ok() {
                    if let Ok(src) = serde_json::from_str::<crate::CharacterSettings>(&s) {
                        if options.include_drafts && !src.imported_drafts.is_empty() {
                            match settings_store
                                .import_pending_drafts(char_name, &src.imported_drafts)
                            {
                                Ok(count) => {
                                    report.drafts_imported += count;
                                    imported_chars.insert(char_name.to_owned());
                                }
                                Err(err) => report
                                    .warnings
                                    .push(format!("Drafts for {char_name} — {err}")),
                            }
                        }
                        let any_selected = options.include_character_settings
                            || options.include_pinned
                            || options.include_ads
                            || options.include_eicons
                            || options.include_recents
                            || options.include_hidden;
                        if any_selected {
                            let cs = modified_char_settings
                                .entry(char_name.to_string())
                                .or_insert_with(|| settings_store.load_character(char_name));
                            if options.include_character_settings {
                                cs.channel_order = src.channel_order;
                                cs.private_order = src.private_order;
                                cs.channel_groups = src.channel_groups;
                                cs.pm_groups = src.pm_groups;
                                cs.channel_modes = src.channel_modes;
                                cs.channel_member_sorts = src.channel_member_sorts;
                                cs.conversation_settings = src.conversation_settings;
                                cs.status_history = src.status_history;
                                cs.status_pins = src.status_pins;
                                cs.highlight_words = src.highlight_words;
                                cs.highlight_users = src.highlight_users;
                            }
                            if options.include_pinned {
                                cs.pinned_channels = src.pinned_channels;
                                cs.pinned_private = src.pinned_private;
                            }
                            if options.include_ads {
                                cs.ads = src.ads;
                                // Older native backups omit campaign presets entirely.
                                if !src.ad_campaigns.is_empty() {
                                    cs.ad_campaigns = src.ad_campaigns;
                                }
                            }
                            if options.include_eicons {
                                cs.favorite_eicons = src.favorite_eicons;
                                cs.recent_eicons = src.recent_eicons;
                                cs.eicon_usage = src.eicon_usage;
                                cs.eicon_usage_sources = src.eicon_usage_sources;
                            }
                            if options.include_recents {
                                cs.recent_private = src.recent_private;
                                cs.recent_channels = src.recent_channels;
                            }
                            if options.include_hidden {
                                cs.hidden_users = src.hidden_users;
                            }
                            imported_chars.insert(char_name.to_string());
                            report.settings_updated += 1;
                        }
                    }
                }
            }
            "logs" if options.include_logs => {
                if sub.is_empty() || sub.ends_with(".idx") || is_filesystem_artifact(sub) {
                    continue;
                }
                let mut raw = Vec::new();
                if let Err(e) = entry.read_to_end(&mut raw) {
                    report.warnings.push(format!("Could not read {norm}: {e}"));
                    continue;
                }

                let (conv_key, parsed_name, imported_records) =
                    if let Some(stripped) = sub.strip_suffix(".json") {
                        match parse_json_log_bytes(&raw) {
                            Some((name, recs)) => (stripped.to_string(), name, recs),
                            None => {
                                report
                                    .warnings
                                    .push(format!("Skipped invalid JSON log: {norm}"));
                                continue;
                            }
                        }
                    } else {
                        let recs = match log_restore::validated_records(&raw) {
                            Ok(records) => records,
                            Err(err) => {
                                report.warnings.push(format!("Skipped {norm}: {err}"));
                                continue;
                            }
                        };
                        (sub.to_string(), None, recs)
                    };

                if imported_records.is_empty() {
                    continue;
                }

                let display_name =
                    parsed_name.or_else(|| conv_names.get(char_name)?.get(&conv_key).cloned());
                match log_restore::restore(
                    &log_store.logs_dir(char_name),
                    &conv_key,
                    display_name,
                    log_restore::Source::Archive(imported_records),
                    options.merge_logs,
                ) {
                    Ok(count) => {
                        imported_chars.insert(char_name.to_string());
                        report.log_conversations_imported += 1;
                        report.log_messages_imported += count;
                    }
                    Err(e) => {
                        report
                            .warnings
                            .push(format!("Failed writing log {char_name}/{conv_key}: {e}"));
                    }
                }
            }
            "settings" if !native_char_settings_present.contains(char_name) => {
                let mut s = String::new();
                if entry.read_to_string(&mut s).is_err() {
                    continue;
                }
                let Ok(val) = serde_json::from_str::<Value>(&s) else {
                    continue;
                };
                let cs = modified_char_settings
                    .entry(char_name.to_string())
                    .or_insert_with(|| settings_store.load_character(char_name));

                let applied = apply_character_setting(cs, sub, &val, options);
                if applied {
                    imported_chars.insert(char_name.to_string());
                    report.settings_updated += 1;
                }
            }
            _ => {}
        }
    }

    for (char_name, cs) in modified_char_settings {
        settings_store.save_character(&char_name, &cs);
    }
    if report.general_settings_imported {
        settings_store.save_general(general)?;
    }
    report.characters_imported = imported_chars.len();

    Ok(report)
}

fn parse_json_log_bytes(raw: &[u8]) -> Option<(Option<String>, Vec<LogRecord>)> {
    let text = std::str::from_utf8(raw).ok()?;
    let (name, msgs) = if let Ok(arr) = serde_json::from_str::<Vec<JsonLogMessage>>(text) {
        (None, arr)
    } else if let Ok(obj) = serde_json::from_str::<JsonLogObject>(text) {
        (obj.name, obj.messages)
    } else {
        return None;
    };

    if msgs.iter().any(|m| {
        u32::try_from(m.time).is_err() || m.msg_type != LogMessageType::from_u8(m.msg_type) as u8
    }) {
        return None;
    }
    let records = msgs
        .into_iter()
        .map(|m| LogRecord {
            time: Utc
                .timestamp_opt(m.time, 0)
                .single()
                .unwrap_or_else(Utc::now),
            msg_type: LogMessageType::from_u8(m.msg_type),
            sender: m.sender,
            text: m.text,
        })
        .collect();
    Some((name, records))
}
