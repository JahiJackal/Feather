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
    // Match the longest SVG name at each word, including "light sky blue".
    // Punctuation other than hyphens separates descriptions.
    for phrase in value.split(|c: char| !c.is_alphanumeric() && !c.is_whitespace() && c != '-') {
        let lower = phrase.to_ascii_lowercase();
        let words: Vec<_> = lower
            .split([' ', '-', '\t', '\n'])
            .filter(|s| !s.is_empty())
            .collect();
        for (i, word) in words.iter().enumerate() {
            for n in (2..=4.min(words.len() - i)).rev() {
                if let Some(rgb) = named_color(&words[i..i + n].concat()) {
                    return Some(rgb);
                }
            }
            let rgb = match *word {
                "pale" | "porcelain" | "alabaster" => [255, 232, 220],
                "white" | "fair" | "ivory" | "light" => SKIN_TONES[0],
                "peach" | "beige" | "cream" => SKIN_TONES[1],
                "tan" | "tanned" | "caramel" | "bronze" => SKIN_TONES[2],
                "olive" => [183, 148, 99],
                "brown" | "chestnut" => SKIN_TONES[3],
                "mocha" | "coffee" | "cocoa" => SKIN_TONES[4],
                "dark" | "chocolate" | "espresso" => SKIN_TONES[5],
                "black" | "ebony" => SKIN_TONES[6],
                "golden" => [255, 215, 0],
                "rebeccapurple" => [102, 51, 153],
                other => match named_color(other) {
                    Some(rgb) => rgb,
                    None => continue,
                },
            };
            return Some(rgb);
        }
    }
    None
}

fn named_color(name: &str) -> Option<[u8; 3]> {
    let color = name.parse::<svgtypes::Color>().ok()?;
    (color.alpha == 255).then_some([color.red, color.green, color.blue])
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
    fn recognizes_unusual_colors_and_keeps_them_without_structured_measurements() {
        assert_eq!(first_color("Blue with cyan"), Some([0, 0, 255]));
        assert_eq!(first_color("Light sky-blue"), Some([135, 206, 250]));
        assert_eq!(first_color("Dark Cyan"), Some([0, 139, 139]));
        assert_eq!(first_color("Grey"), Some([128; 3]));
        assert_eq!(first_color("blueberry"), None);
        let mut profile = fchat_protocol::CharacterProfile::default();
        profile.infotags.insert("Skin Color".into(), "CYAN".into());
        let ext = crate::profile::measurements::extract_profile_compare_entries(
            &profile,
            None,
            fchat_protocol::Gender::None,
        );
        assert_eq!(
            ext.character_snapshot("Alice".into()).skin_tone,
            Some([0, 255, 255])
        );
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
