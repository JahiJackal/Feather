use super::{registry, shell};
use std::{
    io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO,
};

pub fn run(installed: Option<&Path>) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    if !installed.is_some_and(|inst| super::same_path(inst, &exe)) {
        return Err(io::Error::other(
            "Only the registered copy of Feather can uninstall itself.",
        ));
    }
    // Claim the installed build until cleanup starts. If another window owns it,
    // focus that window and leave both the registration and the program intact.
    let crate::instance::Launch::Start(_guard) = crate::instance::claim() else {
        return Err(io::Error::other(
            "Close the running copy of Feather, then uninstall it again.",
        ));
    };
    // SAFETY: the message and title are static terminated UTF-16 strings.
    let answer = unsafe {
        MessageBoxW(std::ptr::null_mut(),
        windows_sys::w!("Close all Feather windows before continuing. Remove Feather and its shortcuts? Your settings, chat logs, drafts and backups will be kept."),
        windows_sys::w!("Uninstall Feather"), MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)
    };
    if answer != IDYES {
        return Ok(());
    }

    // A running Windows executable cannot remove itself. Pass paths as data,
    // never interpolate them into shell code. Only delete the known bundle
    // files and remove the directory if empty, never recurse into user data.
    let system = PathBuf::from(
        std::env::var_os("SystemRoot")
            .ok_or_else(|| io::Error::other("Windows directory unavailable"))?,
    )
    .join("System32");
    let script = r#"
        Wait-Process -Id ([int]$env:FEATHER_PARENT) -Timeout 30 -ErrorAction SilentlyContinue
        $dir = [IO.Path]::GetDirectoryName($env:FEATHER_UNINSTALL_EXE)
        foreach ($name in 'Feather.exe','Feather.exe.old','feather-ffmpeg.exe','feather-ffmpeg-LICENSE.txt') {
            [IO.File]::Delete([IO.Path]::Combine($dir,$name))
        }
        try { [IO.Directory]::Delete($dir,$false) } catch {}
    "#;
    Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"))
        .current_dir(&system)
        .creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("FEATHER_PARENT", std::process::id().to_string())
        .env("FEATHER_UNINSTALL_EXE", &exe)
        .spawn()?;
    for desktop in [false, true] {
        if !desktop || registry::has_desktop_shortcut() {
            if let Ok(path) = shell::shortcut_path(desktop) {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    registry::unregister()?;
    super::remind_later()
}
