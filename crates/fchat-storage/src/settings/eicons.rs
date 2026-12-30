use super::SettingsStore;
use fchat_protocol::{EIconIndex, EIconIndexBuilder};
use std::fs;
use std::io::{BufRead, BufReader, BufWriter, Write};

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct EiconCategory {
    pub name: String,
    pub eicons: Vec<String>,
    // Ordered list of saved BBCode strings; stable across All-tab drag reordering.
    pub mosaics: Vec<String>,
}

impl SettingsStore {
    pub fn load_eicon_cache(&self) -> Option<(i64, EIconIndex)> {
        let file = fs::File::open(self.data_dir().join("eicon_index.cache")).ok()?;
        let bytes = u32::try_from(file.metadata().ok()?.len()).ok()? as usize;
        let mut reader = BufReader::new(file);
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let as_of = line
            .trim()
            .strip_prefix("# As Of:")?
            .trim()
            .parse::<i64>()
            .ok()?;
        if as_of <= 0 {
            return None;
        }
        // Reserve once using the file size and an approximate eight bytes per
        // line. Reuse the same line buffer rather than holding another full copy.
        let mut builder = EIconIndexBuilder::with_capacity(bytes, bytes / 8);
        loop {
            line.clear();
            if reader.read_line(&mut line).ok()? == 0 {
                break;
            }
            let name = line.trim();
            if !name.starts_with('#') {
                builder.push(name).ok()?;
            }
        }
        let names = builder.finish();
        (!names.is_empty()).then_some((as_of, names))
    }

    pub fn save_eicon_cache(&self, as_of: i64, names: &EIconIndex) {
        if names.is_empty() || as_of <= 0 {
            return;
        }
        let dir = self.data_dir();
        let _ = fs::create_dir_all(dir);
        let path = dir.join("eicon_index.cache");
        let tmp = dir.join(format!("eicon_index.cache.{}.tmp", std::process::id()));
        let save = || -> std::io::Result<()> {
            let mut writer = BufWriter::new(fs::File::create(&tmp)?);
            writeln!(writer, "# As Of: {as_of}")?;
            for name in names.iter() {
                writeln!(writer, "{name}")?;
            }
            writer.flush()?;
            drop(writer);
            fs::rename(&tmp, &path)
        };
        if let Err(err) = save() {
            let _ = fs::remove_file(&tmp);
            tracing::warn!("Could not save eicon index: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_categories_are_optional_and_round_trip() {
        let mut settings: crate::GeneralSettings = serde_json::from_str("{}").unwrap();
        assert!(settings.eicon_categories.is_empty());
        settings.eicon_categories.push(EiconCategory {
            name: "Pets".into(),
            eicons: vec!["cat".into()],
            mosaics: vec![
                "[eicon]c[/eicon][eicon]d[/eicon]".into(),
                "[eicon]a[/eicon][eicon]b[/eicon]".into(),
            ],
        });
        let json = serde_json::to_string(&settings).unwrap();
        let loaded: crate::GeneralSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(settings, loaded);
        assert_eq!(
            loaded.eicon_categories[0].mosaics,
            [
                "[eicon]c[/eicon][eicon]d[/eicon]",
                "[eicon]a[/eicon][eicon]b[/eicon]",
            ]
        );
    }

    #[test]
    fn packed_index_round_trips_existing_text_format() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&dir).unwrap();
        let store = SettingsStore::new(&dir);
        let path = dir.join("eicon_index.cache");
        fs::write(&path, "# As Of: 123\r\n# note\r\n cat \r\n\r\n猫\r\n").unwrap();
        let (stamp, names) = store.load_eicon_cache().unwrap();
        assert_eq!(stamp, 123);
        assert_eq!(names.iter().collect::<Vec<_>>(), ["cat", "猫"]);
        store.save_eicon_cache(456, &names);
        assert_eq!(fs::read_to_string(path).unwrap(), "# As Of: 456\ncat\n猫\n");
        assert_eq!(store.load_eicon_cache(), Some((456, names)));
        fs::remove_dir_all(dir).unwrap();
    }
}
