use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MemberSortMode {
    #[default]
    Normal,
    Status,
    Gender,
}

impl MemberSortMode {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Status, Self::Gender];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Status => "Status",
            Self::Gender => "Gender",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MemberSortMode::*;
    use crate::{CharacterSettings, GeneralSettings, SettingsStore};

    #[test]
    fn legacy_settings_use_normal_without_channel_overrides() {
        let general: GeneralSettings = serde_json::from_str("{}").unwrap();
        let character: CharacterSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(general.default_member_sort, Normal);
        assert!(character.channel_member_sorts.is_empty());
    }

    #[test]
    fn member_sorts_survive_restart_per_character_and_channel() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        let mut general = store.load_general();
        general.default_member_sort = Gender;
        store.save_general(&general).unwrap();
        let mut character = store.load_character("Alice");
        character.channel_member_sorts.insert("#one".into(), Normal);
        character.channel_member_sorts.insert("#two".into(), Status);
        store.save_character("Alice", &character);

        let reopened = SettingsStore::new(dir.path());
        assert_eq!(
            reopened.try_load_general().unwrap().default_member_sort,
            Gender
        );
        let mut alice = reopened.try_load_character("Alice").unwrap();
        assert_eq!(alice.channel_member_sorts["#one"], Normal);
        assert_eq!(alice.channel_member_sorts["#two"], Status);
        assert!(reopened
            .load_character("Bob")
            .channel_member_sorts
            .is_empty());

        alice.channel_member_sorts.remove("#one");
        reopened.save_character("Alice", &alice);
        let restored = reopened.try_load_character("Alice").unwrap();
        assert!(!restored.channel_member_sorts.contains_key("#one"));
        assert_eq!(restored.channel_member_sorts["#two"], Status);
    }
}
