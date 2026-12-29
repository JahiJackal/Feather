//! Only binary chat histories cross the network. Rebuild indexes in local time.
use super::{log_restore, LogRecord, LogStore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Conversation {
    character: String,
    key: String,
    name: String,
}

pub const MAX_BYTES: usize = 256 * 1024 * 1024;

pub(super) fn valid(s: &str) -> bool {
    let base = s.split('.').next().unwrap().trim().to_ascii_uppercase();
    !s.is_empty()
        && s.len() <= 255
        && !s.starts_with('.')
        && !s.ends_with([' ', '.'])
        && !s.chars().any(char::is_control)
        && s == crate::safe_path_component(s)
        && !s.to_ascii_lowercase().ends_with(".idx")
        && !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !matches!(
            base.as_bytes(),
            [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']
        )
}

pub(super) fn check(path: &Path, dir: bool) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(m) if (dir && m.is_dir()) || (!dir && m.is_file()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        _ => Err(io::Error::other("Unsafe log path")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    bytes: u64,
    modified: std::time::SystemTime,
}

fn stamp(m: fs::Metadata) -> io::Result<Stamp> {
    if !m.is_file() {
        return Err(io::Error::other("Invalid log file"));
    }
    Ok(Stamp {
        bytes: m.len(),
        modified: m.modified()?,
    })
}

// Stat each log without opening the history or reading index headers.
// Only selected conversations need a display name for the remote index.
pub fn inventory(store: &LogStore) -> io::Result<BTreeMap<String, (Conversation, Stamp)>> {
    let mut result = BTreeMap::new();
    let entries = match fs::read_dir(store.root_dir()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(result),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let Ok(character) = entry.file_name().into_string() else {
            continue;
        };
        if !valid(&character) || character == "_" || !entry.file_type()?.is_dir() {
            continue;
        }
        let dir = entry.path().join("logs");
        match dir.symlink_metadata() {
            Ok(m) if !m.is_dir() => continue,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
            _ => (),
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let Ok(file) = entry.file_name().into_string() else {
                continue;
            };
            let Some(key) = file.strip_suffix(".idx") else {
                continue;
            };
            if !valid(key) || !entry.file_type()?.is_file() {
                continue;
            }
            let m = match dir.join(key).symlink_metadata() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                m => m?,
            };
            if !m.is_file() {
                continue;
            }
            let item = Conversation {
                character: character.clone(),
                key: key.into(),
                name: String::new(),
            };
            if result.insert(item.id(), (item, stamp(m)?)).is_some() {
                return Err(io::Error::other(
                    "Duplicate character log paths differing only in case",
                ));
            }
        }
    }
    Ok(result)
}

impl Conversation {
    pub fn id(&self) -> String {
        format!(
            "{:x}",
            Sha256::new()
                .chain_update(self.character.to_ascii_lowercase())
                .chain_update([0])
                .chain_update(&self.key)
                .finalize()
        )
    }

    pub fn stamp(&self, store: &LogStore) -> io::Result<Stamp> {
        stamp(self.path(store)?.symlink_metadata()?)
    }

    pub fn prepare(&mut self, store: &LogStore) -> io::Result<(Stamp, Vec<u8>)> {
        let before = self.stamp(store)?;
        let mut header = Vec::new();
        fs::File::open(
            store
                .logs_dir(&self.character)
                .join(format!("{}.idx", self.key)),
        )?
        .take(256)
        .read_to_end(&mut header)?;
        self.name = crate::read_index_header_name(&header).unwrap_or_else(|| self.key.clone());
        let data = self.read(store)?;
        if before != self.stamp(store)? || data.len() as u64 != before.bytes {
            return Err(io::Error::other("Log changed while reading"));
        }
        validate(&data)?;
        Ok((before, data))
    }

    // A merge may also include unsent local messages. Only acknowledge a
    // received snapshot if it exactly matches the resulting history.
    pub fn matching_stamp(&self, store: &LogStore, data: &[u8]) -> io::Result<Option<Stamp>> {
        let before = self.stamp(store)?;
        if before.bytes != data.len() as u64 {
            return Ok(None);
        }
        let mut file = fs::File::open(self.path(store)?)?;
        let mut buf = [0; 16384];
        for chunk in data.chunks(buf.len()) {
            file.read_exact(&mut buf[..chunk.len()])?;
            if chunk != &buf[..chunk.len()] {
                return Ok(None);
            }
        }
        Ok((self.stamp(store)? == before).then_some(before))
    }

    fn path(&self, store: &LogStore) -> io::Result<PathBuf> {
        if !valid(&self.character)
            || self.character == "_"
            || !valid(&self.key)
            || self.name.len() > 255
        {
            return Err(io::Error::other("Invalid sync conversation"));
        }
        let parent = crate::character_dir(store.root_dir(), &self.character);
        check(&parent, true)?;
        let dir = parent.join("logs");
        check(&dir, true)?;
        check(&dir.join(format!("{}.idx", self.key)), false)?;
        let path = dir.join(&self.key);
        check(&path, false)?;
        Ok(path)
    }

    pub fn read(&self, store: &LogStore) -> io::Result<Vec<u8>> {
        let path = self.path(store)?;
        match fs::File::open(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(vec![]),
            file => {
                let mut data = Vec::new();
                file?.take(MAX_BYTES as u64 + 1).read_to_end(&mut data)?;
                if data.len() > MAX_BYTES {
                    return Err(io::Error::other("Conversation exceeds 256 MiB"));
                }
                Ok(data)
            }
        }
    }

    pub fn apply(&self, store: &LogStore, data: &[u8]) -> io::Result<usize> {
        let path = self.path(store)?;
        let incoming = log_restore::validated_records(data)?;
        log_restore::restore(
            path.parent().unwrap(),
            &self.key,
            Some(self.name.clone()),
            log_restore::Source::Sync(incoming),
            true,
        )
    }
}

// Validate even identical histories during a full pass, without allocating
// decoded messages for a potentially large log.
fn validate(mut bytes: &[u8]) -> io::Result<()> {
    let invalid = || io::Error::other("Damaged binary chat log");
    while !bytes.is_empty() {
        let header = bytes.get(..6).ok_or_else(invalid)?;
        let sender = header[5] as usize;
        let kind = crate::LogMessageType::from_u8(header[4]);
        if kind as u8 != header[4] || (kind == crate::LogMessageType::Event && sender != 0) {
            return Err(invalid());
        }
        let text = 8 + sender;
        let len = bytes.get(text - 2..text).ok_or_else(invalid)?;
        let end = text + u16::from_le_bytes([len[0], len[1]]) as usize;
        let trailer = bytes.get(end..end + 2).ok_or_else(invalid)?;
        if u16::from_le_bytes([trailer[0], trailer[1]]) as usize != end
            || std::str::from_utf8(&bytes[6..text - 2]).is_err()
            || std::str::from_utf8(&bytes[text..end]).is_err()
        {
            return Err(invalid());
        }
        bytes = &bytes[end + 2..];
    }
    Ok(())
}

// Use the higher occurrence count on either side. A repeated message sent
// twice in one second is distinct, even when the other device has only one.
pub(super) fn merge(mut local: Vec<LogRecord>, remote: Vec<LogRecord>) -> Vec<LogRecord> {
    fn id(r: &LogRecord) -> [u8; 32] {
        Sha256::new()
            .chain_update(r.time.timestamp().to_le_bytes())
            .chain_update([r.msg_type as u8, r.sender.len() as u8])
            .chain_update(&r.sender)
            .chain_update(&r.text)
            .finalize()
            .into()
    }
    let mut counts = HashMap::<_, usize>::new();
    for r in &local {
        *counts.entry(id(r)).or_default() += 1;
    }
    for r in remote {
        let n = counts.entry(id(&r)).or_default();
        if *n > 0 {
            *n -= 1
        } else {
            local.push(r)
        }
    }
    local.sort_by_key(|r| r.time.timestamp());
    local
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_unsafe_paths_and_broken_records() {
        let dir = tempfile::tempdir().unwrap();
        let logs = LogStore::new(dir.path());
        for key in [
            "..", "../bob", r"a\b", "foo.idx", "nul", "COM1.txt", "a:stream", "foo.",
        ] {
            assert!(!valid(key), "{key}");
        }
        assert!(valid("comp"));
        let item = Conversation {
            character: "Alice".into(),
            key: "bob".into(),
            name: "Bob".into(),
        };
        assert!(item.apply(&logs, b"incomplete").is_err());
        assert!(!logs.logs_dir("Alice").exists());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path(), dir.path().join("Alice")).unwrap();
            assert!(item.read(&logs).is_err());
        }
    }
}
