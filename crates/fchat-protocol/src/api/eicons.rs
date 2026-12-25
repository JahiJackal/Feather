use super::{ApiClient, ApiError};
use crate::{EICON_BASE_URL, EICON_DELTA_URL};
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;

/// Clones share one immutable snapshot while a background sync is in progress.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EIconIndex(Arc<EIconIndexBuilder>);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct EIconIndexBuilder {
    text: String,
    ends: Vec<u32>,
}

impl EIconIndexBuilder {
    pub fn with_capacity(bytes: usize, count: usize) -> Self {
        Self {
            text: String::with_capacity(bytes),
            ends: Vec::with_capacity(count),
        }
    }

    pub fn push(&mut self, name: &str) -> Result<(), ApiError> {
        if name.is_empty() {
            return Ok(());
        }
        // Each nonempty name ends on a UTF-8 boundary. This bounds both
        // byte offsets and search result positions to the u32 range.
        let end = self
            .text
            .len()
            .checked_add(name.len())
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| ApiError::Server("Eicon index exceeds 32-bit offsets".into()))?;
        self.text.push_str(name);
        self.ends.push(end);
        Ok(())
    }

    pub fn finish(self) -> EIconIndex {
        EIconIndex(Arc::new(self))
    }
}

impl EIconIndex {
    pub fn from_names(names: impl IntoIterator<Item = impl AsRef<str>>) -> Result<Self, ApiError> {
        let mut builder = EIconIndexBuilder::default();
        for name in names {
            builder.push(name.as_ref())?;
        }
        Ok(builder.finish())
    }

    pub fn len(&self) -> usize {
        self.0.ends.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.ends.is_empty()
    }

    pub fn name(&self, position: u32) -> &str {
        let i = position as usize;
        let start = if i == 0 { 0 } else { self.0.ends[i - 1] };
        &self.0.text[start as usize..self.0.ends[i] as usize]
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> {
        let mut start = 0;
        self.0.ends.iter().map(move |&end| {
            let name = &self.0.text[start..end as usize];
            start = end as usize;
            name
        })
    }
}

impl ApiClient {
    /// Fetch the full eicon name database and its `# As Of:` timestamp from xariah.net.
    pub async fn fetch_eicon_index(&self) -> Result<EIconIndexData, ApiError> {
        let text = self
            .http
            .get(EICON_BASE_URL)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        parse_eicon_base(&text)
    }

    /// Fetch incremental eicon additions/removals since `since_ts` (Unix seconds).
    pub async fn fetch_eicon_delta(&self, since_ts: i64) -> Result<EIconDeltaData, ApiError> {
        let url = format!("{EICON_DELTA_URL}{since_ts}");
        let text = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        Ok(parse_eicon_delta(&text))
    }

    /// Synchronize the local eicon index using an incremental delta when possible,
    /// falling back to a full download when empty, missing a timestamp, or >2000 delta entries.
    pub async fn sync_eicon_index(
        &self,
        mut existing: EIconIndex,
        since_ts: i64,
    ) -> Result<EIconIndexData, ApiError> {
        if existing.is_empty() || since_ts <= 0 {
            return self.fetch_eicon_index().await;
        }
        match self.fetch_eicon_delta(since_ts).await {
            Ok(delta) if delta.as_of > 0 && delta.added.len() + delta.removed.len() <= 2000 => {
                apply_eicon_delta(&mut existing, &delta)?;
                Ok(EIconIndexData {
                    as_of: delta.as_of,
                    names: existing,
                })
            }
            Ok(_) => self.fetch_eicon_index().await,
            Err(e) => {
                // If the server returned an HTTP status error for an old timestamp, retry full download.
                if matches!(&e, ApiError::Http(he) if he.status().is_some()) {
                    self.fetch_eicon_index().await
                } else {
                    Err(e)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EIconIndexData {
    pub as_of: i64,
    pub names: EIconIndex,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EIconDeltaData {
    pub as_of: i64,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

fn parse_as_of_timestamp(text: &str) -> i64 {
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# As Of:") {
            if let Ok(ts) = rest.trim().parse::<i64>() {
                return ts;
            }
        }
    }
    0
}

pub fn parse_eicon_base(text: &str) -> Result<EIconIndexData, ApiError> {
    let count = text.lines().count();
    let mut seen = HashSet::with_capacity(count);
    let mut names = EIconIndexBuilder::with_capacity(text.len(), count);
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let raw = line.split('\t').next().unwrap_or_default().trim();
        if raw.is_empty() {
            continue;
        }
        let name = if raw.is_ascii() && !raw.bytes().any(|b| b.is_ascii_uppercase()) {
            Cow::Borrowed(raw)
        } else {
            Cow::Owned(raw.to_lowercase())
        };
        if !seen.contains(name.as_ref()) {
            names.push(&name)?;
            seen.insert(name);
        }
    }
    let names = names.finish();
    Ok(EIconIndexData {
        as_of: parse_as_of_timestamp(text),
        names,
    })
}

pub fn parse_eicon_delta(text: &str) -> EIconDeltaData {
    let as_of = parse_as_of_timestamp(text);
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split('\t');
        let action = parts.next().unwrap_or("").trim();
        let name = parts.next().unwrap_or("").trim().to_lowercase();
        if name.is_empty() {
            continue;
        }
        match action {
            "+" => added.push(name),
            "-" => removed.push(name),
            _ => {}
        }
    }
    EIconDeltaData {
        as_of,
        added,
        removed,
    }
}

pub fn apply_eicon_delta(
    existing: &mut EIconIndex,
    delta: &EIconDeltaData,
) -> Result<(), ApiError> {
    // Track only the small delta. Keep survivors in order and append new names
    // in server order, including any name that was removed and re-added.
    let removed: HashSet<_> = delta.removed.iter().map(String::as_str).collect();
    let mut pending: HashSet<_> = delta.added.iter().map(String::as_str).collect();
    if removed.is_empty() && pending.is_empty() {
        return Ok(());
    }
    let mut changed = false;
    for name in existing.iter() {
        if removed.contains(name) {
            changed = true;
        } else {
            pending.remove(name);
        }
    }
    if changed || !pending.is_empty() {
        let kept = existing.iter().filter(|n| !removed.contains(n));
        let added = delta
            .added
            .iter()
            .map(String::as_str)
            .filter(|n| pending.remove(n));
        let mut builder = EIconIndexBuilder::with_capacity(
            existing.0.text.len() + delta.added.iter().map(String::len).sum::<usize>(),
            existing.len() + delta.added.len(),
        );
        for name in kept.chain(added) {
            builder.push(name)?;
        }
        *existing = builder.finish();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_parse_eicon_base_and_delta() {
        let base_doc = "\
# As Of: 1700000000
# comment
AlphaIcon\t12345
Beta_Icon\t67890
alphaicon\t99999
";
        let mut idx = parse_eicon_base(base_doc).unwrap();
        assert_eq!(idx.as_of, 1700000000);
        assert_eq!(
            idx.names.iter().collect::<Vec<_>>(),
            vec!["alphaicon", "beta_icon"]
        );

        let delta_doc = "\
# As Of: 1700003600
-\tBeta_Icon\t67890
+\tGammaIcon\t77777
+\tAlphaIcon\t88888
";
        let delta = parse_eicon_delta(delta_doc);
        assert_eq!(delta.as_of, 1700003600);
        assert_eq!(delta.removed, vec!["beta_icon"]);
        assert_eq!(delta.added, vec!["gammaicon", "alphaicon"]);

        apply_eicon_delta(&mut idx.names, &delta).unwrap();
        assert_eq!(
            idx.names.iter().collect::<Vec<_>>(),
            vec!["alphaicon", "gammaicon"]
        );
    }

    #[test]
    fn snapshots_share_storage_until_an_actual_change() {
        let mut index = EIconIndex::from_names(["a", "猫", "z"]).unwrap();
        let old = index.clone();
        let mut delta = EIconDeltaData {
            as_of: 1,
            added: vec!["a".into()],
            removed: vec!["missing".into()],
        };
        apply_eicon_delta(&mut index, &delta).unwrap();
        assert!(Arc::ptr_eq(&old.0, &index.0));
        delta.removed.push("猫".into());
        delta
            .added
            .extend(["a".into(), "犬".into(), "犬".into(), "猫".into()]);
        apply_eicon_delta(&mut index, &delta).unwrap();
        assert_eq!(old.name(1), "猫");
        assert_eq!(index.iter().collect::<Vec<_>>(), ["a", "z", "犬", "猫"]);
        assert_eq!(index.name(0), "a");
        assert_eq!(index.name(3), "猫");
    }
}
