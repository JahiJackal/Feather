use super::{parse_u64_flex, ApiClient, ApiError};
use crate::{decode_html, API_BASE_URL};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MappingList {
    pub kinks: Vec<MappingKink>,
    pub kink_groups: HashMap<u64, String>,
    pub infotags: HashMap<u64, MappingInfotag>,
    pub infotag_groups: HashMap<u64, String>,
    pub listitems: HashMap<u64, MappingListItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingKink {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub group_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingInfotag {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub list: Option<String>,
    pub group_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingListItem {
    pub id: u64,
    pub name: String,
    pub value: String,
}

impl ApiClient {
    /// Fetch the public F-List kink, infotag and search mappings.
    pub async fn get_mapping_list(&self) -> Result<MappingList, ApiError> {
        let response = self
            .http
            .get(format!("{API_BASE_URL}mapping-list.php"))
            .send()
            .await?
            .error_for_status()?;
        MappingList::parse(&response.json().await?)
    }
}

impl MappingList {
    fn parse(response: &Value) -> Result<Self, ApiError> {
        if response
            .get("error")
            .is_some_and(|e| e.as_str() != Some(""))
        {
            return Err(ApiError::Server("F-List reported a mapping error".into()));
        }
        let rows = |key: &str| {
            response
                .get(key)
                .and_then(Value::as_array)
                .filter(|items| !items.is_empty())
                .ok_or_else(|| ApiError::Server(format!("Missing or empty mapping section {key}")))
        };
        let groups = |key: &str| -> Result<_, ApiError> {
            let mut groups = HashMap::new();
            for item in rows(key)? {
                let id = parse_u64_flex(item.get("id"));
                if groups.insert(id, text(item, "name")).is_some() {
                    return Err(ApiError::Server(format!("Duplicate ID in {key}")));
                }
            }
            Ok(groups)
        };
        let mut map = Self {
            kink_groups: groups("kink_groups")?,
            infotag_groups: groups("infotag_groups")?,
            ..Default::default()
        };
        for item in rows("kinks")? {
            map.kinks.push(MappingKink {
                id: parse_u64_flex(item.get("id")),
                name: text(item, "name"),
                description: text(item, "description"),
                group_id: parse_u64_flex(item.get("group_id").or_else(|| item.get("kink_group"))),
            });
        }
        for item in rows("infotags")? {
            let id = parse_u64_flex(item.get("id"));
            let tag = MappingInfotag {
                id,
                name: text(item, "name"),
                kind: text(item, "type"),
                list: item
                    .get("list")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
                group_id: parse_u64_flex(item.get("group_id")),
            };
            if map.infotags.insert(id, tag).is_some() {
                return Err(ApiError::Server("Duplicate infotag ID".into()));
            }
        }
        for item in rows("listitems")? {
            let id = parse_u64_flex(item.get("id"));
            let entry = MappingListItem {
                id,
                name: text(item, "name"),
                value: text(item, "value"),
            };
            if map.listitems.insert(id, entry).is_some() {
                return Err(ApiError::Server("Duplicate list item ID".into()));
            }
        }
        map.validate()?;
        Ok(map)
    }

    /// Apply the same checks to a download and to a previously saved snapshot.
    pub fn validate(&self) -> Result<(), ApiError> {
        for groups in [&self.kink_groups, &self.infotag_groups] {
            if groups
                .iter()
                .any(|(&id, name)| id == 0 || name.trim().is_empty())
            {
                return Err(ApiError::Server("Invalid mapping group".into()));
            }
        }
        let mut kink_ids = HashSet::new();
        if self.kinks.is_empty()
            || self.kinks.iter().any(|k| {
                k.id == 0
                    || !kink_ids.insert(k.id)
                    || k.name.trim().is_empty()
                    || !self.kink_groups.contains_key(&k.group_id)
            })
        {
            return Err(ApiError::Server("Invalid kink mappings".into()));
        }
        if self.listitems.iter().any(|(&id, item)| {
            id == 0 || id != item.id || item.name.trim().is_empty() || item.value.trim().is_empty()
        }) {
            return Err(ApiError::Server("Invalid profile list item".into()));
        }
        for (&id, tag) in &self.infotags {
            if id == 0
                || id != tag.id
                || tag.name.trim().is_empty()
                || !matches!(tag.kind.as_str(), "text" | "list")
                || (tag.kind == "text" && tag.list.is_some())
                || !self.infotag_groups.contains_key(&tag.group_id)
            {
                return Err(ApiError::Server(format!("Invalid infotag {id}")));
            }
            if tag.kind == "list"
                && !self
                    .listitems
                    .values()
                    .any(|item| tag.list.as_ref() == Some(&item.name))
            {
                return Err(ApiError::Server(format!(
                    "Missing options for infotag {id}"
                )));
            }
        }
        // These lists drive both profile quick info and character search.
        for (id, name) in [(3, "gender"), (15, "subdom"), (41, "position")] {
            if !self
                .infotags
                .get(&id)
                .is_some_and(|tag| tag.kind == "list" && tag.list.as_deref() == Some(name))
            {
                return Err(ApiError::Server(format!("Missing {name} mapping")));
            }
        }
        Ok(())
    }
}

fn text(item: &Value, key: &str) -> String {
    decode_html(item.get(key).and_then(Value::as_str).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> Value {
        json!({
            "error": "",
            "kink_groups": [{"id":1, "name":"Group"}],
            "kinks": [{"id":"2","name":"Example", "kink_group":"1"}],
            "infotag_groups": [{"id":"1", "name":"General"}],
            "infotags": [
                {"id":1,"name":"Age","type":"text","group_id":1},
                {"id":"3","name":"Gender","type":"list","list":"gender","group_id":"1"},
                {"id":15,"name":"Role","type":"list","list":"subdom","group_id":1},
                {"id":41,"name":"Position","type":"list","list":"position","group_id":1}
            ],
            "listitems": [
                {"id":"1","name":"gender","value":"Female"},
                {"id":2,"name":"subdom","value":"Switch"},
                {"id":3,"name":"position","value":"Top &amp; bottom"}
            ]
        })
    }

    #[test]
    fn accepts_numeric_and_string_ids_and_decodes_labels() {
        let map = MappingList::parse(&fixture()).unwrap();
        assert_eq!(map.infotags[&3].list.as_deref(), Some("gender"));
        assert_eq!(map.listitems[&3].value, "Top & bottom");
        assert_eq!(map.kinks[0].group_id, 1);
    }

    #[test]
    fn rejects_errors_and_missing_or_invalid_sections() {
        for value in [json!({}), json!({"error":"busy"}), json!([])] {
            assert!(MappingList::parse(&value).is_err());
        }
        for key in [
            "infotags",
            "listitems",
            "kinks",
            "kink_groups",
            "infotag_groups",
        ] {
            for bad in [json!([]), json!({}), Value::Null] {
                let mut value = fixture();
                value[key] = bad;
                assert!(MappingList::parse(&value).is_err(), "{key}");
            }
        }
        for (pointer, bad) in [
            ("/error", json!("busy")),
            ("/infotags/0/type", json!("bad")),
            ("/infotags/1/id", json!("bad")),
            ("/infotags/2/type", json!("text")),
            ("/listitems/0/value", json!(" ")),
            ("/listitems/1/id", json!(1)),
            ("/listitems/2/name", json!("gender")),
        ] {
            let mut value = fixture();
            *value.pointer_mut(pointer).unwrap() = bad;
            assert!(MappingList::parse(&value).is_err(), "{pointer}");
        }
    }
}
