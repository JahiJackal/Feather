use super::{registry, shell, APP};
use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub const HELPER: &str = "feather-ffmpeg.exe";
const LICENSE: &str = "feather-ffmpeg-LICENSE.txt";

#[derive(Clone)]
pub struct Plan {
    pub folder: PathBuf,
    pub current_data: PathBuf,
    pub data: PathBuf,
    pub desktop: bool,
}

fn copy_data(source: &Path, target: &Path, root: bool) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if root && name == "cache" {
            continue;
        }
        let meta = entry.metadata()?;
        // Do not follow symlinks or directory junctions outside the user's data.
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other(format!(
                "Cannot copy a linked file or folder ({})",
                entry.path().display()
            )));
        }
        if meta.is_dir() {
            fs::create_dir(target.join(&name))?;
            copy_data(&entry.path(), &target.join(&name), false)?;
        } else if meta.is_file() {
            fs::copy(entry.path(), target.join(name))?;
        }
    }
    Ok(())
}

fn new_folder(path: &Path) -> io::Result<tempfile::TempDir> {
    if !path.is_absolute() || path.parent().is_none() || path.try_exists()? {
        return Err(io::Error::other(format!(
            "Choose another location. Feather needs a new folder at {}.",
            path.display()
        )));
    }
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    tempfile::Builder::new()
        .prefix(".feather-setup-")
        .tempdir_in(parent)
}

fn prepare_data(plan: &Plan) -> io::Result<Option<tempfile::TempDir>> {
    if plan.current_data == plan.data {
        return Ok(None);
    }
    let stage = new_folder(&plan.data)?;
    if plan.current_data.try_exists()? {
        let norm_source = super::normalize_path(&plan.current_data);
        let norm_stage = super::normalize_path(stage.path());
        if norm_stage.starts_with(&norm_source) {
            return Err(io::Error::other(
                "Choose a data location outside the current Feather data folder.",
            ));
        }
        copy_data(&plan.current_data, stage.path(), true)?;
    }
    Ok(Some(stage))
}

fn stage_program(exe: &Path, stage: &Path) -> io::Result<()> {
    fs::copy(exe, stage.join(APP))?;
    let helper = exe.with_file_name(HELPER);
    if helper.try_exists()? {
        let license = exe.with_file_name(LICENSE);
        if !license.is_file() {
            return Err(io::Error::other(
                "Extract the full Feather ZIP, including the FFmpeg license, then try again.",
            ));
        }
        fs::copy(helper, stage.join(HELPER))?;
        fs::copy(license, stage.join(LICENSE))?;
    }
    Ok(())
}

pub fn run(plan: Plan) -> io::Result<PathBuf> {
    if registry::installed_exe()?.is_some() {
        return Err(io::Error::other(
            "Feather is already installed. Open it from the Start menu.",
        ));
    }
    if plan.folder.starts_with(&plan.data) || plan.data.starts_with(&plan.folder) {
        return Err(io::Error::other(
            "Choose separate locations for the program and its data.",
        ));
    }
    let data = prepare_data(&plan)?;
    let program = new_folder(&plan.folder)?;
    stage_program(&std::env::current_exe()?, program.path())?;
    let installed = plan.folder.join(APP);
    let mut shortcuts = vec![shell::shortcut_path(false)?];
    if plan.desktop {
        shortcuts.push(shell::shortcut_path(true)?);
    }
    for path in &shortcuts {
        if path.try_exists()? {
            return Err(io::Error::other(format!(
                "A shortcut already exists at {}. Rename it first.",
                path.display()
            )));
        }
    }

    // On Windows a directory rename cannot replace an existing directory.
    // Only roll back files this attempt created. Leave the source data untouched.
    fs::rename(program.path(), &plan.folder)?;
    let mut linked = 0;
    let mut registered = false;
    let mut copied = false;
    let result = (|| {
        for path in &shortcuts {
            shell::link(&installed, path)?;
            linked += 1;
        }
        registered = true;
        registry::register(&plan.folder, plan.desktop)?;
        if let Some(stage) = &data {
            fs::rename(stage.path(), &plan.data)?;
            copied = true;
            registry::set(registry::PREFS, "DataFolder", &plan.data)?;
        }
        Ok(installed)
    })();
    if result.is_err() {
        if copied {
            if let Some(stage) = &data {
                let _ = fs::rename(&plan.data, stage.path());
            }
        }
        if registered {
            let _ = registry::unregister();
        }
        for path in &shortcuts[..linked] {
            let _ = fs::remove_file(path);
        }
        let _ = fs::rename(&plan.folder, program.path());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_only_the_windows_bundle() {
        let source = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let exe = source.path().join("download.exe");
        fs::write(&exe, "test").unwrap();
        fs::write(source.path().join("unrelated.dll"), "no").unwrap();
        fs::write(source.path().join(HELPER), "video").unwrap();
        assert!(stage_program(&exe, dest.path()).is_err());
        fs::write(source.path().join(LICENSE), "license").unwrap();
        stage_program(&exe, dest.path()).unwrap();
        for name in [APP, HELPER, LICENSE] {
            assert!(dest.path().join(name).is_file());
        }
        assert!(!dest.path().join("unrelated.dll").exists());
    }

    #[test]
    fn custom_data_copy_is_nondestructive_and_rejects_overlap() {
        let tmp = tempfile::tempdir().unwrap();
        let source = tmp.path().join("source");
        fs::create_dir_all(source.join("Owner")).unwrap();
        fs::write(source.join("Owner/drafts.txt"), "draft").unwrap();
        let mut plan = Plan {
            folder: tmp.path().join("app"),
            current_data: source.clone(),
            data: tmp.path().join("fresh"),
            desktop: false,
        };
        let stage = prepare_data(&plan).unwrap().unwrap();
        assert_eq!(
            fs::read_to_string(stage.path().join("Owner/drafts.txt")).unwrap(),
            "draft"
        );
        assert!(source.join("Owner/drafts.txt").is_file());
        plan.data = source.join("inside");
        assert!(prepare_data(&plan).is_err());
        plan.data = source.join("Owner");
        assert!(prepare_data(&plan).is_err());
    }
}
