//! Character-level profile settings returned inside `character-data.php` (`settings`).
use serde_json::Value;

fn parse_bool_flag(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(n)) => n.as_i64().is_some_and(|v| v != 0),
        Some(Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

pub(super) fn guestbook_enabled(profile: &Value) -> bool {
    parse_bool_flag(profile.pointer("/settings/guestbook"))
}

/// F-List's `character-data.php` exposes `settings.prevent_bookmarks`
/// (normalized to `block_bookmarks` in Horizon / site schemas).
pub(super) fn prevent_bookmarks(profile: &Value) -> bool {
    let flag = profile
        .pointer("/settings/prevent_bookmarks")
        .filter(|v| !v.is_null())
        .or_else(|| profile.pointer("/settings/block_bookmarks"));
    parse_bool_flag(flag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_prevent_bookmarks_and_block_bookmarks_variants() {
        for flag in [json!(true), json!(1), json!("1"), json!("true"), json!("TRUE")] {
            assert!(prevent_bookmarks(&json!({
                "settings": { "prevent_bookmarks": flag }
            })));
            assert!(prevent_bookmarks(&json!({
                "settings": { "block_bookmarks": flag }
            })));
        }

        for flag in [
            json!(false),
            json!(0),
            json!("0"),
            json!("false"),
            json!(null),
            json!("unknown"),
        ] {
            assert!(!prevent_bookmarks(&json!({
                "settings": { "prevent_bookmarks": flag }
            })));
        }

        assert!(!prevent_bookmarks(&json!({})));
        assert!(!prevent_bookmarks(&json!({ "settings": {} })));
        // Explicit prevent_bookmarks=false takes precedence over block_bookmarks=true.
        assert!(!prevent_bookmarks(&json!({
            "settings": { "prevent_bookmarks": false, "block_bookmarks": true }
        })));
        // Null prevent_bookmarks falls back to block_bookmarks.
        assert!(prevent_bookmarks(&json!({
            "settings": { "prevent_bookmarks": null, "block_bookmarks": true }
        })));
    }

    #[test]
    fn parses_guestbook_flag_variants() {
        for flag in [json!(true), json!(1), json!("1"), json!("true")] {
            assert!(guestbook_enabled(&json!({
                "settings": { "guestbook": flag }
            })));
        }
        for flag in [json!(false), json!(0), json!("0"), json!("false"), json!(null)] {
            assert!(!guestbook_enabled(&json!({
                "settings": { "guestbook": flag }
            })));
        }
        assert!(!guestbook_enabled(&json!({})));
    }
}
