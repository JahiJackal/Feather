use fchat_storage::{BackupExportOptions, BackupImportOptions};
use std::path::PathBuf;
#[derive(Debug, Clone)]
pub enum FriendChange {
    Refresh,
    Send(String, u64),
    Remove(String, u64),
    Cancel(u64),
    Accept(u64),
    Deny(u64),
}

/// Actions emitted by modals to be executed by `FeatherApp`.
#[derive(Debug, Clone)]
pub enum ModalAction {
    FetchProfile(String),
    FetchProfileFriends {
        character_id: u64,
        request_id: uuid::Uuid,
    },
    FetchGuestbook {
        character_id: u64,
        page: u32,
    },
    FetchMemo(String),
    SaveMemo {
        target_name: String,
        target_id: u64,
        note: String,
    },
    ToggleBookmark {
        name: String,
        add: bool,
    },
    CharacterFriends {
        target_name: String,
        target_id: u64,
        change: FriendChange,
    },
    SubmitReport {
        character: String,
        report_text: String,
        channel: String,
        report_user: Option<String>,
    },
    SaveGeneralSettings,
    OpenProfile(String),
    OpenUserMenu(String),
    JoinChannel(String),
    OpenUrl(String),
    OpenMediaLightbox(String),
    SaveMosaic(String),
    ToggleCategory(String, crate::chat::eicon_picker::CategoryItem),
    TogglePinEIcon {
        name: String,
        global: bool,
    },
    VisualizeMeasurement {
        label: String,
        cm: f64,
        width_cm: Option<f64>,
        subject: Option<String>,
        owner: Option<String>,
        preferred_shape: Option<crate::visualize_modal::TargetShape>,
        image_url: Option<String>,
    },
    OpenProfileCompare {
        character_name: String,
        initial_mode: Option<crate::profile::measurements::ProfileCompareMode>,
    },
    OpenVisualiserSnapshot(String),
    ScanHorizon,
    PickHorizonFolder,
    ImportHorizon,
    PickBackupFile,
    InspectBackup(PathBuf),
    RunBackupImport {
        path: PathBuf,
        options: BackupImportOptions,
    },
    RefreshBackupInventory,
    PickExportBackupDest(BackupExportOptions),
    PickAutoBackupDir,
    RunAutoBackupNow,
    PickLogDir,
    PickFontFile,
    ImportTheme,
    ExportTheme,
    PickSxcuFile,
    PickSpellcheckDict,
    TestImageUploader(Option<String>),
    PickImageToUpload {
        conv_key: String,
        provider: Option<String>,
    },
    PickEiconMakerInput,
    PickEiconMakerOutputDir,
    CheckForUpdates,
    RefreshSiteCounts,
    ConfirmLogout,
    ConfirmCloseTab,
    ConfirmQuit,
    OpenPath(PathBuf),
    #[cfg(windows)]
    LaunchWindowsInstaller,
}

use crate::bbcode_render::BBCodeAction;

impl From<BBCodeAction> for ModalAction {
    fn from(action: BBCodeAction) -> Self {
        match action {
            BBCodeAction::LeftClickUser(name) => Self::OpenProfile(name),
            BBCodeAction::RightClickUser(name) => Self::OpenUserMenu(name),
            BBCodeAction::JoinChannel(channel) => Self::JoinChannel(channel),
            BBCodeAction::OpenUrl(url) => Self::OpenUrl(url),
            BBCodeAction::OpenMediaLightbox(url) => Self::OpenMediaLightbox(url),
            BBCodeAction::ToggleCategory(category, item) => Self::ToggleCategory(category, item),
            BBCodeAction::SaveMosaic(code) => Self::SaveMosaic(code),
            BBCodeAction::TogglePinEIcon { name, global } => Self::TogglePinEIcon { name, global },
            BBCodeAction::VisualizeMeasurement {
                label,
                cm,
                image_url,
            } => Self::VisualizeMeasurement {
                label,
                cm,
                width_cm: None,
                subject: None,
                owner: None,
                preferred_shape: None,
                image_url,
            },
            BBCodeAction::OpenVisualiserSnapshot(payload) => Self::OpenVisualiserSnapshot(payload),
        }
    }
}

impl ModalAction {
    pub fn for_subject(action: BBCodeAction, name: &str) -> Self {
        let mut action = Self::from(action);
        if let Self::VisualizeMeasurement { subject, owner, .. } = &mut action {
            *subject = Some(name.to_owned());
            *owner = Some(name.to_owned());
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measurements_keep_the_image_and_optional_character() {
        let measurement = || BBCodeAction::VisualizeMeasurement {
            label: "2 m".into(),
            cm: 200.,
            image_url: Some("picture".into()),
        };
        assert!(matches!(
            ModalAction::from(measurement()),
            ModalAction::VisualizeMeasurement { subject: None, .. }
        ));
        let ModalAction::VisualizeMeasurement {
            subject,
            owner,
            image_url,
            cm,
            ..
        } = ModalAction::for_subject(measurement(), "Alice")
        else {
            panic!("expected a measurement")
        };
        assert_eq!(owner, subject);
        assert_eq!(subject.as_deref(), Some("Alice"));
        assert_eq!(image_url.as_deref(), Some("picture"));
        assert_eq!(cm, 200.);
    }

    #[test]
    fn subject_does_not_redirect_links_or_change_pin_scope() {
        assert!(
            matches!(ModalAction::for_subject(BBCodeAction::RightClickUser("Bob".into()),"Alice"),ModalAction::OpenUserMenu(name) if name=="Bob")
        );
        assert!(
            matches!(ModalAction::for_subject(BBCodeAction::TogglePinEIcon{name:"cat".into(),global:false},"Alice"),ModalAction::TogglePinEIcon{name,global:false} if name=="cat")
        );
    }
}
