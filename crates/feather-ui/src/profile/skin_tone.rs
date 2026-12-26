//! Map only explicit skin color infotags to local visualiser colors.
use crate::visualiser::model::SKIN_TONES;

pub(super) fn from_items(items: &[(String, String)]) -> Option<[u8; 3]> {
    items.iter().find_map(|(label, value)| {
        let label = label.trim().trim_end_matches(':').to_ascii_lowercase();
        match label.as_str() {
            "skin color"
            | "skin colour"
            | "skin tone"
            | "skin/fur color"
            | "skin/fur colour"
            | "skin/fur/scale color"
            | "skin/fur/scale colour" => first_color(value),
            _ => None,
        }
    })
}

fn first_color(value: &str) -> Option<[u8; 3]> {
    value
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .find_map(|word| {
            Some(match word.to_ascii_lowercase().as_str() {
                "pale" | "porcelain" | "alabaster" => [255, 232, 220],
                "white" | "fair" | "ivory" | "light" => SKIN_TONES[0],
                "peach" | "beige" | "cream" => SKIN_TONES[1],
                "tan" | "tanned" | "caramel" | "bronze" => SKIN_TONES[2],
                "olive" => [183, 148, 99],
                "brown" | "chestnut" => SKIN_TONES[3],
                "mocha" | "coffee" | "cocoa" => SKIN_TONES[4],
                "dark" | "chocolate" | "espresso" => SKIN_TONES[5],
                "black" | "ebony" => SKIN_TONES[6],
                _ => return None,
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_whole_word_wins_in_description_order() {
        assert_eq!(
            first_color("Very PaLe, with black spots"),
            first_color("pale")
        );
        assert_eq!(first_color("a DARK-brown shade"), Some(SKIN_TONES[5]));
        assert_eq!(first_color("Mocha / white"), Some(SKIN_TONES[4]));
        assert_eq!(first_color("brown, then dark"), Some(SKIN_TONES[3]));
        assert_eq!(first_color("black"), Some(SKIN_TONES[6]));
        assert_eq!(first_color("White"), Some(SKIN_TONES[0]));
        assert_eq!(first_color("lightning blackberries paler"), None);
    }

    #[test]
    fn reads_mapped_skin_field_and_ignores_other_colors() {
        use fchat_protocol::{CharacterProfile, Gender, MappingInfotag, MappingList};
        let mut profile = CharacterProfile::default();
        profile.infotags.insert("Hair Color".into(), "black".into());
        profile
            .infotags
            .insert("Penis Length".into(), "18 cm".into());
        profile
            .infotags
            .insert("123".into(), "Mocha and white".into());
        let mut mappings = MappingList::default();
        mappings.infotags.insert(
            123,
            MappingInfotag {
                id: 123,
                name: "Skin Color".into(),
                kind: "text".into(),
                list: None,
                group_id: 1,
            },
        );
        let tone = |p: &CharacterProfile| {
            super::super::measurements::extract_profile_compare_entries(
                p,
                Some(&mappings),
                Gender::None,
            )
            .penis
            .unwrap()
            .skin_tone
        };
        assert_eq!(tone(&profile), Some(SKIN_TONES[4]));
        profile
            .infotags
            .insert("Penis Girth".into(), "12 cm".into());
        assert_eq!(tone(&profile), Some(SKIN_TONES[4]));
        profile.infotags.insert("123".into(), "unknown".into());
        assert_eq!(tone(&profile), None);
    }
}
