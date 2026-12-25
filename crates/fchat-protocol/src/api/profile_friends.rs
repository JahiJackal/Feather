//! Public profile lists are separate from the signed-in account's own friendships.
use super::{ApiClient, ApiError};
use serde_json::Value;

pub(super) fn is_public(profile: &Value) -> bool {
    match profile.pointer("/settings/show_friends") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(n)) => n.as_u64() == Some(1),
        Some(Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

fn parse_names(response: &Value) -> Result<Vec<String>, ApiError> {
    let friends = response
        .get("friends")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::Server("Friends list unavailable".into()))?;
    Ok(friends
        .iter()
        .filter_map(|friend| friend.get("name")?.as_str())
        .map(str::trim)
        .filter(|name| crate::is_valid_flist_name(name))
        .map(str::to_owned)
        .collect())
}

impl ApiClient {
    pub async fn get_public_profile_friends(
        &self,
        account: &str,
        password: &str,
        character_id: u64,
    ) -> Result<Vec<String>, ApiError> {
        let response = self
            .query_api(
                account,
                password,
                "character-friends.php",
                &[("id", character_id.to_string())],
            )
            .await?;
        parse_names(&response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn require_explicit_public_visibility() {
        for flag in [json!(true), json!(1), json!("1"), json!("true")] {
            assert!(is_public(&json!({"settings":{"show_friends":flag}})));
        }
        for flag in [
            json!(false),
            json!("false"),
            json!(0),
            json!(null),
            json!("unknown"),
        ] {
            assert!(!is_public(&json!({"settings":{"show_friends":flag}})));
        }
        assert!(!is_public(&json!({"is_self":true})));
    }

    #[test]
    fn keeps_site_order_and_distinguishes_empty_from_unavailable() {
        let data =
            json!({"friends":[{"id":"1","name":"Zed X"},{"id":2,"name":"Abby"},{},{"name":" "}]});
        assert_eq!(parse_names(&data).unwrap(), ["Zed X", "Abby"]);
        assert!(parse_names(&json!({"friends":[]})).unwrap().is_empty());
        assert!(parse_names(&json!({})).is_err());
    }
}
