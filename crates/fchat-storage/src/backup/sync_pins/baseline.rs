//! A checkpoint needs to recognize an unchanged draft, never to restore its text.
use super::{lookup_char, CharacterPins, PinsSnapshot, SyncDraft};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncBaseline {
    settings: PinsSnapshot,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    drafts: BTreeMap<String, BTreeMap<String, DraftStamp>>,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
struct DraftStamp {
    message: Option<[u8; 32]>,
    ad: Option<[u8; 32]>,
}

pub struct MergedPins {
    pub desired: PinsSnapshot,
    pub baseline: SyncBaseline,
    pub conflicts: usize,
    pub campaigns_unsupported: bool,
}

fn stamp(text: &str) -> Option<[u8; 32]> {
    (!text.is_empty()).then(|| Sha256::digest(text.as_bytes()).into())
}

// None denotes a conflict. Leave that buffer local and out of the new baseline
// so neither version wins on the next pass, even if the initiator changes.
fn merge_text<'a>(local: &'a str, remote: &'a str, base: Option<[u8; 32]>) -> Option<&'a str> {
    if local == remote || stamp(remote) == base {
        Some(local)
    } else if stamp(local) == base || local.is_empty() {
        Some(remote)
    } else if remote.is_empty() {
        Some(local)
    } else {
        None
    }
}

// Read snapshots created before checkpoints stopped saving draft text.
impl From<PinsSnapshot> for SyncBaseline {
    fn from(mut settings: PinsSnapshot) -> Self {
        let mut drafts = BTreeMap::new();
        settings.characters.retain(|name, pins| {
            if !pins.drafts.is_empty() {
                let entries = std::mem::take(&mut pins.drafts)
                    .into_iter()
                    .map(|(key, d)| {
                        (
                            key,
                            DraftStamp {
                                message: stamp(&d.message),
                                ad: stamp(&d.ad),
                            },
                        )
                    })
                    .collect();
                drafts.insert(name.to_ascii_lowercase(), entries);
            }
            !pins.is_empty()
        });
        Self { settings, drafts }
    }
}

impl SyncBaseline {
    pub fn hash(&self) -> std::io::Result<[u8; 32]> {
        Ok(Sha256::digest(serde_json::to_vec(self)?).into())
    }

    /// Label newly recorded uses before sending. The disk snapshot stays
    /// untouched until the merged settings pass the local change check.
    pub fn attribute_usage(&self, snapshot: &mut PinsSnapshot, device: &str) {
        for (name, pins) in &mut snapshot.characters {
            super::usage::attribute(pins, lookup_char(&self.settings.characters, name), device);
        }
    }

    pub fn skip_drafts(&mut self) {
        self.drafts.clear();
    }

    pub fn merge(&self, local: &PinsSnapshot, remote: &PinsSnapshot, client: bool) -> MergedPins {
        let local_supports = local.supports_ad_campaigns
            || local
                .characters
                .values()
                .any(|c| !c.ad_campaigns.is_empty());
        let remote_supports = remote.supports_ad_campaigns
            || remote
                .characters
                .values()
                .any(|c| !c.ad_campaigns.is_empty());
        let campaigns_supported = local_supports && remote_supports;

        let (first, second) = if client {
            (local, remote)
        } else {
            (remote, local)
        };
        let mut settings = PinsSnapshot::merge_settings(first, second, &self.settings);
        let mut desired = settings.clone();
        if campaigns_supported {
            settings.supports_ad_campaigns = true;
            desired.supports_ad_campaigns = local.supports_ad_campaigns;
        } else {
            // Preserve local presets without recording them in the shared baseline,
            // so a legacy peer's omission never deletes presets and a later upgrade
            // merges them cleanly.
            settings.supports_ad_campaigns = false;
            for pins in settings.characters.values_mut() {
                pins.ad_campaigns.clear();
            }
            settings.characters.retain(|_, pins| !pins.is_empty());

            desired.supports_ad_campaigns = local.supports_ad_campaigns;
            let mut local_campaigns: BTreeMap<String, Vec<crate::SavedAdCampaign>> = BTreeMap::new();
            for (name, pins) in &local.characters {
                if !pins.ad_campaigns.is_empty() {
                    local_campaigns.insert(name.to_ascii_lowercase(), pins.ad_campaigns.clone());
                }
            }
            for (name, pins) in &mut desired.characters {
                pins.ad_campaigns = local_campaigns
                    .remove(&name.to_ascii_lowercase())
                    .unwrap_or_default();
            }
            for name in local.characters.keys() {
                if let Some(remaining) = local_campaigns.remove(&name.to_ascii_lowercase()) {
                    desired
                        .characters
                        .entry(name.clone())
                        .or_insert_with(CharacterPins::default)
                        .ad_campaigns = remaining;
                }
            }
            desired.characters.retain(|_, pins| !pins.is_empty());
        }
        let mut baseline = Self {
            settings,
            drafts: BTreeMap::new(),
        };
        let mut conflicts = 0;
        let mut names = BTreeMap::new();
        for name in first.characters.keys().chain(second.characters.keys()) {
            if super::valid(name) && name != "_" {
                names.entry(name.to_ascii_lowercase()).or_insert(name);
            }
        }
        let empty = SyncDraft::default();
        let no_pins = CharacterPins::default();
        for (id, name) in names {
            let a = &lookup_char(&local.characters, name)
                .unwrap_or(&no_pins)
                .drafts;
            let b = &lookup_char(&remote.characters, name)
                .unwrap_or(&no_pins)
                .drafts;
            let old = self.drafts.get(&id);
            for key in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
                let l = a.get(key).unwrap_or(&empty);
                let r = b.get(key).unwrap_or(&empty);
                let prev = old.and_then(|map| map.get(key));
                let message = merge_text(&l.message, &r.message, prev.and_then(|d| d.message));
                let ad = merge_text(&l.ad, &r.ad, prev.and_then(|d| d.ad));
                conflicts += usize::from(message.is_none()) + usize::from(ad.is_none());
                let agreed = DraftStamp {
                    message: message.and_then(stamp),
                    ad: ad.and_then(stamp),
                };
                if agreed != DraftStamp::default() {
                    baseline
                        .drafts
                        .entry(id.clone())
                        .or_default()
                        .insert(key.clone(), agreed);
                }
                let draft = SyncDraft {
                    message: message.unwrap_or(&l.message).to_owned(),
                    ad: ad.unwrap_or(&l.ad).to_owned(),
                };
                if !draft.is_empty() {
                    desired
                        .characters
                        .entry(name.clone())
                        .or_insert_with(CharacterPins::default)
                        .drafts
                        .insert(key.clone(), draft);
                }
            }
        }
        MergedPins {
            desired,
            baseline,
            conflicts,
            campaigns_unsupported: local_supports && !campaigns_supported,
        }
    }
}
