//! Built-in Eicon Studio (GIF / Image eicon grid creator).
//!
//! Converts animated GIFs or static images into 100×100 F-Chat eicons or multi-tile
//! eicon grids (`1x1` up to `3x3`) with automatic format detection, best-fit grid
//! selection, Square/Circle frames, outer borders, color overlays, presets, and
//! automatic <=499 KB per-tile GIF compression.

pub mod canvas;
pub mod presets;
pub mod preview;
pub mod process;
pub mod quantize;
pub mod state;
pub mod ui;
mod ui_controls;
mod ui_preview;
#[cfg(test)]
mod tests;

pub use canvas::{
    aspect_ratio_matches, best_grid_for_dimensions, fit_zoom_for_dimensions, simplify_ratio,
    validate_aspect_ratio_dims, validate_frame_shape,
};
pub use state::EiconMakerState;
pub use ui::show_eicon_maker_modal;

use serde::{Deserialize, Serialize};

pub const MAX_SIZE_KB: usize = 499;
pub const MAX_SIZE_BYTES: usize = MAX_SIZE_KB * 1024;
pub const TILE_SIZE: u32 = 100;
pub const DEFAULT_BORDER_WIDTH: u32 = 5;
pub const MIN_BORDER_WIDTH: u32 = 1;
pub const MAX_BORDER_WIDTH: u32 = 20;
pub const MIN_CROP_ZOOM: f32 = 0.25;
pub const MAX_CROP_ZOOM: f32 = 4.0;
pub const ASPECT_RATIO_TOLERANCE: f64 = 0.03;
pub const PRESETS_FILENAME: &str = "eicon_presets.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputMode {
    #[serde(rename = "GIF")]
    Gif,
    #[serde(rename = "Image")]
    Image,
}

impl Default for InputMode {
    fn default() -> Self {
        Self::Gif
    }
}

impl InputMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gif => "GIF",
            Self::Image => "Image",
        }
    }

    pub fn detect_from_path(path: &std::path::Path) -> Option<Self> {
        // Check GIF header magic bytes first when the file is readable.
        if let Ok(mut f) = std::fs::File::open(path) {
            let mut magic = [0u8; 6];
            if std::io::Read::read_exact(&mut f, &mut magic).is_ok()
                && (&magic == b"GIF87a" || &magic == b"GIF89a")
            {
                return Some(Self::Gif);
            }
        }
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        if ext == "gif" {
            Some(Self::Gif)
        } else if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
            Some(Self::Image)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridLayout {
    #[serde(rename = "1x1")]
    G1x1,
    #[serde(rename = "2x2")]
    G2x2,
    #[serde(rename = "2x1")]
    G2x1,
    #[serde(rename = "1x2")]
    G1x2,
    #[serde(rename = "3x1")]
    G3x1,
    #[serde(rename = "1x3")]
    G1x3,
    #[serde(rename = "3x2")]
    G3x2,
    #[serde(rename = "2x3")]
    G2x3,
    #[serde(rename = "3x3")]
    G3x3,
}

impl Default for GridLayout {
    fn default() -> Self {
        Self::G2x2
    }
}

impl GridLayout {
    pub const ALL: [Self; 9] = [
        Self::G1x1,
        Self::G2x2,
        Self::G2x1,
        Self::G1x2,
        Self::G3x1,
        Self::G1x3,
        Self::G3x2,
        Self::G2x3,
        Self::G3x3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::G1x1 => "1x1",
            Self::G2x2 => "2x2",
            Self::G2x1 => "2x1",
            Self::G1x2 => "1x2",
            Self::G3x1 => "3x1",
            Self::G1x3 => "1x3",
            Self::G3x2 => "3x2",
            Self::G2x3 => "2x3",
            Self::G3x3 => "3x3",
        }
    }

    pub fn cols(self) -> u32 {
        match self {
            Self::G1x1 | Self::G1x2 | Self::G1x3 => 1,
            Self::G2x2 | Self::G2x1 | Self::G2x3 => 2,
            Self::G3x1 | Self::G3x2 | Self::G3x3 => 3,
        }
    }

    pub fn rows(self) -> u32 {
        match self {
            Self::G1x1 | Self::G2x1 | Self::G3x1 => 1,
            Self::G2x2 | Self::G1x2 | Self::G3x2 => 2,
            Self::G1x3 | Self::G2x3 | Self::G3x3 => 3,
        }
    }

    pub fn tile_count(self) -> usize {
        (self.cols() * self.rows()) as usize
    }

    pub fn is_square(self) -> bool {
        self.cols() == self.rows()
    }

    pub fn canvas_size(self) -> (u32, u32) {
        (self.cols() * TILE_SIZE, self.rows() * TILE_SIZE)
    }

    pub fn target_ratio(self) -> f64 {
        self.cols() as f64 / self.rows() as f64
    }

    pub fn ratio_label(self) -> String {
        let (a, b) = simplify_ratio(self.cols(), self.rows());
        format!("{a}:{b}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameShape {
    Square,
    Circle,
}

impl Default for FrameShape {
    fn default() -> Self {
        Self::Square
    }
}

impl FrameShape {
    pub const ALL: [Self; 2] = [Self::Square, Self::Circle];

    pub fn label(self) -> &'static str {
        match self {
            Self::Square => "Square",
            Self::Circle => "Circle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CropMode {
    Exact,
    Crop,
}

impl Default for CropMode {
    fn default() -> Self {
        Self::Crop
    }
}

impl CropMode {
    pub const ALL: [Self; 2] = [Self::Exact, Self::Crop];

    pub fn label(self) -> &'static str {
        match self {
            Self::Exact => "Exact ratio",
            Self::Crop => "Crop to grid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorPreset {
    None,
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Purple,
    Blue,
    Pink,
    Gray,
    Brown,
    White,
    Black,
    Custom,
}

impl Default for ColorPreset {
    fn default() -> Self {
        Self::None
    }
}

impl ColorPreset {
    pub const ALL: [Self; 14] = [
        Self::None,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Purple,
        Self::Blue,
        Self::Pink,
        Self::Gray,
        Self::Brown,
        Self::White,
        Self::Black,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Cyan => "cyan",
            Self::Purple => "purple",
            Self::Blue => "blue",
            Self::Pink => "pink",
            Self::Gray => "gray",
            Self::Brown => "brown",
            Self::White => "white",
            Self::Black => "black",
            Self::Custom => "custom",
        }
    }

    pub fn preset_hex(self) -> Option<&'static str> {
        match self {
            Self::None | Self::Custom => None,
            Self::Red => Some("#ff0000"),
            Self::Orange => Some("#ff8000"),
            Self::Yellow => Some("#ffe600"),
            Self::Green => Some("#00c850"),
            Self::Cyan => Some("#00dcff"),
            Self::Purple => Some("#a03cff"),
            Self::Blue => Some("#286eff"),
            Self::Pink => Some("#ff5abe"),
            Self::Gray => Some("#8c8c8c"),
            Self::Brown => Some("#824b23"),
            Self::White => Some("#ffffff"),
            Self::Black => Some("#000000"),
        }
    }

    pub fn preset_rgb(self) -> Option<[u8; 3]> {
        self.preset_hex().and_then(|h| parse_hex_rgb(h).ok())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EiconMakerConfig {
    #[serde(default)]
    pub grid: GridLayout,
    #[serde(default)]
    pub frame_shape: FrameShape,
    #[serde(default)]
    pub border_color: ColorPreset,
    #[serde(default = "default_custom_hex")]
    pub border_hex: String,
    #[serde(default = "default_border_width")]
    pub border_width: u32,
    #[serde(default)]
    pub overlay_color: ColorPreset,
    #[serde(default = "default_custom_hex")]
    pub overlay_hex: String,
    #[serde(default = "default_overlay_opacity")]
    pub overlay_opacity: u8,
    #[serde(default)]
    pub crop_mode: CropMode,
    #[serde(default)]
    pub crop_pan_x: f32,
    #[serde(default)]
    pub crop_pan_y: f32,
    #[serde(default = "default_crop_zoom")]
    pub crop_zoom: f32,
}

fn default_custom_hex() -> String {
    "#a03cff".to_string()
}

fn default_border_width() -> u32 {
    DEFAULT_BORDER_WIDTH
}

fn default_overlay_opacity() -> u8 {
    25
}

fn default_crop_zoom() -> f32 {
    1.0
}

impl Default for EiconMakerConfig {
    fn default() -> Self {
        Self {
            grid: GridLayout::G2x2,
            frame_shape: FrameShape::Square,
            border_color: ColorPreset::None,
            border_hex: default_custom_hex(),
            border_width: DEFAULT_BORDER_WIDTH,
            overlay_color: ColorPreset::None,
            overlay_hex: default_custom_hex(),
            overlay_opacity: default_overlay_opacity(),
            crop_mode: CropMode::Crop,
            crop_pan_x: 0.0,
            crop_pan_y: 0.0,
            crop_zoom: 1.0,
        }
    }
}

impl EiconMakerConfig {
    pub fn sanitize(&mut self) {
        self.border_width = self.border_width.clamp(MIN_BORDER_WIDTH, MAX_BORDER_WIDTH);
        self.overlay_opacity = self.overlay_opacity.min(100);
        self.crop_pan_x = self.crop_pan_x.clamp(-1.0, 1.0);
        self.crop_pan_y = self.crop_pan_y.clamp(-1.0, 1.0);
        self.crop_zoom = self.crop_zoom.clamp(MIN_CROP_ZOOM, MAX_CROP_ZOOM);
        if let Some(hex) = self.border_color.preset_hex() {
            self.border_hex = hex.to_string();
        }
        if let Some(hex) = self.overlay_color.preset_hex() {
            self.overlay_hex = hex.to_string();
        }
    }

    pub fn resolved_border_rgb(&self) -> Result<Option<[u8; 3]>, String> {
        resolve_color(self.border_color, &self.border_hex)
    }

    pub fn resolved_overlay_rgb(&self) -> Result<Option<[u8; 3]>, String> {
        resolve_color(self.overlay_color, &self.overlay_hex)
    }
}

pub fn parse_hex_rgb(value: &str) -> Result<[u8; 3], String> {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' || !bytes[1..].iter().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Invalid HEX color: {trimmed}. Use format #RRGGBB."));
    }
    let r = u8::from_str_radix(&trimmed[1..3], 16).map_err(|_| trimmed.to_string())?;
    let g = u8::from_str_radix(&trimmed[3..5], 16).map_err(|_| trimmed.to_string())?;
    let b = u8::from_str_radix(&trimmed[5..7], 16).map_err(|_| trimmed.to_string())?;
    Ok([r, g, b])
}

pub fn format_rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

pub fn resolve_color(preset: ColorPreset, custom_hex: &str) -> Result<Option<[u8; 3]>, String> {
    match preset {
        ColorPreset::None => Ok(None),
        ColorPreset::Custom => parse_hex_rgb(custom_hex).map(Some),
        other => Ok(other.preset_rgb()),
    }
}
