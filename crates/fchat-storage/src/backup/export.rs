use super::*;

/// Export selected settings and chat logs into a compressed, atomic F-Chat RS `.zip` backup archive.
pub fn export_backup(
    dest_zip: &Path,
    options: &BackupExportOptions,
    log_store: &LogStore,
    settings_store: &SettingsStore,
    general: &GeneralSettings,
) -> Result<BackupExportReport, BackupError> {
    if let Some(parent) = dest_zip.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let tmp_zip = dest_zip.with_extension(format!("zip.tmp.{}", Uuid::new_v4()));
    let write_res: Result<(usize, usize, usize), BackupError> = (|| {
        let file = File::create(&tmp_zip)?;
        let mut zw = ZipWriter::new(file);
        let zip_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        let mut total_files = 0usize;
        let mut log_files_exported = 0usize;
        let mut exported_chars: Vec<String> = Vec::new();
        let mut wrote_drafts = false;
        let mut wrote_pinned = false;
        let mut wrote_eicons = false;
        let mut wrote_recents = false;
        let mut wrote_hidden = false;
        let mut wrote_char_settings = false;

        if options.include_general_settings {
            // 1. Horizon-compatible root `settings` file
            let horizon_general = serde_json::json!({
                "account": general.account,
                "host": general.host,
                "use12HourTime": general.use_12_hour_time,
                "showSeconds": general.show_seconds,
                "enterSend": general.enter_send,
                "playSound": general.play_sound,
                "soundVolume": general.sound_volume,
                "notifications": general.desktop_notifications,
                "alwaysNotify": general.always_notify,
                "highlight": general.highlight_self,
                "highlightWords": general.highlight_words,
                "disallowedTags": general.disallowed_tags,
                "logMessages": general.log_messages,
                "logChannels": general.log_channels,
                "logAds": general.log_ads,
                "eventMessages": general.event_messages_in_active_tab,
                "showAvatars": general.show_avatars,
                "animatedEicons": general.animated_eicons,
                "fontSize": general.font_size,
                "idleTimer": general.idle_timer_minutes,
                "horizonShowCustomCharacterColors": general.show_custom_name_colors,
                "horizonShowCustomAvatars": general.show_custom_portraits,
            });
            if let Ok(json) = serde_json::to_vec_pretty(&horizon_general) {
                zw.start_file("settings", zip_opts)?;
                zw.write_all(&json)?;
                total_files += 1;
            }
            // 2. Lossless F-Chat RS native general settings (ignored by Horizon, used by F-Chat RS)
            if let Ok(json) = serde_json::to_vec_pretty(general) {
                zw.start_file("fchat_rs_general_settings.json", zip_opts)?;
                zw.write_all(&json)?;
                total_files += 1;
            }
        }

        let mut sorted_chars: Vec<String> = options.selected_characters.iter().cloned().collect();
        sorted_chars.sort();

        for ch in &sorted_chars {
            let mut ch_had_data = false;

            if options.include_drafts {
                let drafts = settings_store.load_drafts(ch)?;
                if !drafts.is_empty() {
                    zw.start_file(format!("characters/{ch}/drafts.txt"), zip_opts)?;
                    zw.write_all(&drafts.encode()?)?;
                    total_files += 1;
                    wrote_drafts = true;
                    ch_had_data = true;
                }
            }
            if options.include_character_settings {
                let cs_path = settings_store
                    .data_dir()
                    .join(crate::safe_path_component(ch))
                    .join("character_settings.json");
                if cs_path.is_file() {
                    let mut cs = settings_store.load_character(ch);
                    if !options.include_drafts {
                        cs.imported_drafts.clear();
                    }

                    // Write Horizon-compatible per-character settings files
                    let pinned_val = serde_json::json!({
                        "channels": cs.pinned_channels,
                        "private": cs.pinned_private,
                    });
                    if let Ok(b) = serde_json::to_vec_pretty(&pinned_val) {
                        zw.start_file(format!("characters/{ch}/settings/pinned"), zip_opts)?;
                        zw.write_all(&b)?;
                        total_files += 1;
                        wrote_pinned = true;
                        ch_had_data = true;
                    }
                    let mut exported_eicons = cs.favorite_eicons.clone();
                    for g in &general.pinned_eicons {
                        if !exported_eicons.iter().any(|x| x.eq_ignore_ascii_case(g)) {
                            exported_eicons.push(g.clone());
                        }
                    }
                    if !exported_eicons.is_empty() {
                        // Horizon expects a JSON object `{ "eicon": true, ... }`, not an array.
                        let eicon_map: serde_json::Map<String, Value> = exported_eicons
                            .iter()
                            .map(|name| (name.clone(), Value::Bool(true)))
                            .collect();
                        if let Ok(b) = serde_json::to_vec_pretty(&eicon_map) {
                            zw.start_file(
                                format!("characters/{ch}/settings/favoriteEIcons"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_eicons = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.recent_eicons.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.recent_eicons) {
                            zw.start_file(
                                format!("characters/{ch}/settings/recentEIcons"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_eicons = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.recent_private.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.recent_private) {
                            zw.start_file(format!("characters/{ch}/settings/recent"), zip_opts)?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_recents = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.recent_channels.is_empty() {
                        let rec_chans: Vec<Value> = cs
                            .recent_channels
                            .iter()
                            .map(|(id, name)| serde_json::json!({ "channel": id, "name": name }))
                            .collect();
                        if let Ok(b) = serde_json::to_vec_pretty(&rec_chans) {
                            zw.start_file(
                                format!("characters/{ch}/settings/recentChannels"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_recents = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.hidden_users.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.hidden_users) {
                            zw.start_file(
                                format!("characters/{ch}/settings/hiddenUsers"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_hidden = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.ads.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.ads) {
                            zw.start_file(format!("characters/{ch}/settings/ads"), zip_opts)?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_char_settings = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.channel_groups.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.channel_groups) {
                            zw.start_file(
                                format!("characters/{ch}/settings/channelGroups"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_char_settings = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.channel_modes.is_empty() {
                        let modes: BTreeMap<&String, &str> = cs
                            .channel_modes
                            .iter()
                            .map(|(k, v)| {
                                let s = match v {
                                    ChannelMode::Chat => "chat",
                                    ChannelMode::Ads => "ads",
                                    ChannelMode::Both => "both",
                                };
                                (k, s)
                            })
                            .collect();
                        if let Ok(b) = serde_json::to_vec_pretty(&modes) {
                            zw.start_file(format!("characters/{ch}/settings/modes"), zip_opts)?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_char_settings = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.status_history.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.status_history) {
                            zw.start_file(
                                format!("characters/{ch}/settings/statusHistory"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_char_settings = true;
                            ch_had_data = true;
                        }
                    }
                    if !cs.status_pins.is_empty() {
                        if let Ok(b) = serde_json::to_vec_pretty(&cs.status_pins) {
                            zw.start_file(
                                format!("characters/{ch}/settings/statusPins"),
                                zip_opts,
                            )?;
                            zw.write_all(&b)?;
                            total_files += 1;
                            wrote_char_settings = true;
                            ch_had_data = true;
                        }
                    }
                    let char_generic = serde_json::json!({
                        "highlightWords": cs.highlight_words,
                        "horizonHighlightUsers": cs.highlight_users,
                    });
                    if let Ok(b) = serde_json::to_vec_pretty(&char_generic) {
                        zw.start_file(format!("characters/{ch}/settings/settings"), zip_opts)?;
                        zw.write_all(&b)?;
                        total_files += 1;
                        wrote_char_settings = true;
                        ch_had_data = true;
                    }

                    // Lossless F-Chat RS character settings (ignored by Horizon, used by F-Chat RS)
                    if let Ok(bytes) = std::fs::read(&cs_path) {
                        zw.start_file(format!("characters/{ch}/fchat_rs_settings.json"), zip_opts)?;
                        zw.write_all(&bytes)?;
                        total_files += 1;
                        ch_had_data = true;
                    }
                }
            }

            if options.include_logs {
                let logs_dir = log_store
                    .root_dir()
                    .join(crate::safe_path_component(ch))
                    .join("logs");
                if logs_dir.is_dir() {
                    if let Ok(entries) = std::fs::read_dir(&logs_dir) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            if !p.is_file() {
                                continue;
                            }
                            let fname = entry.file_name().to_string_lossy().into_owned();
                            if is_filesystem_artifact(&fname) {
                                continue;
                            }
                            if let Ok(bytes) = std::fs::read(&p) {
                                zw.start_file(format!("characters/{ch}/logs/{fname}"), zip_opts)?;
                                zw.write_all(&bytes)?;
                                total_files += 1;
                                if !fname.ends_with(".idx") {
                                    log_files_exported += 1;
                                }
                                ch_had_data = true;
                            }
                        }
                    }
                }
            }

            if ch_had_data {
                exported_chars.push(ch.clone());
            }
        }

        // Write Horizon v2-compliant manifest (`app: "horizon"`, `includes`, `expectedFiles` = non-manifest count)
        let manifest = HorizonManifest {
            version: 2,
            created_at: Utc::now().to_rfc3339(),
            app: "horizon".to_string(),
            expected_files: total_files,
            characters: exported_chars.clone(),
            includes: HorizonManifestIncludes {
                general_settings: options.include_general_settings,
                logs: options.include_logs && log_files_exported > 0,
                drafts: wrote_drafts,
                character_settings: wrote_char_settings,
                pinned: wrote_pinned,
                eicons: wrote_eicons,
                recents: wrote_recents,
                hidden: wrote_hidden,
                json_logs: false,
            },
            log_directory: None,
        };
        if let Ok(m_json) = serde_json::to_vec_pretty(&manifest) {
            zw.start_file("manifest.json", zip_opts)?;
            zw.write_all(&m_json)?;
            total_files += 1;
        }

        zw.finish()?;
        Ok((exported_chars.len(), log_files_exported, total_files))
    })();

    let (characters_exported, log_files_exported, total_files) = match write_res {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp_zip);
            return Err(e);
        }
    };

    if dest_zip.exists() {
        let _ = std::fs::remove_file(dest_zip);
    }
    std::fs::rename(&tmp_zip, dest_zip)?;
    let archive_bytes = std::fs::metadata(dest_zip).map(|m| m.len()).unwrap_or(0);

    Ok(BackupExportReport {
        zip_path: dest_zip.to_path_buf(),
        characters_exported,
        log_files_exported,
        total_files,
        archive_bytes,
    })
}

const AUTO_BACKUP_PREFIX: &str = "fchat-rs-auto-backup-";

/// List existing `.zip` backups in `backup_dir`, newest first.
pub fn list_existing_backups(backup_dir: &Path) -> Vec<BackupArchiveEntry> {
    let Ok(entries) = std::fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().into_owned();
        if !fname.to_ascii_lowercase().ends_with(".zip") {
            continue;
        }
        let meta = entry.metadata().ok();
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_unix = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        out.push(BackupArchiveEntry {
            filename: fname,
            path: p,
            size_bytes,
            modified_unix,
        });
    }
    out.sort_by(|a, b| {
        b.modified_unix
            .cmp(&a.modified_unix)
            .then_with(|| b.filename.cmp(&a.filename))
    });
    out
}

/// Run an automated backup into `backup_dir` and prune oldest auto-backups beyond `max_backups_to_keep`.
pub fn run_auto_backup(
    settings_store: &SettingsStore,
    log_store: &LogStore,
    general: &GeneralSettings,
    backup_dir: &Path,
) -> Result<BackupExportReport, BackupError> {
    std::fs::create_dir_all(backup_dir)?;
    let inv = inspect_local_backup_data(settings_store, log_store);
    let opts = BackupExportOptions {
        selected_characters: inv.characters.iter().map(|c| c.name.clone()).collect(),
        include_general_settings: general.auto_backup.include_general_settings,
        include_logs: general.auto_backup.include_logs,
        include_drafts: general.auto_backup.include_drafts,
        include_character_settings: general.auto_backup.include_character_settings,
    };

    let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S");
    let dest = backup_dir.join(format!("{AUTO_BACKUP_PREFIX}{stamp}.zip"));
    let report = export_backup(&dest, &opts, log_store, settings_store, general)?;

    // Prune oldest automatic backups beyond retention limit
    let keep = general.auto_backup.max_backups_to_keep.max(1);
    let mut auto_files: Vec<BackupArchiveEntry> = list_existing_backups(backup_dir)
        .into_iter()
        .filter(|e| e.filename.starts_with(AUTO_BACKUP_PREFIX))
        .collect();
    if auto_files.len() > keep {
        for old in auto_files.drain(keep..) {
            let _ = std::fs::remove_file(&old.path);
        }
    }

    Ok(report)
}
