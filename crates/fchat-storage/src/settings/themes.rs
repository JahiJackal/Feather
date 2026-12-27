use super::GeneralSettings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeKind {
    #[default]
    DefaultNavy,
    Dark,
    TruePureDark,
    Light,
    Dracula,
    Latte,
    Frappe,
    Macchiato,
    Mocha,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 9] = [
        ThemeKind::DefaultNavy,
        ThemeKind::Dark,
        ThemeKind::TruePureDark,
        ThemeKind::Light,
        ThemeKind::Dracula,
        ThemeKind::Latte,
        ThemeKind::Frappe,
        ThemeKind::Macchiato,
        ThemeKind::Mocha,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ThemeKind::DefaultNavy => "Default (Navy)",
            ThemeKind::Dark => "Pure Dark",
            ThemeKind::TruePureDark => "True Pure Dark",
            ThemeKind::Light => "Light",
            ThemeKind::Dracula => "Dracula",
            ThemeKind::Latte => "Catppuccin Latte",
            ThemeKind::Frappe => "Catppuccin Frappé",
            ThemeKind::Macchiato => "Catppuccin Macchiato",
            ThemeKind::Mocha => "Catppuccin Mocha",
        }
    }
}

/// Colors are straight (unmultiplied) sRGBA. Missing entries inherit from the base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomTheme {
    pub name: String,
    pub base: ThemeKind,
    pub colors: BTreeMap<String, [u8; 4]>,
}

impl CustomTheme {
    pub const MAX_NAME_LEN: usize = 80;
}

impl GeneralSettings {
    pub fn custom_theme(&self) -> Option<&CustomTheme> {
        self.custom_themes.get(self.active_custom_theme?)
    }

    pub fn select_builtin_theme(&mut self, base: ThemeKind) {
        self.theme = base;
        self.active_custom_theme = None;
    }

    pub fn select_custom_theme(&mut self, index: usize) {
        if let Some(theme) = self.custom_themes.get(index) {
            self.theme = theme.base;
            self.active_custom_theme = Some(index);
        }
    }

    pub fn theme_name_taken(&self, name: &str) -> bool {
        ThemeKind::ALL
            .iter()
            .any(|t| t.label().eq_ignore_ascii_case(name))
            || self
                .custom_themes
                .iter()
                .any(|t| t.name.eq_ignore_ascii_case(name))
    }

    /// Importing or editing a preset never overwrites an existing theme.
    pub fn add_theme(&mut self, mut theme: CustomTheme) -> &mut CustomTheme {
        let original = theme.name.trim();
        let mut name = original.to_owned();
        let mut suffix = 2;
        while self.theme_name_taken(&name) {
            let ending = format!(" ({suffix})");
            name = original
                .chars()
                .take(CustomTheme::MAX_NAME_LEN - ending.len())
                .collect();
            name.push_str(&ending);
            suffix += 1;
        }
        theme.name = name;
        self.custom_themes.push(theme);
        self.select_custom_theme(self.custom_themes.len() - 1);
        self.custom_themes.last_mut().unwrap()
    }

    pub fn edit_theme(&mut self) -> &mut CustomTheme {
        if let Some(index) = self
            .active_custom_theme
            .filter(|&i| i < self.custom_themes.len())
        {
            return &mut self.custom_themes[index];
        }
        self.add_theme(CustomTheme {
            name: format!("{} custom", self.theme.label()),
            base: self.theme,
            colors: BTreeMap::new(),
        })
    }

    pub fn remove_active_theme(&mut self) {
        if let Some(index) = self
            .active_custom_theme
            .take()
            .filter(|&i| i < self.custom_themes.len())
        {
            self.theme = self.custom_themes.remove(index).base;
        }
    }
}
