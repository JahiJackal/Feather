mod controls;
mod decode;
mod sound;
#[cfg(test)]
mod tests;

use super::ImageCache;
use decode::{Event, Frame, Source};
use egui::{Context, TextureHandle, TextureOptions};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempPath;
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

const INLINE_LIMIT: usize = 10 * 1024 * 1024;

pub(crate) struct Player {
    url: String,
    full: bool,
    seen: u64,
    rt: Handle,
    path: Option<Arc<TempPath>>,
    worker: Option<JoinHandle<()>>,
    events: mpsc::Receiver<Event>,
    next: Option<Frame>,
    clock_ms: Arc<AtomicU64>,
    downloaded: Arc<AtomicU64>,
    first_frame: bool,
    texture: Option<TextureHandle>,
    audio: Option<sound::Audio>,
    volume: f32,
    muted: bool,
    duration: Option<f64>,
    start: f64,
    elapsed: f64,
    running: Option<Instant>,
    paused: bool,
    ended: bool,
    eof: bool,
    error: Option<String>,
    scrubbing: Option<f64>,
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.abort();
        }
    }
}

impl Player {
    fn new(ctx: &Context, rt: Handle, url: &str, full: bool, source: Source) -> Self {
        let mut this = Self {
            rt,
            url: url.to_owned(),
            full,
            seen: 0,
            path: None,
            worker: None,
            events: mpsc::channel(1).1,
            next: None,
            clock_ms: Default::default(),
            downloaded: Default::default(),
            first_frame: true,
            texture: None,
            audio: None,
            volume: 0.7,
            muted: true,
            duration: None,
            start: 0.,
            elapsed: 0.,
            running: None,
            paused: false,
            ended: false,
            eof: false,
            error: None,
            scrubbing: None,
        };
        this.decode(ctx, 0., Some(source));
        this
    }

    fn decode(&mut self, ctx: &Context, start: f64, source: Option<Source>) {
        if let Some(worker) = self.worker.take() {
            worker.abort();
        }
        self.next = None;
        self.first_frame = true;
        self.audio = None;
        self.start = start;
        self.elapsed = 0.;
        self.running = None;
        self.ended = false;
        self.eof = false;
        self.error = None;
        let path = self.path.clone();
        self.clock_ms = Default::default();
        let clock_ms = self.clock_ms.clone();
        let downloaded = self.downloaded.clone();
        let (tx, rx) = mpsc::channel(1);
        self.events = rx;
        let ctx = ctx.clone();
        let max_side = ctx.input(|i| i.max_texture_side);
        self.worker = Some(self.rt.spawn(async move {
            let result = async {
                let path = match source {
                    Some(data) => data.prepare(&downloaded).await?,
                    None => path.ok_or("No video source")?,
                };
                decode::stream(&ctx, path, start, &tx, max_side, &clock_ms).await
            }
            .await;
            let event = match result {
                Ok(()) => Event::End,
                Err(error) => {
                    tracing::warn!("Video playback failed: {error}");
                    Event::Failed(if error.is::<reqwest::Error>() {
                        "Video download failed. Open in browser.".into()
                    } else {
                        error.to_string()
                    })
                }
            };
            let _ = tx.send(event).await;
            ctx.request_repaint();
        }));
    }

    fn clock(&self) -> f64 {
        self.elapsed
            + self
                .running
                .map_or(0., |instant| instant.elapsed().as_secs_f64())
    }
    fn mix(&self) -> sound::Mix {
        sound::Mix {
            position: self.clock(),
            paused: self.running.is_none(),
            volume: if self.muted { 0. } else { self.volume },
        }
    }

    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.elapsed = self.clock();
            self.running = None;
        } else if self.running.is_none() && !self.first_frame {
            self.running = Some(Instant::now());
        }
        if let Some(audio) = &self.audio {
            audio.update(self.mix());
        }
    }

    fn update(&mut self, ctx: &Context) {
        if self.ended || self.error.is_some() {
            return;
        }
        self.clock_ms
            .store((self.clock() * 1000.) as u64, Ordering::Relaxed);
        if self.next.is_none() && !self.eof {
            match self.events.try_recv() {
                Ok(Event::Ready(path, duration, has_audio)) => {
                    self.duration = duration;
                    if self.full && has_audio {
                        self.audio = Some(sound::Audio::new(
                            &self.rt,
                            path.clone(),
                            self.start,
                            self.mix(),
                        ));
                    }
                    self.path = Some(path);
                    ctx.request_repaint();
                }
                Ok(Event::Frame(frame)) => self.next = Some(frame),
                Ok(Event::End) => self.eof = true,
                Ok(Event::Failed(message)) => {
                    self.error = Some(message);
                    self.audio = None;
                    self.running = None;
                    return;
                }
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    self.error = Some("Decoder stopped".into());
                    self.audio = None;
                    return;
                }
                Err(mpsc::error::TryRecvError::Empty) => {}
            }
        }
        if let Some(frame) = &self.next {
            let wait = frame.pts - self.clock();
            if self.first_frame || (!self.paused && wait <= 0.002) {
                self.first_frame = false;
                let frame = self.next.take().unwrap();
                if let Some(tex) = &mut self.texture {
                    tex.set(frame.image, TextureOptions::LINEAR);
                } else {
                    self.texture = Some(ctx.load_texture(
                        "video playback",
                        frame.image,
                        TextureOptions::LINEAR,
                    ));
                }
                if self.running.is_none() && !self.paused {
                    self.running = Some(Instant::now());
                }
                ctx.request_repaint();
            } else if !self.paused {
                ctx.request_repaint_after(Duration::from_secs_f64(wait.min(0.1)));
            }
        }
        if self.eof && !self.paused && self.duration.is_none_or(|d| self.start + self.clock() >= d)
        {
            self.audio = None;
            if self.full {
                self.set_paused(true);
                self.ended = true;
            } else {
                self.decode(ctx, 0., None);
            }
        }
        if let Some(audio) = &self.audio {
            audio.update(self.mix());
        }
        if !self.paused && (self.audio.is_some() || self.eof) {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }

    pub fn texture(&self) -> Option<TextureHandle> {
        self.texture.clone()
    }
}

impl ImageCache {
    pub fn large_video(&self, url: &str) -> bool {
        self.failed_until
            .get(url)
            .is_some_and(|failure| failure.large_video)
    }

    // A lightbox owns playback exclusively. Otherwise the first visible small
    // embed keeps the decoder until it scrolls off screen.
    pub fn video_player(&mut self, ctx: &Context, url: &str, full: bool) -> Option<&mut Player> {
        let same = self
            .player
            .as_ref()
            .is_some_and(|p| p.url == url && p.full == full);
        if !same {
            if !full && (self.player.is_some() || self.inline_blocked) {
                return None;
            }
            let source = match self.loaded.get(url).and_then(|e| e.original.as_ref()) {
                Some(data) if full || data.len() < INLINE_LIMIT => Source::Cached(data.clone()),
                None if full && self.large_video(url) => {
                    Source::Remote(self.http.clone(), url.to_owned())
                }
                _ => return None,
            };
            self.player = Some(Player::new(ctx, self.rt.clone(), url, full, source));
        }
        let player = self.player.as_mut()?;
        if player.seen != self.current_frame {
            player.update(ctx);
            player.seen = self.current_frame;
        }
        Some(player)
    }

    pub fn finish_playback(&mut self, ctx: &Context, lightbox: Option<&str>) {
        self.inline_blocked = lightbox.is_some();
        if self.player.as_ref().is_some_and(|p| {
            p.seen != self.current_frame
                || (p.full && lightbox != Some(&p.url))
                || (!p.full && lightbox.is_some())
        }) {
            self.player = None;
            ctx.request_repaint();
        }
    }
}
