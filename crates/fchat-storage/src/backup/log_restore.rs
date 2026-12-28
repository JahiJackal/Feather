//! Stage each conversation on the destination volume. Fresh installs stream the
//! original binary records and rebuild the small day index as they go.
use super::horizon::regular_file;
use super::*;
use crate::local_day_number;
use io::{BufRead, BufReader, BufWriter};
use std::{fs, io};

fn index_name(dir: &Path, key: &str) -> Option<String> {
    let path = dir.join(format!("{key}.idx"));
    if !regular_file(&path) {
        return None;
    }
    let mut bytes = vec![];
    File::open(path)
        .ok()?
        .take(256)
        .read_to_end(&mut bytes)
        .ok()?;
    read_index_header_name(&bytes)
}

pub(super) fn validated_records(data: &[u8]) -> io::Result<Vec<LogRecord>> {
    let records = parse_binary_log_bytes(data);
    let mut offset = 0;
    for r in &records {
        let sender = offset + 6;
        let text = sender + r.sender.len() + 2;
        if data[offset + 4] != r.msg_type as u8
            || data.get(sender..sender + r.sender.len()) != Some(r.sender.as_bytes())
            || data.get(text..text + r.text.len()) != Some(r.text.as_bytes())
            || (r.msg_type == LogMessageType::Event && !r.sender.is_empty())
        {
            return Err(io::Error::other("Log cannot be rewritten losslessly"));
        }
        offset = text + r.text.len() + 2;
    }
    if offset != data.len() {
        return Err(io::Error::other("Incomplete or corrupt log"));
    }
    Ok(records)
}

pub(super) enum Source<'a> {
    Folder(&'a Path),
    Archive(Vec<LogRecord>),
    Sync(Vec<LogRecord>),
}

type Stamp = Option<(u64, std::time::SystemTime)>;

fn stamp(path: &Path) -> io::Result<Stamp> {
    match path.symlink_metadata() {
        Ok(m) if m.is_file() => Ok(Some((m.len(), m.modified()?))),
        Ok(_) => Err(io::Error::other(format!(
            "Expected a regular file at {}",
            path.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(super) fn restore(
    target: &Path,
    key: &str,
    name: Option<String>,
    source: Source<'_>,
    merge: bool,
) -> io::Result<usize> {
    if key.is_empty()
        || key.starts_with('.')
        || key != crate::safe_path_component(key)
        || key.to_ascii_lowercase().ends_with(".idx")
    {
        return Err(io::Error::other("Invalid conversation filename"));
    }
    fs::create_dir_all(target)?;
    let dest = target.join(key);
    let idx = target.join(format!("{key}.idx"));
    let initial = (stamp(&dest)?, stamp(&idx)?);
    let syncing = matches!(source, Source::Sync(_));
    let folder = match &source {
        Source::Folder(dir) => Some(*dir),
        Source::Archive(_) | Source::Sync(_) => None,
    };
    let name = name
        .or_else(|| index_name(target, key))
        .or_else(|| folder.and_then(|dir| index_name(dir, key)))
        .unwrap_or_else(|| {
            if key == "_" {
                "Console".into()
            } else {
                key.trim_start_matches('#').to_owned()
            }
        });
    let temp = tempfile::tempdir_in(target)?;
    let store = LogStore::new(temp.path());
    let staged = store.logs_dir("staging");
    let src = folder.map(|dir| dir.join(key));
    let before = src.as_deref().map(stamp).transpose()?;
    let count = match source {
        Source::Folder(dir) if initial.0.is_none() => {
            fs::create_dir_all(&staged)?;
            stream_log(&dir.join(key), &staged, key, &name)?
        }
        source => {
            let incoming = match source {
                Source::Folder(dir) => validated_records(&fs::read(dir.join(key))?)?,
                Source::Archive(records) | Source::Sync(records) => records,
            };
            let existing = if merge && initial.0.is_some() {
                validated_records(&fs::read(&dest)?)?
            } else {
                Vec::new()
            };
            let old_len = existing.len();
            let records = if syncing {
                super::sync_logs::merge(existing, incoming)
            } else if merge && old_len > 0 {
                merge_log_records(existing, incoming)
            } else {
                let mut records = incoming;
                if merge {
                    records.sort_by_key(|record| record.time.timestamp());
                }
                records
            };
            if (syncing || folder.is_some()) && records.len() == old_len && initial.1.is_some() {
                return Ok(0);
            }
            if records.iter().any(|r| {
                r.sender.len() > 255
                    || 8 + r.sender.len() + r.text.len() > u16::MAX as usize
                    || u32::try_from(r.time.timestamp()).is_err()
            }) {
                return Err(io::Error::other("Message exceeds Horizon log limits"));
            }
            store
                .write_records("staging", key, &name, &records)
                .map_err(io::Error::other)?;
            // Folder reports count additions. ZIP reports count restored records.
            if syncing || folder.is_some() {
                records.len() - old_len
            } else {
                records.len()
            }
        }
    };
    if before != src.as_deref().map(stamp).transpose()? {
        return Err(io::Error::other(
            "Horizon log changed during import. Close Horizon and retry.",
        ));
    }
    publish(temp, target, key, initial)?;
    Ok(count)
}

fn publish(
    temp: tempfile::TempDir,
    target: &Path,
    key: &str,
    initial: (Stamp, Stamp),
) -> io::Result<()> {
    let _writer = crate::logs::LOG_WRITE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let dest = target.join(key);
    let idx = target.join(format!("{key}.idx"));
    let staged = LogStore::new(temp.path()).logs_dir("staging");
    let saved_index = temp.path().join("prior-index");
    if initial.1.is_some() {
        fs::copy(&idx, &saved_index)?;
    }
    if initial != (stamp(&dest)?, stamp(&idx)?) {
        return Err(io::Error::other(
            "Chat changed during import. Please retry.",
        ));
    }
    // Publish the rebuildable index first. The original history stays at its
    // path until the last rename succeeds, even if the process is interrupted.
    fs::rename(staged.join(format!("{key}.idx")), &idx)?;
    if let Err(err) = fs::rename(staged.join(key), &dest) {
        let rollback = if initial.1.is_some() {
            fs::rename(&saved_index, &idx)
        } else {
            fs::remove_file(&idx)
        };
        if let Err(recovery) = rollback {
            let dir = temp.keep();
            return Err(io::Error::other(format!(
                "{err}. Index rollback failed ({recovery}). Recovery files at {}",
                dir.display()
            )));
        }
        return Err(err);
    }
    Ok(())
}

fn stream_log(src: &Path, staged: &Path, key: &str, name: &str) -> io::Result<usize> {
    let mut input = BufReader::new(File::open(src)?);
    let mut output = BufWriter::new(File::create(staged.join(key))?);
    let mut index = BufWriter::new(File::create(staged.join(format!("{key}.idx")))?);
    let n = name.len().min(255);
    index.write_all(&[n as u8])?;
    index.write_all(&name.as_bytes()[..n])?;
    let mut last_day = None;
    let mut offset = 0u64;
    let mut count = 0;
    let mut record = Vec::new();
    while !input.fill_buf()?.is_empty() {
        // Timestamp, type, sender length, sender, text length, text, record length.
        record.resize(6, 0);
        input.read_exact(&mut record)?;
        let header = 8 + record[5] as usize;
        record.resize(header, 0);
        input.read_exact(&mut record[6..])?;
        let length = header + u16::from_le_bytes([record[header - 2], record[header - 1]]) as usize;
        record.resize(length + 2, 0);
        input.read_exact(&mut record[header..])?;
        if length != u16::from_le_bytes([record[length], record[length + 1]]) as usize {
            return Err(io::Error::other("Invalid log record length"));
        }
        let secs = u32::from_le_bytes(record[..4].try_into().unwrap());
        let day = local_day_number(chrono::DateTime::from_timestamp(i64::from(secs), 0).unwrap());
        if last_day != Some(day) {
            index.write_all(&day.to_le_bytes())?;
            index.write_all(&offset.to_le_bytes()[..5])?;
            last_day = Some(day);
        }
        output.write_all(&record)?;
        offset += record.len() as u64;
        count += 1;
    }
    output.flush()?;
    index.flush()?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_publish_rolls_back_index_and_rejects_concurrent_changes() {
        let target = tempfile::tempdir().unwrap();
        let data = target.path().join("bob");
        let idx = target.path().join("bob.idx");
        fs::write(&data, "old").unwrap();
        fs::write(&idx, "old index").unwrap();
        let initial = (stamp(&data).unwrap(), stamp(&idx).unwrap());
        for concurrent in [false, true] {
            let temp = tempfile::tempdir_in(target.path()).unwrap();
            let staged = LogStore::new(temp.path()).logs_dir("staging");
            fs::create_dir_all(&staged).unwrap();
            fs::write(staged.join("bob.idx"), "new index").unwrap();
            if concurrent {
                fs::write(staged.join("bob"), "replacement").unwrap();
                fs::write(&data, "old + live").unwrap();
            }
            // Without a concurrent change the staged data is deliberately missing,
            // forcing a rollback after the index has already been installed.
            assert!(publish(temp, target.path(), "bob", initial).is_err());
            assert_eq!(fs::read_to_string(&idx).unwrap(), "old index");
            assert_eq!(
                fs::read_to_string(&data).unwrap(),
                if concurrent { "old + live" } else { "old" }
            );
        }
    }
}
