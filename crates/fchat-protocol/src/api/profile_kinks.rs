use super::{decode_html, parse_kink_children, CustomKink, HashMap, Value};

fn choice(value: &str) -> &str {
    if value == "favorite" {
        "fave"
    } else {
        value
    }
}

pub(super) fn parse(val: &Value) -> (HashMap<String, String>, Vec<CustomKink>) {
    let mut customs = Vec::new();
    let mut parents = HashMap::new();
    if let Some(obj) = val.get("custom_kinks").and_then(Value::as_object) {
        for (key, v) in obj {
            let Ok(id) = key.parse::<u64>() else { continue };
            parents.insert(id, customs.len());
            let text =
                |key: &str| decode_html(v.get(key).and_then(Value::as_str).unwrap_or_default());
            customs.push(CustomKink {
                id,
                name: text("name"),
                description: text("description"),
                choice: choice(v.get("choice").and_then(Value::as_str).unwrap_or("")).to_owned(),
                children: parse_kink_children(v.get("children")),
            });
        }
    }
    let mut kinks = HashMap::new();
    if let Some(obj) = val.get("kinks").and_then(Value::as_object) {
        for (key, value) in obj {
            // Stock entries may refer to a parent instead of carrying their own choice.
            if let Some(parent) = value.as_u64().or_else(|| value.as_str()?.parse().ok()) {
                if let (Some(&i), Ok(child)) = (parents.get(&parent), key.parse::<u64>()) {
                    if !customs[i].children.contains(&child) {
                        customs[i].children.push(child);
                    }
                }
            } else if let Some(raw) = value.as_str() {
                kinks.insert(key.clone(), choice(raw).to_owned());
            }
        }
    }
    (kinks, customs)
}

#[test]
fn normalizes_numeric_links_and_favorites() {
    let (stock, custom) = parse(&serde_json::json!({
        "kinks":{"10":42,"11":"42","12":"favorite","13":444},
        "custom_kinks":{"42":{"choice":"favorite","children":[10]}}
    }));
    assert_eq!(stock.len(), 1);
    assert_eq!(stock["12"], "fave");
    assert_eq!(custom[0].choice, "fave");
    assert_eq!(custom[0].children, [10, 11]);
}
