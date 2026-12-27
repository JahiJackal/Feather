//! Compile-time generator for `assets/silhouettes/silhouettes.json`.
//!
//! Adding a new silhouette or Visualiser reference preset only requires dropping the `.svg`
//! into `assets/silhouettes/` and adding an entry to `assets/silhouettes/silhouettes.json`.

use serde::Deserialize;
use std::collections::HashSet;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Deserialize)]
struct Manifest {
    silhouettes: Vec<SilhouetteEntry>,
    references: Vec<ReferenceEntry>,
}

#[derive(Deserialize)]
struct SilhouetteEntry {
    key: String,
    #[serde(default)]
    vb_w: Option<f32>,
    #[serde(default)]
    vb_h: Option<f32>,
}

#[derive(Deserialize)]
struct ReferenceEntry {
    id: u8,
    key: String,
    #[serde(default)]
    svg: Option<String>,
    name: String,
    height_cm: f64,
    weight_kg: f64,
    category: String,
}

fn parse_viewbox_wh(svg: &str) -> Option<(f32, f32)> {
    let lower = svg.to_ascii_lowercase();
    let idx = lower.find("viewbox")?;
    let after = &svg[idx + "viewbox".len()..];
    let eq = after.find('=')?;
    let rest = after[eq + 1..].trim_start();
    let quote = rest.as_bytes().first().copied()?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let val = &rest[1..];
    let end = val.find(quote as char)?;
    let nums: Vec<f32> = val[..end]
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some((nums[2], nums[3]))
    } else {
        None
    }
}

fn find_msvc_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(kits_root)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        let candidate = ver.join("x64").join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn embed_windows_icon(manifest_dir: &str, out_dir: &str) {
    let ico_path = Path::new(manifest_dir).join("../../assets/icon.ico");
    let ico_abs = ico_path
        .canonicalize()
        .unwrap_or_else(|e| panic!("missing Windows icon {}: {e}", ico_path.display()));
    println!("cargo:rerun-if-changed={}", ico_abs.display());

    // Strip Windows extended-length prefix (\\?\) so windres and rc.exe parse the path cleanly.
    let mut ico_str = ico_abs.to_string_lossy().into_owned();
    if let Some(stripped) = ico_str.strip_prefix(r"\\?\") {
        ico_str = stripped.to_owned();
    }
    let ico_rc = ico_str.replace('\\', "/");

    let rc_path = Path::new(out_dir).join("feather_icon.rc");
    fs::write(&rc_path, format!("1 ICON \"{ico_rc}\"\n")).expect("failed to write feather_icon.rc");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        let rc = find_msvc_rc().expect(
            "rc.exe not found in PATH or Windows Kits 10 SDK (needed to embed Windows icon)",
        );
        let res_path = Path::new(out_dir).join("feather_icon.res");
        let status = Command::new(&rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_path)
            .arg(&rc_path)
            .status()
            .unwrap_or_else(|e| panic!("failed to run {}: {e}", rc.display()));
        assert!(status.success(), "rc.exe failed to compile feather_icon.rc");
        println!("cargo:rustc-link-arg-bin=feather={}", res_path.display());
    } else {
        let windres = ["x86_64-w64-mingw32-windres", "windres"]
            .into_iter()
            .find(|cmd| Command::new(cmd).arg("--version").output().is_ok())
            .expect("windres not found (needed to embed Windows icon for GNU target)");
        let obj_path = Path::new(out_dir).join("feather_icon.o");
        let status = Command::new(windres)
            .args(["-O", "coff", "-F", "pe-x86-64"])
            .arg(&rc_path)
            .arg(&obj_path)
            .status()
            .unwrap_or_else(|e| panic!("failed to run {windres}: {e}"));
        assert!(
            status.success(),
            "{windres} failed to compile feather_icon.rc"
        );
        println!("cargo:rustc-link-arg-bin=feather={}", obj_path.display());
    }
}

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon(&manifest_dir, &out_dir);
    }
    if env::var_os("CARGO_FEATURE_PORTABLE").is_some()
        && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
    {
        println!("cargo:rerun-if-env-changed=FEATHER_FFMPEG_DIR");
        let dir = env::var_os("FEATHER_FFMPEG_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new("../../target/video-helper/bundle").to_owned());
        let dir = dir
            .canonicalize()
            .expect("Set FEATHER_FFMPEG_DIR to the Windows FFmpeg bundle");
        for (key, file) in [
            ("FEATHER_DECODER", "feather-ffmpeg.exe"),
            ("FEATHER_DECODER_LICENSE", "feather-ffmpeg-LICENSE.txt"),
        ] {
            let path = dir.join(file);
            assert!(path.is_file(), "Missing {file} in FEATHER_FFMPEG_DIR");
            println!("cargo:rerun-if-changed={}", path.display());
            println!("cargo:rustc-env={key}={}", path.display());
        }
    }
    let sil_dir = Path::new(&manifest_dir).join("assets/silhouettes");
    let json_path = sil_dir.join("silhouettes.json");
    println!("cargo:rerun-if-changed={}", json_path.display());

    let raw = fs::read_to_string(&json_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", json_path.display()));
    let manifest: Manifest = serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", json_path.display()));

    let mut sil_keys = HashSet::new();
    let mut out = String::new();
    out.push_str(
        "// @generated by crates/feather-ui/build.rs from assets/silhouettes/silhouettes.json\n\n",
    );
    out.push_str("pub const ALL_SILHOUETTES: &[SvgSilhouetteDef] = &[\n");

    for entry in &manifest.silhouettes {
        assert!(
            sil_keys.insert(entry.key.clone()),
            "duplicate silhouette key '{}' in silhouettes.json",
            entry.key
        );
        let svg_path = sil_dir.join(format!("{}.svg", entry.key));
        assert!(
            svg_path.exists(),
            "missing SVG file for silhouette '{}': {}",
            entry.key,
            svg_path.display()
        );
        println!("cargo:rerun-if-changed={}", svg_path.display());

        let (vb_w, vb_h) = match (entry.vb_w, entry.vb_h) {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => (w, h),
            _ => {
                let svg_xml = fs::read_to_string(&svg_path)
                    .unwrap_or_else(|e| panic!("failed to read {}: {e}", svg_path.display()));
                parse_viewbox_wh(&svg_xml).unwrap_or_else(|| {
                    panic!(
                        "silhouette '{}' must specify vb_w/vb_h in silhouettes.json or a valid viewBox in {}.svg",
                        entry.key, entry.key
                    )
                })
            }
        };

        let abs_svg = svg_path.canonicalize().unwrap_or_else(|_| svg_path.clone());
        let abs_str = abs_svg.to_string_lossy().replace('\\', "/");
        writeln!(
            out,
            "    SvgSilhouetteDef {{ key: {:?}, vb_w: {:.4}_f32, vb_h: {:.4}_f32, svg_xml: include_str!({:?}) }},",
            entry.key, vb_w, vb_h, abs_str
        )
        .unwrap();
    }
    out.push_str("];\n\n");

    let mut ref_ids = HashSet::new();
    let mut ref_keys = HashSet::new();
    out.push_str("#[derive(Debug, Clone, Copy)]\n");
    out.push_str("pub struct BuiltinRefEntry {\n");
    out.push_str("    pub id: u8,\n");
    out.push_str("    pub key: &'static str,\n");
    out.push_str("    pub svg_key: &'static str,\n");
    out.push_str("    pub name: &'static str,\n");
    out.push_str("    pub height_cm: f64,\n");
    out.push_str("    pub weight_kg: f64,\n");
    out.push_str("    pub category: &'static str,\n");
    out.push_str("}\n\n");
    out.push_str("pub const BUILTIN_REFERENCES: &[BuiltinRefEntry] = &[\n");

    for r in &manifest.references {
        assert!(
            ref_ids.insert(r.id),
            "duplicate reference id {} in silhouettes.json",
            r.id
        );
        assert!(
            ref_keys.insert(r.key.clone()),
            "duplicate reference key '{}' in silhouettes.json",
            r.key
        );
        let svg_key = r.svg.as_deref().unwrap_or(r.key.as_str());
        assert!(
            sil_keys.contains(svg_key),
            "reference '{}' points to unknown silhouette '{}'",
            r.key,
            svg_key
        );
        assert!(
            matches!(
                r.category.as_str(),
                "micro" | "small" | "people_and_everyday" | "buildings" | "macro"
            ),
            "reference '{}' has unknown category '{}' (expected micro, small, people_and_everyday, buildings, or macro)",
            r.key,
            r.category
        );
        writeln!(
            out,
            "    BuiltinRefEntry {{ id: {}, key: {:?}, svg_key: {:?}, name: {:?}, height_cm: {:?}_f64, weight_kg: {:?}_f64, category: {:?} }},",
            r.id, r.key, svg_key, r.name, r.height_cm, r.weight_kg, r.category
        )
        .unwrap();
    }
    out.push_str("];\n");

    fs::write(Path::new(&out_dir).join("silhouettes_gen.rs"), out)
        .expect("failed to write silhouettes_gen.rs");
}
