//! Stage only known release files beside the running app. Older releases contain just feather.exe.
use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

const HELPER: &str = "feather-ffmpeg.exe";
const LICENSE: &str = "feather-ffmpeg-LICENSE.txt";
const APP: &str = "feather.exe";

#[cfg(any(windows, test))]
pub(super) fn matches_release(name: &str, portable: bool) -> bool {
    let name = name.to_ascii_lowercase();
    if portable {
        name.ends_with("-windows-x86_64-portable.exe")
    } else {
        name.contains("windows") && name.ends_with(".zip") && !name.contains("portable")
    }
}

pub(super) fn install(exe: &Path, bytes: &[u8], portable: bool) -> Result<(), String> {
    let stage = exe.with_file_name(format!(".feather-update-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&stage).map_err(|e| format!("Cannot stage Windows update: {e}"))?;
    let result = if portable {
        if !bytes.starts_with(b"MZ") {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Expected portable Windows executable",
            ))
        } else {
            fs::write(stage.join(APP), bytes).and_then(|_| swap(exe, &stage, false))
        }
    } else {
        install_staged(exe, &stage, bytes)
    };
    let _ = fs::remove_dir_all(stage);
    result.map_err(|e| format!("Windows update failed: {e}"))
}

fn install_staged(exe: &Path, stage: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let name = file.name().rsplit(['/', '\\']).next().unwrap_or_default();
        let Some(target) = [APP, HELPER, LICENSE]
            .into_iter()
            .find(|n| n.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        let mut out = fs::File::create_new(stage.join(target))?;
        if io::copy(&mut file, &mut out)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Empty {target}"),
            ));
        }
    }
    let bundled = stage.join(HELPER).is_file();
    if !stage.join(APP).is_file() || bundled != stage.join(LICENSE).is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Incomplete Windows package",
        ));
    }

    swap(exe, stage, bundled)
}

fn swap(exe: &Path, stage: &Path, bundled: bool) -> io::Result<()> {
    // Replace the running executable last. Keep its backup until the next launch.
    let mut replaced: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = (|| {
        for name in [LICENSE, HELPER, APP] {
            if name != APP && !bundled {
                continue;
            }
            let dest = if name == APP {
                exe.to_owned()
            } else {
                exe.with_file_name(name)
            };
            let backup = if dest.exists() {
                let old = if name == APP {
                    exe.with_extension("exe.old")
                } else {
                    exe.with_file_name(format!("{name}.old"))
                };
                if old.exists() {
                    fs::remove_file(&old)?;
                }
                fs::rename(&dest, &old)?;
                Some(old)
            } else {
                None
            };
            replaced.push((dest.clone(), backup));
            fs::rename(stage.join(name), dest)?;
        }
        Ok(())
    })();
    if result.is_err() {
        for (dest, backup) in replaced.into_iter().rev() {
            let _ = fs::remove_file(&dest);
            if let Some(old) = backup {
                let _ = fs::rename(old, dest);
            }
        }
    } else {
        for (dest, backup) in replaced {
            if dest != exe {
                if let Some(old) = backup {
                    let _ = fs::remove_file(old);
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn portable_swap_only_replaces_the_running_executable() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("Feather Portable.exe");
        fs::write(&exe, "initial").unwrap();
        assert!(install(&exe, &archive(&[APP]), true).is_err());
        install(&exe, b"MZportable", true).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"MZportable");
        assert_eq!(fs::read(exe.with_extension("exe.old")).unwrap(), b"initial");
        assert!(!dir.path().join(HELPER).exists());
    }

    #[test]
    fn windows_updates_stay_in_the_same_edition() {
        let regular = "Feather-v1.0-windows-x86_64.zip";
        let standalone = "Feather-v1.0-windows-x86_64-portable.exe";
        for portable in [true, false] {
            assert_eq!(matches_release(regular, portable), !portable);
            assert_eq!(matches_release(standalone, portable), portable);
            assert!(!matches_release("Feather-ffmpeg-source.tar", portable));
        }
    }

    fn archive(names: &[&str]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in names {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(name.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn failed_executable_swap_restores_helper_and_license() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let exe = dir.join(APP);
        for name in [APP, HELPER, LICENSE] {
            fs::write(dir.join(name), "original").unwrap();
        }
        // An occupied backup path prevents the final swap.
        fs::create_dir(exe.with_extension("exe.old")).unwrap();
        assert!(install(&exe, &archive(&[APP, HELPER, LICENSE]), false).is_err());
        for name in [APP, HELPER, LICENSE] {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), "original");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn installs_known_files_and_accepts_legacy_updates() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let exe = dir.join(APP);
        fs::write(&exe, "initial").unwrap();
        assert!(install(&exe, &archive(&[APP, HELPER]), false).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "initial");
        install(&exe, &archive(&[APP, HELPER, LICENSE, "other.exe"]), false).unwrap();
        for name in [APP, HELPER, LICENSE] {
            assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), name);
        }
        assert!(!dir.join("other.exe").exists());
        install(&exe, &archive(&["legacy/feather.exe"]), false).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "legacy/feather.exe");
        assert!(dir.join(HELPER).exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
