use super::DecodedFrame;
use egui::ColorImage;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Debug)]
pub(super) struct MissingFfmpeg;

impl std::fmt::Display for MissingFfmpeg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FFmpeg executable not found")
    }
}

impl std::error::Error for MissingFfmpeg {}

// Only classify errors from launching the executable, never temp file or network errors.
fn launch_error(error: std::io::Error) -> Box<dyn std::error::Error + Send + Sync> {
    if error.kind() == std::io::ErrorKind::NotFound {
        Box::new(MissingFfmpeg)
    } else {
        Box::new(error)
    }
}

const MAX_VIDEO_FRAMES: usize = 60;

#[cfg(target_os = "windows")]
pub(super) fn command() -> std::io::Result<Command> {
    #[cfg(feature = "portable")]
    let bundled = Some(crate::portable::helper()?);
    #[cfg(not(feature = "portable"))]
    let bundled = std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name("feather-ffmpeg.exe"))
        .filter(|path| path.is_file());
    let mut command = Command::new(bundled.unwrap_or_else(|| "ffmpeg".into()));
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    Ok(command)
}

#[cfg(not(target_os = "windows"))]
pub(super) fn command() -> std::io::Result<Command> {
    Ok(Command::new("ffmpeg"))
}

/// Decode a looping preview clip from video bytes (MP4/WebM/MOV) via FFmpeg.
pub(super) async fn decode_video_with_ffmpeg(
    video_bytes: &[u8],
) -> Result<(Vec<DecodedFrame>, [u32; 2]), Box<dyn std::error::Error + Send + Sync>> {
    // Write to a temp file because MP4 moov atoms often live at EOF and require seeking
    let (file, tmp_path) = tempfile::Builder::new()
        .prefix("feather-preview-")
        .tempfile()?
        .into_parts();
    {
        let mut f = tokio::fs::File::from_std(file);
        f.write_all(video_bytes).await?;
        f.flush().await?;
    }

    let output = command()?
        .kill_on_drop(true)
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-threads",
            "2",
            "-i",
        ])
        .arg(&tmp_path)
        .args([
            "-t",
            "6",
            "-vf",
            "fps=10,scale='min(420,iw)':-2",
            "-frames:v",
            &MAX_VIDEO_FRAMES.to_string(),
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    drop(tmp_path);
    let out = output.map_err(launch_error)?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("ffmpeg failed to decode video preview".into());
    }

    let png_stream = out.stdout;
    let decoded =
        tokio::task::spawn_blocking(move || -> Result<(Vec<DecodedFrame>, [u32; 2]), String> {
            // Split concatenated PNG stream by PNG signature (`\x89PNG\r\n\x1a\n`)
            const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
            let mut offsets = Vec::new();
            let mut i = 0;
            while i + SIG.len() <= png_stream.len() {
                if &png_stream[i..i + SIG.len()] == SIG {
                    offsets.push(i);
                    i += SIG.len();
                } else {
                    i += 1;
                }
            }
            let mut frames = Vec::with_capacity(offsets.len());
            let mut dims = [0u32; 2];
            for idx in 0..offsets.len() {
                let start = offsets[idx];
                let end = offsets.get(idx + 1).copied().unwrap_or(png_stream.len());
                if let Ok(img) = image::load_from_memory_with_format(
                    &png_stream[start..end],
                    image::ImageFormat::Png,
                ) {
                    let rgba = img.to_rgba8();
                    dims = [rgba.width(), rgba.height()];
                    frames.push(DecodedFrame {
                        image: ColorImage::from_rgba_unmultiplied(
                            [rgba.width() as usize, rgba.height() as usize],
                            rgba.as_raw(),
                        ),
                        delay: Duration::from_millis(100), // 10 fps
                    });
                }
            }
            if frames.is_empty() {
                return Err("No video frames decoded".into());
            }
            Ok((frames, dims))
        })
        .await
        .map_err(|e| e.to_string())??;

    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn only_missing_executable_prompts_installation() {
        assert!(launch_error(ErrorKind::NotFound.into()).is::<MissingFfmpeg>());
        assert!(!launch_error(ErrorKind::PermissionDenied.into()).is::<MissingFfmpeg>());
        assert!(!launch_error(ErrorKind::InvalidData.into()).is::<MissingFfmpeg>());
    }
}
