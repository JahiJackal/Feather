use super::{BgResult, FeatherApp};
use fchat_protocol::{ApiError, MappingList};
use std::future::Future;
use std::time::Duration;

impl FeatherApp {
    /// One startup worker serves profiles and search across all tabs. Deliver the
    /// cache first so a late disk read can never replace the fresh result.
    pub(in crate::app) fn fetch_mappings(&self) {
        let api = self.api.clone();
        let store = self.settings_store.clone();
        let tx = self.bg_tx.clone();
        self.spawn_result(async move {
            if let Some(cached) = store.load_mapping_cache() {
                tx.send(BgResult::MappingsOk(cached));
            }
            let map = retry_mappings(|| api.get_mapping_list(), tokio::time::sleep).await;
            if let Err(err) = store.save_mapping_cache(&map) {
                tracing::warn!("Could not save F-List mapping cache: {err}");
            }
            BgResult::MappingsOk(map)
        });
    }
}

async fn retry_mappings<F, S>(
    mut fetch: impl FnMut() -> F,
    mut sleep: impl FnMut(Duration) -> S,
) -> MappingList
where
    F: Future<Output = Result<MappingList, ApiError>>,
    S: Future<Output = ()>,
{
    let mut delay = Duration::from_secs(5);
    loop {
        match fetch().await {
            Ok(map) => return map,
            Err(err) => {
                tracing::warn!("Could not load F-List mappings: {err}. Retrying in {delay:?}");
                sleep(delay).await;
                delay = (delay * 2).min(Duration::from_secs(300));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::ready;

    #[tokio::test]
    async fn retries_with_capped_backoff_until_success() {
        let mut waits = Vec::new();
        let mut attempts = 0;
        retry_mappings(
            || {
                attempts += 1;
                ready(match attempts {
                    1..=8 => Err(ApiError::Server("offline".into())),
                    9 => Ok(MappingList::default()),
                    _ => panic!("continued retrying after success"),
                })
            },
            |delay| ready(waits.push(delay.as_secs())),
        )
        .await;
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300]);
    }
}
