use super::{ImageCache, MediaStatus};
use egui::{Context, TextureHandle};
use fchat_bbcode::mosaic::Mosaic;
use fchat_protocol::eicon_url;
use std::time::{Duration, Instant};

impl ImageCache {
    /// Sample every tile on one clock without restarting other uses of the same GIF.
    pub(crate) fn mosaic_textures(
        &mut self,
        ctx: &Context,
        mosaic: &Mosaic<'_>,
        animated: bool,
    ) -> Vec<Option<TextureHandle>> {
        let urls: Vec<_> = mosaic
            .rows
            .iter()
            .flatten()
            .map(|name| eicon_url(name, animated))
            .collect();
        let now = Instant::now();
        let mut ready_at = None;
        let mut waiting = false;
        let mut failed = false;
        for url in &urls {
            if let Some(entry) = self.loaded.get_mut(url) {
                entry.last_used_frame = self.current_frame;
                entry.last_used_at = now;
                ready_at = ready_at.max(Some(entry.started_at));
            } else {
                // Queue every miss, even when earlier tiles are still pending.
                match self.get_or_load_media(ctx, url) {
                    MediaStatus::Loading => waiting = true,
                    MediaStatus::NotMedia => failed = true,
                    MediaStatus::Ready { .. } => unreachable!(),
                }
            }
        }
        if waiting {
            return vec![None; urls.len()];
        }
        // A failed tile should not hide its neighbours. Freeze until retry succeeds.
        let elapsed = if failed {
            Duration::ZERO
        } else {
            now.duration_since(ready_at.unwrap_or(now))
        };
        let mut repaint = None;
        let textures = urls
            .iter()
            .map(|url| {
                let (texture, delay) = self.loaded.get(url)?.texture_at(elapsed);
                if let Some(wait) = delay {
                    repaint = Some(wait.min(repaint.unwrap_or(wait)));
                }
                Some(texture.clone())
            })
            .collect();
        if !failed {
            if let Some(delay) = repaint {
                ctx.request_repaint_after(delay);
            }
        }
        textures
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_every_tile_then_samples_against_the_last_arrival() {
        let ctx = Context::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut cache = ImageCache::new(
            reqwest::Client::new(),
            runtime.handle().clone(),
            std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()),
        );
        let mosaic = Mosaic {
            rows: vec![vec!["a", "b"], vec!["a", "still"]],
        };
        let a = eicon_url("a", true);
        let b = eicon_url("b", true);
        let still = eicon_url("still", true);
        cache.insert_test_texture(&ctx, &a, [1, 1]);
        assert!(cache
            .mosaic_textures(&ctx, &mosaic, true)
            .iter()
            .all(Option::is_none));
        assert!(cache.pending_fetches.contains_key(&b));
        assert!(cache.pending_fetches.contains_key(&still));
        cache.insert_test_texture(&ctx, &b, [1, 1]);
        cache.insert_test_texture(&ctx, &still, [1, 1]);
        let now = Instant::now();
        let second = cache.loaded[&still].frames[0].0.clone();
        for (url, age) in [(&a, 15), (&b, 25)] {
            let entry = cache.loaded.get_mut(url).unwrap();
            entry.started_at = now - Duration::from_secs(age);
            entry.frames[0].1 = Duration::from_secs(10);
            entry.frames.push((second.clone(), Duration::from_secs(10)));
            entry.total_duration = Duration::from_secs(20);
        }
        let ids = |cache: &mut ImageCache| {
            cache
                .mosaic_textures(&ctx, &mosaic, true)
                .into_iter()
                .map(|tex| tex.unwrap().id())
                .collect::<Vec<_>>()
        };
        let first = cache.loaded[&a].frames[0].0.id();
        assert_eq!(
            ids(&mut cache),
            [first, cache.loaded[&b].frames[0].0.id(), first, second.id()]
        );
        assert_eq!(cache.get_or_load(&ctx, &a).unwrap().id(), second.id());
        cache.loaded.get_mut(&still).unwrap().started_at = now - Duration::from_secs(12);
        assert_eq!(ids(&mut cache), [second.id(); 4]);
        cache.evict_test_texture(&b);
        assert!(cache
            .mosaic_textures(&ctx, &mosaic, true)
            .iter()
            .all(Option::is_none));
    }
}
