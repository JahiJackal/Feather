//! Persistent preset storage (`eicon_presets.json`) compatible with `eiconmaker.py`.

use super::{EiconMakerConfig, PRESETS_FILENAME};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn presets_path() -> PathBuf {
    fchat_storage::default_data_dir().join(PRESETS_FILENAME)
}

pub fn load_presets_from(path: &Path) -> BTreeMap<String, EiconMakerConfig> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    let Ok(mut map) = serde_json::from_str::<BTreeMap<String, EiconMakerConfig>>(&raw) else {
        return BTreeMap::new();
    };
    for cfg in map.values_mut() {
        cfg.sanitize();
    }
    map
}

pub fn save_presets_to(path: &Path, presets: &BTreeMap<String, EiconMakerConfig>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create preset directory: {e}"))?;
    }
    let json = serde_json::to_string_pretty(presets)
        .map_err(|e| format!("Could not serialize presets: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

pub fn load_presets() -> BTreeMap<String, EiconMakerConfig> {
    load_presets_from(&presets_path())
}

pub fn save_presets(presets: &BTreeMap<String, EiconMakerConfig>) -> Result<(), String> {
    save_presets_to(&presets_path(), presets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eicon_maker::{ColorPreset, CropMode, FrameShape, GridLayout};

    #[test]
    fn loads_python_eicon_presets_json_and_roundtrips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("eicon_presets.json");
        let python_json = r##"{
            "Purple Circle 2x2": {
                "input_type": "GIF",
                "grid": "2x2",
                "frame_shape": "Circle",
                "border_color": "custom",
                "border_hex": "#a03cff",
                "border_width": 6,
                "overlay_color": "pink",
                "overlay_hex": "#ff5abe",
                "overlay_opacity": 30
            }
        }"##;
        std::fs::write(&path, python_json).unwrap();

        let loaded = load_presets_from(&path);
        assert_eq!(loaded.len(), 1);
        let cfg = loaded.get("Purple Circle 2x2").unwrap();
        assert_eq!(cfg.grid, GridLayout::G2x2);
        assert_eq!(cfg.frame_shape, FrameShape::Circle);
        assert_eq!(cfg.border_color, ColorPreset::Custom);
        assert_eq!(cfg.border_hex, "#a03cff");
        assert_eq!(cfg.border_width, 6);
        assert_eq!(cfg.overlay_color, ColorPreset::Pink);
        assert_eq!(cfg.overlay_opacity, 30);
        assert_eq!(cfg.crop_mode, CropMode::Crop);

        save_presets_to(&path, &loaded).unwrap();
        let reloaded = load_presets_from(&path);
        assert_eq!(reloaded, loaded);
    }
}
