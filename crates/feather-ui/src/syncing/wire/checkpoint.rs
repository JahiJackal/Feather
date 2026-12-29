//! Each device keeps its own file stamps. Exchange only changed identifiers
//! after authentication, never compare wall clocks between computers.
use super::*;
use chrono::{DateTime, Months, Utc};
use fchat_storage::sync_logs::Stamp;
use fchat_storage::sync_pins::SyncBaseline;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    root: PathBuf,
    generation: Uuid,
    verified: DateTime<Utc>,
    files: BTreeMap<String, Stamp>,
    #[serde(default)]
    baseline: Option<SyncBaseline>,
    // Pre-release peers kept a complete snapshot here, including draft text.
    #[serde(default, skip_serializing)]
    pins: Option<PinsSnapshot>,
}

impl Checkpoint {
    fn due(&self, now: DateTime<Utc>) -> bool {
        now < self.verified
            || self
                .verified
                .checked_add_months(Months::new(1))
                .is_none_or(|due| now >= due)
    }
}

pub(super) struct Plan {
    pub full: bool,
    pub items: Vec<Conversation>,
    pub files: BTreeMap<String, Stamp>,
    pub checked: BTreeSet<String>,
    pub pins_base: Option<SyncBaseline>,
    pub pins: Option<SyncBaseline>,
    previous: Option<Checkpoint>,
    generation: Uuid,
}

impl Plan {
    pub fn prepare(
        channel: &mut Channel,
        client: bool,
        logs: &LogStore,
        path: &Path,
        force: bool,
    ) -> io::Result<Self> {
        let mut previous = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Checkpoint>(&bytes).ok());
        let pins_base = previous.as_mut().and_then(|old| {
            old.baseline
                .clone()
                .or_else(|| old.pins.take().map(SyncBaseline::from))
        });
        let now = Utc::now();
        let baseline = previous
            .as_ref()
            .filter(|old| !force && old.root == logs.root_dir() && !old.due(now));
        channel.put(&baseline.map(|c| c.generation))?;
        let peer: Option<Uuid> = channel.get()?;
        let baseline = baseline.filter(|c| Some(c.generation) == peer);
        let full = baseline.is_none();
        let inventory = inventory(logs)?;
        let files: BTreeMap<_, _> = inventory
            .iter()
            .map(|(k, (_, stamp))| (k.clone(), *stamp))
            .collect();
        let mut dirty = BTreeSet::new();
        let mut changed = full;
        if let Some(old) = baseline {
            // Include removed files so a surviving copy can restore them.
            let local: Vec<_> = files
                .keys()
                .chain(old.files.keys().filter(|id| !files.contains_key(*id)))
                .filter(|id| files.get(*id) != old.files.get(*id))
                .collect();
            changed = !local.is_empty();
            dirty.extend(local.iter().map(|id| (*id).clone()));
            // Only one writer at a time, even if both lists exceed socket buffers.
            for sending in [client, !client] {
                if sending {
                    for chunk in local.chunks(512) {
                        channel.put(&chunk)?;
                    }
                    channel.put(&Vec::<String>::new())?;
                } else {
                    loop {
                        let ids: Vec<String> = channel.get()?;
                        if ids.is_empty() {
                            break;
                        }
                        changed = true;
                        dirty.extend(ids.into_iter().filter(|id| files.contains_key(id)));
                    }
                }
            }
        }
        let items = inventory
            .into_iter()
            .filter(|(id, _)| full || dirty.contains(id))
            .map(|(_, (item, _))| item)
            .collect();
        // A one-sided crash during publication leaves different generations.
        // The next run will then perform a complete comparison on both ends.
        let generation = if client {
            let id = baseline
                .filter(|_| !changed)
                .map_or_else(Uuid::new_v4, |old| old.generation);
            channel.put(&id)?;
            id
        } else {
            channel.get()?
        };
        Ok(Self {
            full,
            items,
            files,
            pins_base,
            pins: None,
            previous,
            checked: BTreeSet::new(),
            generation,
        })
    }

    pub fn commit(self, path: &Path, logs: &LogStore) -> io::Result<()> {
        if !self.full
            && self.previous.as_ref().is_some_and(|p| {
                p.generation == self.generation && p.files == self.files && p.baseline == self.pins
            })
        {
            return Ok(());
        }
        let checkpoint = Checkpoint {
            root: logs.root_dir().into(),
            generation: self.generation,
            verified: if self.full {
                Utc::now()
            } else {
                self.previous.unwrap().verified
            },
            files: self.files,
            baseline: self.pins,
            pins: None,
        };
        let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut temp, &checkpoint)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_month_clamps_at_month_end_and_handles_clock_rollback() {
        let verified = "2028-01-31T15:00:00Z".parse().unwrap();
        let c = Checkpoint {
            root: PathBuf::new(),
            generation: Uuid::new_v4(),
            verified,
            files: BTreeMap::new(),
            baseline: None,
            pins: None,
        };
        assert!(!c.due("2028-02-29T14:59:59Z".parse().unwrap()));
        assert!(c.due("2028-02-29T15:00:00Z".parse().unwrap()));
        assert!(c.due("2027-12-01T00:00:00Z".parse().unwrap()));
    }
}
