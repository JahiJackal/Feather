//! Shared palette fields for the editor, saved themes and standalone JSON files.
use super::ThemePalette;
use egui::Color32;
use fchat_storage::{CustomTheme, GeneralSettings, ThemeKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub alpha: bool,
    access: fn(&mut ThemePalette) -> &mut Color32,
}

impl Field {
    pub fn color(&self, mut palette: ThemePalette) -> Color32 {
        *(self.access)(&mut palette)
    }

    pub fn parse(&self, hex: &str) -> Result<[u8; 4], String> {
        let hex = hex.trim();
        let digits = hex.strip_prefix('#').unwrap_or(hex);
        if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("{} needs a hex color like #3478AF.", self.label));
        }
        let mut rgba = [255; 4];
        for (i, channel) in rgba.iter_mut().take(digits.len() / 2).enumerate() {
            *channel = u8::from_str_radix(&digits[i * 2..i * 2 + 2], 16).unwrap();
        }
        if !self.alpha && rgba[3] != 255 {
            return Err(format!("{} must be opaque.", self.label));
        }
        Ok(rgba)
    }

    pub fn rgba(&self, settings: &GeneralSettings, palette: ThemePalette) -> [u8; 4] {
        settings
            .custom_theme()
            .and_then(|t| t.colors.get(self.key).copied())
            .unwrap_or_else(|| self.color(palette).to_srgba_unmultiplied())
    }
}

pub fn hex([r, g, b, a]: [u8; 4]) -> String {
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

macro_rules! field {
    ($key:ident, $label:literal, $alpha:literal) => {
        Field {
            key: stringify!($key),
            label: $label,
            alpha: $alpha,
            access: |p| &mut p.$key,
        }
    };
}

pub const GROUPS: &[(&str, &[Field])] = &[
    (
        "Surfaces",
        &[
            field!(body_bg, "Background", false),
            field!(sidebar_bg, "Sidebar", false),
            field!(panel_bg, "Panels", false),
            field!(input_bg, "Text boxes", false),
            field!(border, "Borders", false),
        ],
    ),
    (
        "Text and accents",
        &[
            field!(text_primary, "Main text", false),
            field!(text_muted, "Muted text", false),
            field!(accent, "Accent", false),
            field!(accent_hover, "Hover accent", false),
            field!(bookmark, "Bookmarks", false),
        ],
    ),
    (
        "Chat",
        &[
            field!(own_msg_bg, "My messages", true),
            field!(highlight_bg, "Highlights", true),
            field!(warn_bg, "Warnings", true),
            field!(ad_bg, "Ads", true),
            field!(timestamp_bg, "Time badge", false),
            field!(timestamp_fg, "Time text", false),
        ],
    ),
    (
        "Status",
        &[
            field!(success, "Success", false),
            field!(warning, "Warning", false),
            field!(danger, "Error", false),
        ],
    ),
];

fn fields() -> impl Iterator<Item = &'static Field> {
    GROUPS.iter().flat_map(|(_, fields)| fields.iter())
}

impl ThemePalette {
    pub fn for_settings(settings: &GeneralSettings) -> Self {
        let Some(theme) = settings.custom_theme() else {
            return Self::for_theme(settings.theme);
        };
        let mut palette = Self::for_theme(theme.base);
        for field in fields() {
            if let Some(&[r, g, b, a]) = theme.colors.get(field.key) {
                *(field.access)(&mut palette) = Color32::from_rgba_unmultiplied(r, g, b, a);
            }
        }
        palette
    }
}

// This file format deliberately has no access to login details or other preferences.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    version: u8,
    name: String,
    base: ThemeKind,
    colors: BTreeMap<String, String>,
}

pub fn active_name(settings: &GeneralSettings) -> &str {
    settings
        .custom_theme()
        .map(|t| t.name.as_str())
        .unwrap_or(settings.theme.label())
}

pub fn export(settings: &GeneralSettings) -> Result<String, String> {
    let palette = ThemePalette::for_settings(settings);
    let file = ThemeFile {
        version: 1,
        name: active_name(settings).to_owned(),
        base: settings.theme,
        colors: fields()
            .map(|field| (field.key.to_owned(), hex(field.rgba(settings, palette))))
            .collect(),
    };
    serde_json::to_string_pretty(&file).map_err(|e| e.to_string())
}

pub fn import(bytes: &[u8]) -> Result<CustomTheme, String> {
    let file: ThemeFile =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid Feather theme file. {e}"))?;
    if file.version != 1 {
        return Err(format!("Unsupported theme version {}.", file.version));
    }
    let name = file.name.trim();
    if name.is_empty()
        || name.chars().any(char::is_control)
        || name.chars().count() > CustomTheme::MAX_NAME_LEN
    {
        return Err("Theme names must contain 1 to 80 printable characters.".into());
    }
    if file.colors.is_empty() {
        return Err("This theme doesn't contain any colors.".into());
    }
    let mut theme = CustomTheme {
        name: name.into(),
        base: file.base,
        colors: BTreeMap::new(),
    };
    for (key, value) in file.colors {
        let field = fields()
            .find(|f| f.key == key)
            .ok_or_else(|| format!("Unknown theme color '{key}'."))?;
        theme.colors.insert(key, field.parse(&value)?);
    }
    Ok(theme)
}
