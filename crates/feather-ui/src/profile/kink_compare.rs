use crate::theme::ThemePalette;
use egui::Color32;

/// Which highlight a stock kink receives when comparing the viewer's own kinks
/// against the profile being viewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KinkCompare {
    BothFave,
    IWantTheyNo,
    TheyWantINo,
}

/// Compare the viewer's own choice (`my`) against the profile's choice (`theirs`).
///
/// Returns the highlight category, or `None` when there is nothing to flag.
pub(crate) fn compare_kink_choice(my: Option<&str>, theirs: &str) -> Option<KinkCompare> {
    let mine = my?;
    match (mine, theirs) {
        ("fave", "fave") => Some(KinkCompare::BothFave),
        ("fave", "no") | ("yes", "no") => Some(KinkCompare::IWantTheyNo),
        ("no", "fave" | "yes") => Some(KinkCompare::TheyWantINo),
        _ => None,
    }
}

pub(crate) fn kink_compare_color(cmp: KinkCompare, palette: &ThemePalette) -> Color32 {
    match cmp {
        KinkCompare::BothFave => palette.success,
        KinkCompare::IWantTheyNo | KinkCompare::TheyWantINo => palette.danger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_fave_is_green() {
        assert_eq!(
            compare_kink_choice(Some("fave"), "fave"),
            Some(KinkCompare::BothFave)
        );
    }

    #[test]
    fn my_yes_or_fave_vs_their_no_is_red() {
        assert_eq!(
            compare_kink_choice(Some("yes"), "no"),
            Some(KinkCompare::IWantTheyNo)
        );
        assert_eq!(
            compare_kink_choice(Some("fave"), "no"),
            Some(KinkCompare::IWantTheyNo)
        );
    }

    #[test]
    fn their_wants_vs_my_no_are_red() {
        assert_eq!(
            compare_kink_choice(Some("no"), "yes"),
            Some(KinkCompare::TheyWantINo)
        );
        assert_eq!(
            compare_kink_choice(Some("no"), "fave"),
            Some(KinkCompare::TheyWantINo)
        );
    }

    #[test]
    fn neutral_combinations_are_not_flagged() {
        assert_eq!(compare_kink_choice(Some("maybe"), "maybe"), None);
        assert_eq!(compare_kink_choice(Some("yes"), "yes"), None);
        assert_eq!(compare_kink_choice(Some("no"), "no"), None);
        assert_eq!(compare_kink_choice(Some("yes"), "maybe"), None);
        assert_eq!(compare_kink_choice(Some("maybe"), "no"), None);
        assert_eq!(compare_kink_choice(None, "fave"), None);
    }
}
