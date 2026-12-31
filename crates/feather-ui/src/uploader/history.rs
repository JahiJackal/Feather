use super::{request::Uploaded, ActiveUpload};
use std::collections::VecDeque;

const CAPACITY: usize = 50;

pub(crate) struct Entry {
    pub id: u64,
    pub filename: String,
    pub provider: String,
    pub time: String,
    pub url: String,
    pub deletion_url: Option<String>,
}

#[derive(Default)]
pub(crate) struct UploadHistory {
    pub entries: VecDeque<Entry>,
    pub confirm_delete: Option<u64>,
}

impl UploadHistory {
    pub(super) fn record(&mut self, done: &ActiveUpload, upload: &Uploaded) {
        self.entries.push_front(Entry {
            id: done.id,
            filename: done.filename.clone(),
            provider: done.provider_label.clone(),
            time: chrono::Local::now().format("%H:%M").to_string(),
            url: upload.url.clone(),
            deletion_url: upload.deletion_url.clone(),
        });
        self.entries.truncate(CAPACITY);
    }

    pub fn forget(&mut self, id: u64) {
        self.entries.retain(|item| item.id != id);
        self.confirm_delete = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uploader::{ImageUploadManager, UploadEvent, UploadPhase};

    #[test]
    fn only_successful_chat_uploads_are_remembered_and_management_links_stay_private() {
        let mut manager = ImageUploadManager::new();
        for id in 1..=53 {
            manager.uploads.push(ActiveUpload {
                id,
                is_test: id == 52,
                target_conv_key: "pm".into(),
                filename: "test.png".into(),
                provider_label: "Test".into(),
                phase: UploadPhase::Uploading,
                bytes_sent: Default::default(),
                total_bytes: Default::default(),
            });
            manager
                .tx
                .send(UploadEvent::Prepared {
                    id,
                    filename: "test.webp".into(),
                })
                .unwrap();
            manager
                .tx
                .send(UploadEvent::Finished {
                    id,
                    result: if id == 53 {
                        Err("error".into())
                    } else {
                        Ok(Uploaded {
                            url: format!("https://example.org/{id}"),
                            deletion_url: Some("https://example.org/delete".into()),
                        })
                    },
                    wrap_in_url_tag: true,
                })
                .unwrap();
        }
        let done = manager.poll();
        assert_eq!(done.len(), 51);
        assert_eq!(done.last().unwrap().url, "https://example.org/51");
        let history = &mut manager.history;
        assert_eq!(history.entries.len(), 50);
        assert_eq!(history.entries[0].id, 51);
        assert_eq!(history.entries[0].filename, "test.webp");
        assert_eq!(history.entries[49].id, 2);
        assert_eq!(
            history.entries[0].deletion_url.as_deref(),
            Some("https://example.org/delete")
        );
        history.forget(51);
        assert_eq!(history.entries[0].id, 50);
        assert!(ImageUploadManager::new().history.entries.is_empty());
    }
}
