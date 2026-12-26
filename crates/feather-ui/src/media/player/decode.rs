//! The original file stays seekable. Only the next frame is queued for the UI.
use super::super::{external, video};
use egui::{ColorImage, Context};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use tempfile::TempPath;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

type Error = Box<dyn std::error::Error + Send + Sync>;

pub(super) enum Source {
    Cached(Arc<Vec<u8>>),
    Remote(reqwest::Client, String),
}

impl Source {
    pub(super) async fn prepare(
        self,
        downloaded: &std::sync::atomic::AtomicU64,
    ) -> Result<Arc<TempPath>, Error> {
        let (file, path) = tempfile::Builder::new()
            .prefix("feather-video-")
            .tempfile()?
            .into_parts();
        let mut file = tokio::fs::File::from_std(file);
        match self {
            Self::Cached(data) => file.write_all(&data).await?,
            Self::Remote(http, url) => {
                // This path is only reached after a click on an oversized embed.
                const MAX_PLAYBACK_BYTES: u64 = 1024 * 1024 * 1024;
                let (direct, _) = external::resolve_media_url(&http, &url).await;
                let mut response = http
                    .get(direct)
                    .timeout(std::time::Duration::from_secs(900))
                    .send()
                    .await?
                    .error_for_status()?;
                let mut size = 0;
                if response.content_length().unwrap_or(0) > MAX_PLAYBACK_BYTES {
                    return Err("Video exceeds the 1 GiB playback limit. Open in browser.".into());
                }
                while let Some(chunk) = response.chunk().await? {
                    size += chunk.len() as u64;
                    if size > MAX_PLAYBACK_BYTES {
                        return Err(
                            "Video exceeds the 1 GiB playback limit. Open in browser.".into()
                        );
                    }
                    file.write_all(&chunk).await?;
                    downloaded.store(size, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
        file.flush().await?;
        drop(file);
        Ok(Arc::new(path))
    }
}

pub(super) fn command(path: &Path, start: f64) -> std::io::Result<Command> {
    let mut command = video::command()?;
    command
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .args([
            "-nostdin",
            "-hide_banner",
            "-nostats",
            "-protocol_whitelist",
            "file,pipe",
            "-threads",
            "2",
            "-filter_threads",
            "2",
        ]);
    if start > 0. {
        command.arg("-ss").arg(format!("{start:.6}"));
    }
    command.arg("-i").arg(path);
    Ok(command)
}

pub(super) struct Frame {
    pub image: ColorImage,
    pub pts: f64,
}

pub(super) enum Event {
    Ready(Arc<TempPath>, Option<f64>, bool),
    Frame(Frame),
    End,
    Failed(String),
}

fn duration(line: &str) -> Option<f64> {
    let mut parts = line
        .trim()
        .strip_prefix("Duration: ")?
        .split(',')
        .next()?
        .split(':');
    let hours = parts.next()?.parse::<u32>().ok()?;
    let minutes = parts.next()?.parse::<u32>().ok()?;
    let seconds = parts.next()?.parse::<f64>().ok()?;
    let value = hours as f64 * 3600. + minutes as f64 * 60. + seconds;
    (value.is_finite() && value > 0.).then_some(value)
}

fn frame_info(line: &str) -> Option<(f64, [usize; 2])> {
    if !line.starts_with("[Parsed_showinfo_") {
        return None;
    }
    let field = |name: &str| {
        line.split_ascii_whitespace()
            .find_map(|word| word.strip_prefix(name))
    };
    let pts = field("pts_time:")?.parse::<f64>().ok()?;
    let (w, h) = field("s:")?.split_once('x')?;
    pts.is_finite()
        .then_some((pts.max(0.), [w.parse().ok()?, h.parse().ok()?]))
}

pub(super) async fn stream(
    ctx: &Context,
    path: Arc<TempPath>,
    start: f64,
    tx: &mpsc::Sender<Event>,
    max_side: usize,
    clock_ms: &std::sync::atomic::AtomicU64,
) -> Result<(), Error> {
    // showinfo describes each raw frame including its presentation timestamp, so
    // variable frame rates and rotation work without bundling a separate ffprobe.
    let mut child = command(&path, start)?
        .args([
            "-map",
            "0:V:0",
            "-vf",
            "format=rgba,showinfo=checksum=0",
            "-fps_mode",
            "passthrough",
            "-c:v",
            "rawvideo",
            "-threads:v",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stderr(Stdio::piped())
        .spawn()?;
    let mut log = BufReader::new(child.stderr.take().unwrap()).split(b'\n');
    let mut pixels = child.stdout.take().unwrap();
    let mut total = None;
    let mut audio = false;
    let mut started = false;
    let mut data = Vec::new();
    while let Some(bytes) = log.next_segment().await? {
        let line = String::from_utf8_lossy(&bytes);
        if !started {
            if let Some(value) = duration(&line) {
                total = Some(value);
            }
            audio |= line.trim_start().starts_with("Stream #") && line.contains("Audio:");
        }
        let Some((pts, size)) = frame_info(&line) else {
            continue;
        };
        if size.contains(&0)
            || size.iter().any(|&dim| dim > max_side)
            || size[0].saturating_mul(size[1]) > 4096 * 2304
        {
            return Err("Video exceeds the supported texture size. Open in browser.".into());
        }
        if !started {
            tx.send(Event::Ready(path.clone(), total, audio)).await?;
            ctx.request_repaint();
            started = true;
        }
        let slot = tx.reserve().await?;
        data.resize(size[0] * size[1] * 4, 0);
        pixels.read_exact(&mut data).await?;
        // Slow displays can fall behind 60 fps input. Skip obsolete pixels
        // before allocating/uploading a texture, keeping audio and video together.
        if pts * 1000. + 100. < clock_ms.load(std::sync::atomic::Ordering::Relaxed) as f64 {
            continue;
        }
        let image = ColorImage::from_rgba_unmultiplied(size, &data);
        slot.send(Event::Frame(Frame { image, pts }));
        ctx.request_repaint();
    }
    if !child.wait().await?.success() || !started {
        return Err("Full playback failed. Check FFmpeg or open in browser.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_duration_and_variable_rate_frames() {
        assert_eq!(
            duration("  Duration: 01:02:03.45, start: 0.0"),
            Some(3723.45)
        );
        assert_eq!(duration("  Duration: N/A, start: 0.0"), None);
        assert_eq!(frame_info("[Parsed_showinfo_1 @ ab] n:   0 pts: 0 pts_time:0.0417 fmt:rgba sar:1/1 s:1920x1080 i:P"),Some((0.0417,[1920,1080])));
        assert!(frame_info("metadata pts_time:3 s:1920x1080").is_none());
    }
}
