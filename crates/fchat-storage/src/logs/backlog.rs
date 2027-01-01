use super::{decode_record, LogError, LogRecord, LogStore};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

#[derive(Default)]
pub struct BacklogPage {
    /// Exclusive end offsets and records in chronological order.
    pub records: Vec<(u64, LogRecord)>,
    /// Zero at the beginning of the log or an invalid trailer.
    pub before: u64,
}

impl LogStore {
    /// Reverse-scan from EOF using the 2-byte trailer to load the last `limit` records in O(limit) seeks.
    pub fn get_backlog(
        &self,
        character: &str,
        conv_key: &str,
        limit: usize,
    ) -> Result<Vec<LogRecord>, LogError> {
        Ok(self
            .backlog_page(character, conv_key, None, limit)?
            .records
            .into_iter()
            .map(|(_, record)| record)
            .collect())
    }

    /// Read up to limit complete records ending at or before a previous page boundary.
    pub fn backlog_page(
        &self,
        character: &str,
        conv_key: &str,
        before: Option<u64>,
        limit: usize,
    ) -> Result<BacklogPage, LogError> {
        let data_path = self.data_path(character, conv_key);
        if !data_path.exists() || limit == 0 {
            return Ok(BacklogPage::default());
        }
        let mut file = File::open(&data_path)?;
        let len = file.metadata()?.len();
        let mut cursor = before.unwrap_or(len);
        if cursor > len {
            return Ok(BacklogPage::default());
        }
        let mut records = Vec::with_capacity(limit);

        while cursor >= 2 && records.len() < limit {
            file.seek(SeekFrom::Start(cursor - 2))?;
            let mut trailer = [0u8; 2];
            file.read_exact(&mut trailer)?;
            let body_len = u16::from_le_bytes(trailer) as u64;
            if body_len < 8 || cursor < body_len + 2 {
                break;
            }
            let record_start = cursor - 2 - body_len;
            file.seek(SeekFrom::Start(record_start))?;
            let mut body = vec![0u8; body_len as usize];
            file.read_exact(&mut body)?;
            if let Ok(rec) = decode_record(&body) {
                records.push((cursor, rec));
            } else {
                break;
            }
            cursor = record_start;
        }

        records.reverse();
        let before = if records.len() == limit { cursor } else { 0 };
        Ok(BacklogPage { records, before })
    }
}

impl LogRecord {
    pub fn hide_visualiser_metadata(&mut self) {
        if self.msg_type == super::LogMessageType::Action {
            if let Some((visible, _)) =
                fchat_protocol::shared_visualiser::Packet::extract_action(&self.text)
            {
                self.text.truncate(visible.len());
            }
        }
    }
}
