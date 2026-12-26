//! Lightweight persistent cache of decoded media dimensions (`url -> [width, height]`).
//!
//! Survives RAM/VRAM texture evictions and app restarts so chat picture embeds and profile
//! inline images immediately reserve their exact final layout box while reloading, preventing
//! multi-frame chat reorganization and scroll jumps.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FILE_NAME: &str = "media_dimensions.json";
const LOCK_NAME: &str = "media_dimensions.lock";
const MAX_ENTRIES: usize = 2048;
const FLUSH_DEBOUNCE: Duration = Duration::from_secs(2);

pub(super) struct MediaDimensions {
    entries: HashMap<String, ([u32; 2], u64)>,
    seq: u64,
    pending: Arc<Mutex<HashMap<String, [u32; 2]>>>,
    dirty_since: Option<Instant>,
}

impl Default for MediaDimensions {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            seq: 0,
            pending: Arc::new(Mutex::new(HashMap::new())),
            dirty_since: None,
        }
    }
}

fn read_entries(path: &Path) -> io::Result<Vec<(String, [u32; 2])>> {
    match File::open(path) {
        Ok(file) => Ok(serde_json::from_reader(BufReader::new(file))?),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

fn flush_disk(dir: &Path, pending: &Mutex<HashMap<String, [u32; 2]>>) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(LOCK_NAME))?;
    lock.lock()?;
    let changes = std::mem::take(&mut *pending.lock().unwrap());
    if changes.is_empty() {
        return Ok(());
    }
    let path = dir.join(FILE_NAME);
    let mut ordered = match read_entries(&path) {
        Ok(list) => list,
        Err(_) => Vec::new(),
    };
    let mut index: HashMap<String, usize> = HashMap::with_capacity(ordered.len());
    for (idx, (url, _)) in ordered.iter().enumerate() {
        index.insert(url.clone(), idx);
    }
    let mut changed = false;
    for (url, size) in changes {
        if let Some(&idx) = index.get(&url) {
            if ordered[idx].1 != size {
                ordered[idx].1 = size;
                changed = true;
            }
        } else {
            index.insert(url.clone(), ordered.len());
            ordered.push((url, size));
            changed = true;
        }
    }
    if !changed {
        return Ok(());
    }
    if ordered.len() > MAX_ENTRIES {
        let excess = ordered.len() - MAX_ENTRIES;
        ordered.drain(..excess);
    }
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    {
        let mut writer = BufWriter::new(&mut file);
        serde_json::to_writer(&mut writer, &ordered)?;
        writer.flush()?;
    }
    file.persist(&path)?;
    Ok(())
}

impl MediaDimensions {
    pub(super) fn load(dir: &Path) -> Self {
        let mut this = Self::default();
        if let Ok(list) = read_entries(&dir.join(FILE_NAME)) {
            let start = list.len().saturating_sub(MAX_ENTRIES);
            for (url, size) in list.into_iter().skip(start) {
                if size[0] > 0 && size[1] > 0 {
                    this.seq += 1;
                    this.entries.insert(url, (size, this.seq));
                }
            }
        }
        this
    }

    pub(super) fn get(&self, url: &str) -> Option<[u32; 2]> {
        self.entries.get(url).map(|(size, _)| *size)
    }

    pub(super) fn record(&mut self, url: &str, size: [u32; 2], persist: bool) {
        if size[0] == 0 || size[1] == 0 {
            return;
        }
        self.seq += 1;
        let changed = self
            .entries
            .insert(url.to_owned(), (size, self.seq))
            .is_none_or(|(prev, _)| prev != size);
        if self.entries.len() > MAX_ENTRIES + 128 {
            self.prune();
        }
        if persist && changed {
            self.pending.lock().unwrap().insert(url.to_owned(), size);
            if self.dirty_since.is_none() {
                self.dirty_since = Some(Instant::now());
            }
        }
    }

    pub(super) fn flush_if_due(&mut self, dir: &Path, rt: &tokio::runtime::Handle) {
        if !self
            .dirty_since
            .is_some_and(|t| t.elapsed() >= FLUSH_DEBOUNCE)
        {
            return;
        }
        self.dirty_since = None;
        let dir = dir.to_path_buf();
        let pending = self.pending.clone();
        rt.spawn_blocking(move || {
            if let Err(err) = flush_disk(&dir, &pending) {
                tracing::warn!("Could not persist media dimensions: {err}");
            }
        });
    }

    fn prune(&mut self) {
        if self.entries.len() <= MAX_ENTRIES {
            return;
        }
        let mut seqs: Vec<u64> = self.entries.values().map(|(_, seq)| *seq).collect();
        let drop_count = seqs.len() - MAX_ENTRIES;
        let (_, &mut cutoff, _) = seqs.select_nth_unstable(drop_count);
        self.entries.retain(|_, (_, seq)| *seq > cutoff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_and_reloads_dimensions_across_restart_and_caps_size() {
        let tmp = tempfile::tempdir().unwrap();
        let mut dims = MediaDimensions::load(tmp.path());
        dims.record("https://example.com/a.png", [800, 600], true);
        dims.record("https://example.com/b.jpg", [1200, 900], true);
        dims.record("https://example.com/a.png", [800, 600], true);
        flush_disk(tmp.path(), &dims.pending).unwrap();

        let reloaded = MediaDimensions::load(tmp.path());
        assert_eq!(reloaded.get("https://example.com/a.png"), Some([800, 600]));
        assert_eq!(reloaded.get("https://example.com/b.jpg"), Some([1200, 900]));
        assert_eq!(reloaded.get("https://example.com/missing.png"), None);
    }

    #[test]
    fn prunes_oldest_entries_when_exceeding_cap() {
        let mut dims = MediaDimensions::default();
        for i in 0..(MAX_ENTRIES + 200) {
            dims.record(&format!("https://example.com/{i}.png"), [640, 480], false);
        }
        assert!(dims.entries.len() <= MAX_ENTRIES + 128);
        assert_eq!(
            dims.get(&format!("https://example.com/{}.png", MAX_ENTRIES + 199)),
            Some([640, 480])
        );
        assert_eq!(dims.get("https://example.com/0.png"), None);
    }
}
