//! All registration belongs to this user. Data preferences outlive the application.
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::*,
};

pub const PREFS: &str = r"Software\Feather\Setup";
const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Feather";

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain([0]).collect()
}

pub fn get(key: &str, field: &str) -> io::Result<Option<OsString>> {
    let mut buf = vec![0u16; 32768];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: both names are terminated, buf is writable for bytes and only strings are accepted.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key.as_ref()).as_ptr(),
            wide(field.as_ref()).as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => Ok(Some(OsString::from_wide(
            &buf[..(bytes as usize / 2).saturating_sub(1)],
        ))),
        _ => Err(io::Error::from_raw_os_error(status as i32)),
    }
}

pub fn set(key: &str, field: &str, value: impl AsRef<OsStr>) -> io::Result<()> {
    let data = wide(value.as_ref());
    // SAFETY: RegSetKeyValueW consumes the NUL-terminated buffers synchronously.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key.as_ref()).as_ptr(),
            wide(field.as_ref()).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}

pub fn installed_exe() -> io::Result<Option<PathBuf>> {
    Ok(get(APPS, "InstallLocation")?
        .map(|dir| PathBuf::from(dir).join(super::APP))
        .filter(|exe| exe.is_file()))
}

pub fn refresh_version() -> io::Result<()> {
    set(APPS, "DisplayVersion", env!("CARGO_PKG_VERSION"))
}

pub fn register(folder: &Path, desktop: bool) -> io::Result<()> {
    let exe = folder.join(super::APP);
    set(APPS, "DisplayName", "Feather")?;
    set(APPS, "Publisher", "Feather")?;
    refresh_version()?;
    set(APPS, "DisplayIcon", &exe)?;
    set(
        APPS,
        "UninstallString",
        format!(r#""{}" --uninstall"#, exe.display()),
    )?;
    set(APPS, "DesktopShortcut", if desktop { "yes" } else { "no" })?;
    set(APPS, "InstallLocation", folder)
}

pub fn has_desktop_shortcut() -> bool {
    get(APPS, "DesktopShortcut").ok().flatten().as_deref() == Some(OsStr::new("yes"))
}

pub fn unregister() -> io::Result<()> {
    delete(APPS)
}

fn delete(key: &str) -> io::Result<()> {
    // SAFETY: only the named, nonrecursive HKCU key is removed.
    let status = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(key.as_ref()).as_ptr()) };
    match status {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
        _ => Err(io::Error::from_raw_os_error(status as i32)),
    }
}

#[test]
fn reads_unicode_location_and_removes_only_test_key() {
    let key = format!(r"Software\FeatherTest-{}", uuid::Uuid::new_v4());
    let path = r"D:\My Data\羽";
    assert!(get(&key, "Folder").unwrap().is_none());
    set(&key, "Folder", path).unwrap();
    assert_eq!(get(&key, "Folder").unwrap().unwrap(), path);
    delete(&key).unwrap();
    assert!(get(&key, "Folder").unwrap().is_none());
}
