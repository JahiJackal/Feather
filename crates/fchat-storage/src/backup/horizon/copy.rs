use super::*;
use crate::CharacterSettings;

fn save_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut temp, value)?;
    temp.persist(path)?;
    Ok(())
}

fn search_history(val: &Value, general: &mut GeneralSettings) {
    for item in val.as_array().into_iter().flatten() {
        let mut data = item.clone();
        if let Some(kinks) = data.get_mut("kinks").and_then(Value::as_array_mut) {
            for kink in kinks {
                if kink.is_object() {
                    *kink = serde_json::json!([kink["id"], kink["name"]]);
                }
            }
        }
        if let Ok(search) = serde_json::from_value::<crate::SavedSearch>(data) {
            if !search.is_empty() && !general.search_history.contains(&search) {
                general.search_history.push(search);
            }
        }
    }
}

fn copy_settings(
    source: &HorizonSource,
    character: &HorizonCharacter,
    settings: &SettingsStore,
    general: &mut GeneralSettings,
    report: &mut BackupImportReport,
) -> io::Result<usize> {
    let from = source.data_dir.join(&character.name);
    let dir = settings.data_dir().join(&character.name);
    let path = dir.join("character_settings.json");
    let mut cs: CharacterSettings = if path.try_exists()? {
        serde_json::from_slice(&fs::read(&path)?)?
    } else {
        Default::default()
    };
    let options = BackupImportOptions {
        selected_characters: HashSet::new(),
        include_general_settings: true,
        include_logs: true,
        include_drafts: true,
        include_character_settings: true,
        include_pinned: true,
        include_eicons: true,
        include_recents: true,
        include_hidden: true,
        include_ads: true,
        merge_logs: true,
    };
    let mut count = 0;
    for file in &character.settings {
        let path = from.join("settings").join(file);
        let value = match read_json(&path) {
            Ok(value) => value,
            Err(err) => {
                report
                    .warnings
                    .push(format!("{}/{} — {err}", character.name, file));
                continue;
            }
        };
        if file == "searchHistory" {
            search_history(&value, general);
            report.general_settings_imported = true;
        } else if !apply_character_setting(&mut cs, file, &value, &options) {
            // Preserve Horizon-only preferences separately, never as Feather configuration.
            save_json(&dir.join("horizon").join(file), &value)?;
        }
        count += 1;
    }
    if character.drafts {
        let file = from.join("drafts.txt");
        if !regular_file(&file) {
            report
                .warnings
                .push(format!("Missing drafts for {}", character.name));
        } else {
            match fs::read(file).and_then(|bytes| settings.import_drafts(&character.name, &bytes)) {
                Ok(added) => {
                    report.drafts_imported += added;
                    count += 1;
                }
                Err(err) => report
                    .warnings
                    .push(format!("Drafts for {} — {err}", character.name)),
            }
        }
    }
    if count > 0 {
        save_json(&path, &cs)?;
    }
    Ok(count)
}

/// Copy all local character data without changing the source or adopting Horizon's
/// log directory. The caller owns UI state and reports progress from a worker.
pub fn import_horizon_folder(
    source: &HorizonSource,
    log_store: &LogStore,
    settings: &SettingsStore,
    general: &mut GeneralSettings,
    mut progress: impl FnMut(usize),
) -> io::Result<BackupImportReport> {
    let root = source.data_dir.canonicalize()?;
    for dest in [settings.data_dir(), log_store.root_dir()] {
        if dest
            .canonicalize()
            .is_ok_and(|p| p == root || p.starts_with(&root))
        {
            return Err(io::Error::other("Feather is already using this Horizon folder. Choose a separate Feather log folder in Settings and restart before importing."));
        }
    }
    let mut report = BackupImportReport {
        warnings: source.warnings.clone(),
        ..Default::default()
    };
    let mut done = 0;
    for (enabled, path, global) in [
        (source.general, source.settings_dir.join("settings"), false),
        (
            source.global,
            source.data_dir.join("_/settings/settings"),
            true,
        ),
    ] {
        if !enabled {
            continue;
        }
        match read_json(&path) {
            Ok(value) if value.is_object() => {
                if global {
                    apply_horizon_global_chat_settings(&value, general);
                } else {
                    let login = general.auto_login;
                    apply_horizon_general_settings(&value, general);
                    // A local migration never imports credentials or enables automatic sign-in.
                    general.auto_login = login;
                }
                report.general_settings_imported = true;
            }
            _ => report
                .warnings
                .push(format!("Could not read {}", path.display())),
        }
        done += 1;
    }
    progress(done);
    for character in &source.characters {
        let name = &character.name;
        let mut imported = false;
        if !character.settings.is_empty() || character.drafts {
            match copy_settings(source, character, settings, general, &mut report) {
                Ok(n) => {
                    report.settings_updated += n;
                    imported = n > 0;
                }
                Err(err) => report.warnings.push(format!("Settings for {name} — {err}")),
            }
            done += character.settings.len() + usize::from(character.drafts);
            progress(done);
        }
        if !character.logs.is_empty() {
            let from = source.data_dir.join(name).join("logs");
            let target = log_store.logs_dir(name);
            fs::create_dir_all(&target)?;
            if target.canonicalize()?.starts_with(&root) {
                return Err(io::Error::other(
                    "Feather and Horizon share a log folder. Choose a separate destination first.",
                ));
            }
            for key in &character.logs {
                match log_restore::restore(&target, key, None, log_restore::Source::Folder(&from), true) {
                    Ok(added) => {
                        report.log_conversations_imported += 1;
                        report.log_messages_imported += added;
                        imported = true;
                    }
                    Err(err) => report.warnings.push(format!("{name} / {key} — {err}")),
                }
                done += 1;
                progress(done);
            }
        }
        report.characters_imported += usize::from(imported);
    }
    if report.general_settings_imported {
        save_json(&settings.data_dir().join("general_settings.json"), general)?;
    }
    Ok(report)
}
