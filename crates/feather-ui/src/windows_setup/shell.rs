use std::{
    ffi::OsString,
    fs, io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink,
            KF_FLAG_DEFAULT,
        },
    },
};

pub fn shortcut_path(desktop: bool) -> io::Result<PathBuf> {
    let folder = if desktop {
        FOLDERID_Desktop
    } else {
        FOLDERID_Programs
    };
    // SAFETY: the shell returns an allocated UTF-16 path, freed after copying.
    unsafe {
        let raw = SHGetKnownFolderPath(&folder, KF_FLAG_DEFAULT, None).map_err(io::Error::other)?;
        let path = PathBuf::from(OsString::from_wide(raw.as_wide()));
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(path.join("Feather.lnk"))
    }
}

pub fn link(exe: &Path, dest: &Path) -> io::Result<()> {
    let parent = dest.parent().unwrap();
    fs::create_dir_all(parent)?;
    let temp = tempfile::tempdir_in(parent)?;
    let staged = temp.path().join("Feather.lnk");
    // SAFETY: called on a dedicated worker. Release all COM objects before uninitializing.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(io::Error::other)?;
        let result = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(exe))?;
            link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap()))?;
            let file: IPersistFile = link.cast()?;
            file.Save(&HSTRING::from(staged.as_path()), true)
        })();
        CoUninitialize();
        result.map_err(io::Error::other)?;
    }
    // Never overwrite an existing user shortcut.
    let mut source = fs::File::open(staged)?;
    let mut target = fs::File::create_new(dest)?;
    if let Err(e) = io::copy(&mut source, &mut target) {
        drop(target);
        let _ = fs::remove_file(dest);
        return Err(e);
    }
    Ok(())
}

#[test]
fn shortcut_created_without_overwriting_existing_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Feather.lnk");
    let exe = std::env::current_exe().unwrap();
    link(&exe, &path).unwrap();
    assert!(path.metadata().unwrap().len() > 0);
    assert!(link(&exe, &path).is_err());
}
