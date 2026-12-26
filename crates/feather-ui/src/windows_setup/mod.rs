//! Run setup before creating the chat client so a first launch reads and imports
//! into the chosen data folder. Portable builds do not compile this module.
mod install;
mod registry;
mod shell;
mod ui;
mod uninstall;

use std::{
    io,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
};

const APP: &str = "Feather.exe";
const REMINDER_SECS: i64 = 30 * 24 * 60 * 60;

pub enum Launch {
    Exit,
    Run(Option<ui::Setup>),
}

#[derive(Debug, Clone, Default)]
pub struct SetupSnapshot {
    pub custom_data_dir: Option<PathBuf>,
    pub installed_exe: Option<PathBuf>,
    pub is_running_installed: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub ask_after_timestamp: Option<i64>,
}

/// Best-effort normalized path for comparisons on Windows.
/// Falls back gracefully when `canonicalize()` fails on VM shared folders or
/// virtual filesystems (e.g. `ERROR_UNRECOGNIZED_VOLUME` / os error 1005).
pub(super) fn normalize_path(path: &Path) -> PathBuf {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy();
    let trimmed = s.strip_prefix(r"\\?\").unwrap_or(&s);
    PathBuf::from(trimmed.to_ascii_lowercase())
}

pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    normalize_path(a) == normalize_path(b)
}

pub fn snapshot() -> SetupSnapshot {
    let installed_exe = registry::installed_exe().ok().flatten();
    let current_exe = std::env::current_exe().ok();
    let is_running_installed = match (&current_exe, &installed_exe) {
        (Some(cur), Some(inst)) => same_path(cur, inst),
        _ => false,
    };
    let custom_data_dir = registry::get(registry::PREFS, "DataFolder")
        .ok()
        .flatten()
        .map(PathBuf::from);
    let ask_after_timestamp = registry::get(registry::PREFS, "AskAfter")
        .ok()
        .flatten()
        .and_then(|s| s.to_str()?.parse::<i64>().ok());
    let start_menu_shortcut = shell::shortcut_path(false).is_ok_and(|p| p.is_file());
    let desktop_shortcut = shell::shortcut_path(true).is_ok_and(|p| p.is_file());
    SetupSnapshot {
        custom_data_dir,
        installed_exe,
        is_running_installed,
        start_menu_shortcut,
        desktop_shortcut,
        ask_after_timestamp,
    }
}

pub fn spawn_installer_relaunch() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut cmd = std::process::Command::new(&exe);
    if let Some(parent) = exe.parent() {
        cmd.current_dir(parent);
    }
    cmd.arg("--install")
        .arg(std::process::id().to_string())
        .spawn()?;
    Ok(())
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn remind_later() -> io::Result<()> {
    registry::set(
        registry::PREFS,
        "AskAfter",
        (now() + REMINDER_SECS).to_string(),
    )
}

fn wait_for_setup(pid: u32) {
    // The setup window still owns the single-instance event until process exit.
    // SAFETY: this handle grants only the right to wait, and we close it once.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, 15000);
            CloseHandle(handle);
        }
    }
}

pub fn startup() -> io::Result<Launch> {
    let mut args = std::env::args_os().skip(1);
    let action = args.next();
    let installed = registry::installed_exe()?;
    if action.as_deref() == Some("--uninstall".as_ref()) {
        uninstall::run(installed.as_deref())?;
        return Ok(Launch::Exit);
    }
    let mut force_install = false;
    if action.as_deref() == Some("--after-install".as_ref()) {
        if let Some(pid) = args.next().and_then(|p| p.to_str()?.parse().ok()) {
            wait_for_setup(pid);
        }
    } else if action.as_deref() == Some("--install".as_ref()) {
        force_install = true;
        if let Some(pid) = args.next().and_then(|p| p.to_str()?.parse().ok()) {
            wait_for_setup(pid);
        }
    }
    if fchat_storage::existing_portable_dir().is_some() {
        return Ok(Launch::Run(None));
    }
    if let Some(path) = registry::get(registry::PREFS, "DataFolder")? {
        let path = PathBuf::from(path);
        if !path.is_absolute() || !path.is_dir() {
            return Err(io::Error::other(format!("Feather data is unavailable at {}. Reconnect the drive or restore the folder before opening Feather.",path.display())));
        }
        fchat_storage::set_windows_data_dir(path);
    }
    if let Some(exe) = installed {
        if same_path(&std::env::current_exe()?, &exe) {
            let _ = registry::refresh_version();
        }
        return Ok(Launch::Run(None));
    }
    let next = registry::get(registry::PREFS, "AskAfter")?
        .and_then(|s| s.to_str()?.parse::<i64>().ok())
        .unwrap_or_default();
    if !force_install && (next > now() || cfg!(any(debug_assertions, feature = "dev-tools"))) {
        return Ok(Launch::Run(None));
    }
    let Some(base) = directories::BaseDirs::new() else {
        return Ok(Launch::Run(None));
    };
    let folder = base.data_local_dir().join("Programs").join("Feather");
    Ok(Launch::Run(Some(ui::Setup::new(folder))))
}
