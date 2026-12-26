//! The portable executable carries both resources. Extract once on first playback,
//! into a unique temporary directory shared by preview and full playback.
use std::{fs, io, path::PathBuf, sync::Mutex};

static BUNDLE: Mutex<Option<tempfile::TempDir>> = Mutex::new(None);
const HELPER: &str = "feather-ffmpeg.exe";
const LICENSE: &str = "feather-ffmpeg-LICENSE.txt";

pub fn init() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let dir = fchat_storage::existing_portable_dir()
        .unwrap_or_else(|| exe.with_file_name("feather-data"));
    fs::create_dir_all(&dir)?;
    tempfile::tempfile_in(&dir)?;
    fchat_storage::set_windows_data_dir(dir);
    Ok(())
}

pub fn helper() -> io::Result<PathBuf> {
    let mut bundle = BUNDLE.lock().unwrap();
    if let Some(dir) = bundle.as_ref() {
        return Ok(dir.path().join(HELPER));
    }
    let dir = tempfile::Builder::new()
        .prefix("Feather-video-")
        .tempdir()?;
    let exe = dir.path().join(HELPER);
    fs::write(
        dir.path().join(LICENSE),
        include_bytes!(env!("FEATHER_DECODER_LICENSE")),
    )?;
    fs::write(&exe, include_bytes!(env!("FEATHER_DECODER")))?;
    *bundle = Some(dir);
    Ok(exe)
}

pub fn cleanup() {
    BUNDLE.lock().unwrap().take();
}

#[test]
fn embedded_decoder_runs_without_a_sidecar() {
    let path = helper().unwrap();
    assert_eq!(helper().unwrap(), path);
    assert!(path.with_file_name(LICENSE).is_file());
    let output = std::process::Command::new(&path)
        .arg("-version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.starts_with(b"ffmpeg version"));
    cleanup();
    assert!(!path.exists());
}
