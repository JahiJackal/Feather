use fchat_protocol::{FksRequest, Gender, MappingList};
use fchat_storage::SavedSearch;

pub(super) const LABELS: [&str; 7] = [
    "Kinks",
    "Genders",
    "Orientations",
    "Languages",
    "Furry preferences",
    "Roles",
    "Positions",
];
const KEYS: [&str; 6] = [
    "gender",
    "orientation",
    "languagepreference",
    "furrypref",
    "subdom",
    "position",
];

fn lists(s: &mut SavedSearch) -> [&mut Vec<String>; 6] {
    [
        &mut s.genders,
        &mut s.orientations,
        &mut s.languages,
        &mut s.furryprefs,
        &mut s.roles,
        &mut s.positions,
    ]
}

pub(super) fn options(map: Option<&MappingList>, index: usize) -> Vec<(u64, String)> {
    let mut values: Vec<_> = if index == 0 {
        map.into_iter()
            .flat_map(|m| &m.kinks)
            .map(|k| (k.id, k.name.clone()))
            .collect()
    } else {
        map.into_iter()
            .flat_map(|m| m.listitems.values())
            .filter(|v| v.name == KEYS[index - 1])
            .map(|v| (0, v.value.clone()))
            .collect()
    };
    if index == 1 && values.is_empty() {
        values.extend(Gender::ALL.iter().map(|g| (0, g.as_str().to_owned())));
    }
    values.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    values.dedup();
    values
}

pub(super) fn selected(s: &mut SavedSearch, index: usize) -> Vec<(u64, String)> {
    if index == 0 {
        s.kinks.clone()
    } else {
        lists(s)[index - 1].iter().map(|v| (0, v.clone())).collect()
    }
}

pub(super) fn toggle(s: &mut SavedSearch, index: usize, item: (u64, String)) {
    if index == 0 {
        if s.kinks.iter().any(|v| v.0 == item.0) {
            s.kinks.retain(|v| v.0 != item.0);
        } else if s.kinks.len() < 5 {
            s.kinks.push(item);
        }
    } else {
        let list = &mut lists(s)[index - 1];
        if list.contains(&item.1) {
            list.retain(|v| v != &item.1);
        } else {
            list.push(item.1);
        }
    }
}

pub(super) fn reconcile(s: &mut SavedSearch, map: &MappingList) -> bool {
    let mut removed = false;
    let mut ids = std::collections::HashSet::new();
    s.kinks.retain_mut(|(id, label)| {
        if let Some(k) = map.kinks.iter().find(|k| k.id == *id) {
            if ids.len() < 5 && ids.insert(*id) {
                label.clone_from(&k.name);
                return true;
            }
        }
        removed = true;
        false
    });
    for (i, list) in lists(s).into_iter().enumerate() {
        if list.is_empty() {
            continue;
        }
        let valid = options(Some(map), i + 1);
        let len = list.len();
        list.retain(|v| valid.iter().any(|(_, label)| label == v));
        removed |= list.len() != len;
    }
    removed
}

pub(super) fn request(s: &mut SavedSearch) -> FksRequest {
    for list in lists(s) {
        list.sort();
        list.dedup();
    }
    FksRequest {
        kinks: s.kinks.iter().map(|p| p.0).collect(),
        genders: s.genders.clone(),
        orientations: s.orientations.clone(),
        languages: s.languages.clone(),
        furryprefs: s.furryprefs.clone(),
        roles: s.roles.clone(),
        positions: s.positions.clone(),
    }
}

pub(super) fn summary(s: &SavedSearch) -> String {
    let mut labels: Vec<_> = s.kinks.iter().map(|(_, v)| v.as_str()).collect();
    for list in [
        &s.genders,
        &s.orientations,
        &s.languages,
        &s.furryprefs,
        &s.roles,
        &s.positions,
    ] {
        labels.extend(list.iter().map(String::as_str));
    }
    labels.join(" · ")
}
