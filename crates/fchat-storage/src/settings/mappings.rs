use super::SettingsStore;
use fchat_protocol::MappingList;
use std::fs;
use std::io::{self, Write};

const CACHE: &str = "mapping_list.json";

impl SettingsStore {
    pub fn load_mapping_cache(&self) -> Option<MappingList> {
        let bytes = match fs::read(self.data_dir().join(CACHE)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(e) => {
                tracing::warn!("Could not read F-List mapping cache: {e}");
                return None;
            }
        };
        let map: MappingList = serde_json::from_slice(&bytes)
            .map_err(|e| {
                tracing::warn!("Could not parse F-List mapping cache: {e}");
            })
            .ok()?;
        if let Err(e) = map.validate() {
            tracing::warn!("Ignoring invalid F-List mapping cache: {e}");
            return None;
        }
        Some(map)
    }

    pub fn save_mapping_cache(&self, map: &MappingList) -> io::Result<()> {
        map.validate()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let dir = self.data_dir();
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(&serde_json::to_vec(map)?)?;
        temp.persist(dir.join(CACHE)).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fchat_protocol::{MappingInfotag, MappingKink, MappingListItem};

    #[test]
    fn preserves_last_good_snapshot_across_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        assert!(store.load_mapping_cache().is_none());
        let mut map = MappingList::default();
        map.kink_groups.insert(1, "Group".into());
        map.kinks.push(MappingKink {
            id: 1,
            name: "Example".into(),
            group_id: 1,
            description: String::new(),
        });
        map.infotag_groups.insert(1, "General".into());
        for (id, name) in [(3, "gender"), (15, "subdom"), (41, "position")] {
            map.infotags.insert(
                id,
                MappingInfotag {
                    id,
                    name: name.into(),
                    kind: "list".into(),
                    list: Some(name.into()),
                    group_id: 1,
                },
            );
            map.listitems.insert(
                id,
                MappingListItem {
                    id,
                    name: name.into(),
                    value: "Old".into(),
                },
            );
        }
        store.save_mapping_cache(&map).unwrap();
        map.listitems.get_mut(&41).unwrap().value = "Top".into();
        store.save_mapping_cache(&map).unwrap();
        map.listitems.remove(&41);
        assert!(store.save_mapping_cache(&map).is_err());
        let reopened = SettingsStore::new(dir.path()).load_mapping_cache().unwrap();
        assert_eq!(reopened.listitems[&41].value, "Top");
        for bad in [serde_json::to_vec(&map).unwrap(), b"{".to_vec()] {
            fs::write(dir.path().join(CACHE), bad).unwrap();
            assert!(store.load_mapping_cache().is_none());
        }
    }
}
