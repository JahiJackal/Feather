//! Navigation shared by the Settings sidebar, search and direct links.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
    Theme,
    ChatDisplay,
    Chat,
    Notifications,
    Data,
    Uploader,
    Visualiser,
    Matching,
    #[cfg(windows)]
    Installation,
}

impl SettingsTab {
    pub const ALL: &'static [Self] = &[
        Self::General,
        Self::Appearance,
        Self::Theme,
        Self::ChatDisplay,
        Self::Chat,
        Self::Notifications,
        Self::Data,
        Self::Uploader,
        Self::Visualiser,
        Self::Matching,
        #[cfg(windows)]
        Self::Installation,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Theme => "Theme",
            Self::ChatDisplay => "Chat Display",
            Self::Chat => "Chat & BBCode",
            Self::Notifications => "Notifications & Pings",
            Self::Data => "Data & Storage",
            Self::Uploader => "Uploader",
            Self::Visualiser => "Visualiser",
            Self::Matching => "Matching",
            #[cfg(windows)]
            Self::Installation => "Installation",
        }
    }
}
