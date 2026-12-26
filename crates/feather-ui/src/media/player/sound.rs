//! Keep device initialization and PCM decoding off the UI and audio callback threads.
use super::decode;
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempPath;
use tokio::io::AsyncReadExt;
use tokio::sync::watch;

#[derive(Clone, Copy)]
pub(super) struct Mix {
    pub position: f64,
    pub paused: bool,
    pub volume: f32,
}

pub(super) struct Audio {
    control: watch::Sender<Mix>,
    failed: Arc<std::sync::atomic::AtomicBool>,
}

impl Audio {
    pub fn new(rt: &tokio::runtime::Handle, path: Arc<TempPath>, start: f64, initial: Mix) -> Self {
        let (control, mut rx) = watch::channel(initial);
        let rt = rt.clone();
        let failed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = failed.clone();
        std::thread::spawn(move || {
            let result = rt.block_on(async {
                tokio::select! {
                    result=play(path,start,rx.clone())=> result,
                    _=async {while rx.changed().await.is_ok(){}}=>Ok(()),
                }
            });
            if let Err(error) = result {
                tracing::warn!("Video audio unavailable: {error}");
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        });
        Self { control, failed }
    }

    pub fn update(&self, mix: Mix) {
        self.control.send_replace(mix);
    }
    pub fn failed(&self) -> bool {
        self.failed.load(std::sync::atomic::Ordering::Relaxed)
    }
}

async fn play(
    path: Arc<TempPath>,
    start: f64,
    rx: watch::Receiver<Mix>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (_stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let mut child = decode::command(&path, start)?
        .args([
            "-v",
            "error",
            "-map",
            "0:a:0",
            "-af",
            "aresample=async=1:first_pts=0",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-c:a",
            "pcm_s16le",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let mut out = child.stdout.take().unwrap();
    // Feed 20 ms chunks, maintaining at most 100 ms of queued audio.
    let mut buf = [0u8; 3840];
    let mut offset = 0.;
    let mut count = 0;
    loop {
        let mix = *rx.borrow();
        sink.set_volume(mix.volume);
        if mix.paused {
            sink.pause()
        } else {
            sink.play()
        }
        if mix.paused || sink.len() >= 5 || offset > mix.position + 0.1 {
            tokio::time::sleep(Duration::from_millis(8)).await;
            continue;
        }
        let n = out.read(&mut buf[count..]).await?;
        count += n;
        if n > 0 && count < buf.len() {
            continue;
        }
        offset += (count / 4) as f64 / 48000.;
        if count >= 4 && offset >= mix.position - 0.04 {
            let samples: Vec<i16> = buf[..count / 4 * 4]
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            sink.append(rodio::buffer::SamplesBuffer::new(2, 48000, samples));
        }
        count = 0;
        if n == 0 {
            if !child.wait().await?.success() {
                return Err("FFmpeg audio decoding failed".into());
            }
            while !sink.empty() {
                let mix = *rx.borrow();
                sink.set_volume(mix.volume);
                if mix.paused {
                    sink.pause()
                } else {
                    sink.play()
                }
                tokio::time::sleep(Duration::from_millis(8)).await;
            }
            return Ok(());
        }
    }
}
