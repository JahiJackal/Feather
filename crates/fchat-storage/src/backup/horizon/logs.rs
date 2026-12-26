//! Stage each conversation on the destination volume. Fresh installs stream the
//! original binary records and rebuild the small day index as they go.
use super::*;
use crate::local_day_number;
use io::{BufRead, BufReader, BufWriter};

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

fn validated_records(path: &Path) -> io::Result<Vec<LogRecord>> {
    let data = fs::read(path)?;
    let records = parse_binary_log_bytes(&data);
    let size: usize = records
        .iter()
        .map(|r| 10 + r.sender.len() + r.text.len())
        .sum();
    if size != data.len() {
        return Err(io::Error::other(
            "Incomplete log. Close Horizon and try again.",
        ));
    }
    Ok(records)
}

pub(super) fn copy_log(from: &Path, target: &Path, key: &str) -> io::Result<usize> {
    let src = from.join(key);
    if !regular_file(&src) {
        return Err(io::Error::other("Source file unavailable"));
    }
    let dest = target.join(key);
    let idx = target.join(format!("{key}.idx"));
    let name = index_name(target, key)
        .or_else(|| index_name(from, key))
        .unwrap_or_else(|| {
            if key == "_" {
                "Console".into()
            } else {
                key.trim_start_matches('#').to_owned()
            }
        });
    let initial = dest.try_exists()?.then(|| dest.metadata()).transpose()?;
    let temp = tempfile::tempdir_in(target)?;
    let staged = temp.path().join("staging/logs");
    let added = if let Some(original) = initial {
        // Use the same chronological deduplication as a ZIP restore. Never
        // replace a log whose existing records couldn't be read completely.
        let existing = validated_records(&dest)?;
        let incoming = validated_records(&src)?;
        let old_len = existing.len();
        let records = merge_log_records(existing, incoming);
        if records.len() == old_len && regular_file(&idx) {
            return Ok(0);
        }
        LogStore::new(temp.path())
            .write_records("staging", key, &name, &records)
            .map_err(io::Error::other)?;
        let current = dest.metadata()?;
        if current.len() != original.len() || current.modified()? != original.modified()? {
            return Err(io::Error::other(
                "Chat changed during import. Please retry.",
            ));
        }
        records.len() - old_len
    } else {
        fs::create_dir_all(&staged)?;
        let count = stream_log(&src, &staged, key, &name)?;
        if dest.try_exists()? {
            return Err(io::Error::other("Chat opened during import. Please retry."));
        }
        count
    };
    fs::rename(staged.join(key), dest)?;
    fs::rename(staged.join(format!("{key}.idx")), idx)?;
    Ok(added)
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
