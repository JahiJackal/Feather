//! F-List Profile Metadata (FPM) v0.4.0 parser, validator, and generator.
//!
//! Carrier: `[i=fpm1://<payload>][/i]` inside a character's profile description.
//! Implements sections 3.1–3.5 and 4.1–4.4 of the FPM draft standard, plus Feather's
//! Visualiser extension keys (`featherheightimg`, `featherpenisimg`, `featherpenissideimg`,
//! `feathercumvol`, `featherfootlen`, `featherskincolor`, `feathernailcolor`).

use crate::types::CharacterColor;

/// Maximum Unicode code points allowed in a single FPM payload (Section 3.1).
pub const FPM_MAX_PAYLOAD_CHARS: usize = 2048;
/// Maximum candidate records examined in a single description scan (Section 3.1).
pub const FPM_MAX_RECORDS: usize = 16;
/// Maximum Unicode code points allowed in an `avatar` / image URL value (Section 3.5).
pub const FPM_MAX_URL_CHARS: usize = 500;

/// Trusted image hosts allowed for FPM URL keys (`avatar`, `featherheightimg`, `featherpenisimg`).
const FPM_ALLOWED_HOSTS: &[&str] = &[
    "static.f-list.net",
    "freeimage.host",
    "iili.io",
    "redgifs.com",
    "e621.net",
    "imgchest.com",
    "toyhou.se",
    "catbox.moe",
    "b-cdn.net",
];

/// Diagnostic status for a single candidate key=value pair encountered during FPM parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FpmCandidateDiagnostic {
    pub format: u32,
    pub key: String,
    pub raw_value: String,
    pub accepted: bool,
    pub reason: String,
}

/// Named size preset stored in Feather's `feathersizes` FPM extension.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FpmSizePreset {
    pub name: String,
    pub height: String,
}

/// Resolved FPM metadata extracted from a character's profile description after the cascade (3.4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FpmMetadata {
    /// Resolved `https://...` custom portrait URL (`avatar`).
    pub avatar: Option<String>,
    /// Resolved character name color (`namecolor`).
    pub namecolor: Option<CharacterColor>,
    /// Resolved IANA timezone name (`timezone`, e.g. `America/New_York`).
    pub timezone: Option<String>,
    /// Feather Visualiser extension: custom `https://...` image URL for Height comparisons.
    pub feather_height_img: Option<String>,
    /// Feather Visualiser extension: custom `https://...` image URL for Penis comparisons.
    pub feather_penis_img: Option<String>,
    /// Feather Visualiser extension: custom `https://...` side-view image URL for Penis comparisons.
    pub feather_penis_side_img: Option<String>,
    /// Feather Visualiser extension: custom cumshot output volume (e.g. `300ml`, `2.5L`, `24gal`, `infinite`).
    pub feather_cum_vol: Option<String>,
    /// Feather Visualiser extension: custom foot length (e.g. `28cm`, `11.5in`, `0.3m`).
    pub feather_foot_len: Option<String>,
    /// Feather Visualiser extension: explicit RGB skin color for 3D models (`#rrggbb`).
    pub feather_skin_color: Option<[u8; 3]>,
    /// Feather Visualiser extension: explicit RGB nail color for 3D foot models (`#rrggbb`).
    pub feather_nail_color: Option<[u8; 3]>,
    /// Feather Visualiser extension: ordered list of named character heights (`feathersizes`).
    /// The first entry acts as the default height (`1.0x` scale).
    pub feather_sizes: Vec<FpmSizePreset>,
    /// Total valid/candidate FPM records examined.
    pub records_found: usize,
    /// Per-pair trace (accepted and rejected pairs) for Settings self-check diagnostics.
    pub diagnostics: Vec<FpmCandidateDiagnostic>,
}

/// Input fields for generating a conforming `[i=fpm1://...][/i]` record.
#[derive(Debug, Clone, PartialEq)]
pub struct FpmGeneratorInput {
    pub avatar_url: String,
    pub namecolor: Option<CharacterColor>,
    pub include_timezone: bool,
    pub timezone: String,
    pub feather_height_img: String,
    pub feather_penis_img: String,
    pub feather_penis_side_img: String,
    pub feather_cum_vol: String,
    pub feather_foot_len: String,
    pub include_skin_color: bool,
    pub feather_skin_color: [u8; 3],
    pub include_nail_color: bool,
    pub feather_nail_color: [u8; 3],
    pub feather_sizes: Vec<FpmSizePreset>,
}

impl Default for FpmGeneratorInput {
    fn default() -> Self {
        Self {
            avatar_url: String::new(),
            namecolor: None,
            include_timezone: false,
            timezone: String::new(),
            feather_height_img: String::new(),
            feather_penis_img: String::new(),
            feather_penis_side_img: String::new(),
            feather_cum_vol: String::new(),
            feather_foot_len: String::new(),
            include_skin_color: false,
            feather_skin_color: [194, 133, 103],
            include_nail_color: false,
            feather_nail_color: [216, 72, 104],
            feather_sizes: Vec::new(),
        }
    }
}

fn is_fpm_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0B' | '\x0C' | '\r' | ' ')
}

fn trim_fpm_ws(s: &str) -> &str {
    s.trim_matches(is_fpm_ws)
}

fn is_valid_fpm_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// Decode ONLY the 4 FPM reserved escapes (`%25`, `%3B`, `%5D`, `%5B`, case-insensitive, single pass).
/// Every other `%` sequence (like `%20`) passes through untouched (Section 3.3).
pub fn decode_fpm_value(raw: &str) -> String {
    if !raw.contains('%') {
        return raw.to_string();
    }
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let b1 = bytes[i + 1].to_ascii_uppercase();
            let b2 = bytes[i + 2].to_ascii_uppercase();
            let decoded = match (b1, b2) {
                (b'2', b'5') => Some('%'),
                (b'3', b'B') => Some(';'),
                (b'5', b'D') => Some(']'),
                (b'5', b'B') => Some('['),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                i += 3;
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Encode a value per Section 3.3: escape `;`, `]`, `[`, and conditional `%` when followed by
/// `25`, `3B`, `5D`, or `5B` (any case).
pub fn encode_fpm_value(val: &str) -> String {
    let bytes = val.as_bytes();
    let mut out = String::with_capacity(val.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b';' => {
                out.push_str("%3B");
                i += 1;
            }
            b']' => {
                out.push_str("%5D");
                i += 1;
            }
            b'[' => {
                out.push_str("%5B");
                i += 1;
            }
            b'%' => {
                let needs_escape = i + 2 < bytes.len()
                    && matches!(
                        (
                            bytes[i + 1].to_ascii_uppercase(),
                            bytes[i + 2].to_ascii_uppercase()
                        ),
                        (b'2', b'5') | (b'3', b'B') | (b'5', b'D') | (b'5', b'B')
                    );
                if needs_escape {
                    out.push_str("%25");
                } else {
                    out.push('%');
                }
                i += 1;
            }
            _ => {
                let ch = val[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

/// Validate a schemeless FPM URL value per Section 3.5 & 4.4, returning `Ok("https://...")`
/// or `Err(reason)`.
pub fn validate_fpm_url_value(decoded: &str) -> Result<String, String> {
    if decoded.chars().count() > FPM_MAX_URL_CHARS {
        return Err(format!("Exceeds {FPM_MAX_URL_CHARS} characters"));
    }
    if decoded.chars().any(is_fpm_ws) || decoded.contains('\\') {
        return Err("Contains whitespace or backslash".into());
    }
    let Some(slash_idx) = decoded.find('/') else {
        return Err("Must contain a '/' path separator (schemeless URL)".into());
    };
    let host_part = &decoded[..slash_idx];
    if host_part.is_empty() {
        return Err("Empty host before '/'".into());
    }
    if host_part.contains(':') || host_part.contains('@') || host_part.contains('%') {
        return Err("Host cannot contain ':', '@', or '%'".into());
    }

    let full_url = format!("https://{decoded}");
    let parsed = url::Url::parse(&full_url).map_err(|_| "Invalid URL syntax".to_string())?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Must be a plain HTTPS URL without userinfo".into());
    }
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return Err("Missing hostname".into());
    };
    let host_allowed = FPM_ALLOWED_HOSTS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")));
    if !host_allowed {
        return Err(format!("Host '{host}' is not on Feather's allowlist"));
    }
    Ok(parsed.to_string())
}

/// Validate a Feather custom volume value (`feathercumvol`), such as `300ml`, `2.5L`,
/// `24gal`, `3tsp`, `2cups`, `1.5barrels`, `4pools`, `0`, or `infinite`.
pub fn validate_fpm_volume_value(decoded: &str) -> Result<String, String> {
    let trimmed = decoded.trim();
    if trimmed.is_empty() || trimmed.len() > 48 {
        return Err("Volume must be 1–48 characters (e.g. 300ml, 2.5L, 24gal, infinite)".into());
    }
    let low = trimmed.to_ascii_lowercase();
    if matches!(low.as_str(), "inf" | "infinite" | "infinity" | "∞") {
        return Ok("infinite".into());
    }
    if matches!(low.as_str(), "0" | "none" | "nothing") {
        return Ok("0ml".into());
    }
    // Split leading positive decimal number and trailing unit token.
    let bytes = low.as_bytes();
    let mut i = 0usize;
    let mut seen_dot = false;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            i += 1;
        } else if bytes[i] == b'.' && !seen_dot {
            seen_dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if i == 0 {
        return Err("Expected a number + unit (e.g. 300ml, 2L, 24gal) or 'infinite'".into());
    }
    let num: f64 = low[..i]
        .parse()
        .map_err(|_| "Invalid numeric volume".to_string())?;
    if !num.is_finite() || num < 0.0 {
        return Err("Volume must be non-negative".into());
    }
    let unit = low[i..].trim();
    let canonical_unit = match unit {
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" | "cc" => "ml",
        "l" | "liter" | "liters" | "litre" | "litres" => "L",
        "tsp" | "teaspoon" | "teaspoons" => "tsp",
        "tbsp" | "tablespoon" | "tablespoons" => "tbsp",
        "oz" | "floz" | "fl oz" => "floz",
        "cup" | "cups" => "cups",
        "pt" | "pint" | "pints" => "pt",
        "qt" | "quart" | "quarts" => "qt",
        "gal" | "gallon" | "gallons" | "jug" | "jugs" | "milkjug" | "milkjugs" => "gal",
        "barrel" | "barrels" | "bbl" => "barrels",
        "pool" | "pools" | "olympicpool" | "olympicpools" => "pools",
        "lake" | "lakes" => "lakes",
        "ocean" | "oceans" => "oceans",
        "" => return Err("Missing volume unit (e.g. ml, L, tsp, cups, gal, barrels, pools)".into()),
        _ => return Err(format!("Unsupported volume unit '{unit}'")),
    };
    Ok(format!("{}{canonical_unit}", &low[..i]))
}

/// Validate a Feather length value (`featherfootlen`), supporting inches (`in`, `"`),
/// centimeters (`cm`), millimeters (`mm`), meters (`m`), or feet (`ft`).
/// Returns `(canonical_string, length_in_cm)`.
pub fn validate_fpm_length_value(decoded: &str) -> Result<(String, f64), String> {
    let trimmed = decoded.trim();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err("Expected a length + unit (e.g. 28cm, 11.5in, 0.3m)".into());
    }
    let normalized = trimmed.replace(',', ".");
    let low = normalized.to_ascii_lowercase();
    let bytes = low.as_bytes();
    let mut i = 0usize;
    let mut seen_dot = false;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            i += 1;
        } else if bytes[i] == b'.' && !seen_dot {
            seen_dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if i == 0 {
        return Err("Expected a positive number + unit (e.g. 28cm, 11.5in, 0.3m)".into());
    }
    let num_str = &low[..i];
    let num: f64 = num_str
        .parse()
        .map_err(|_| "Invalid numeric length".to_string())?;
    if !num.is_finite() || num <= 0.0 {
        return Err("Length must be greater than zero".into());
    }
    let unit = low[i..].trim();
    let (canonical_unit, factor_cm) = match unit {
        "in" | "inch" | "inches" | "\"" | "″" => ("in", 2.54),
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => ("cm", 1.0),
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => ("mm", 0.1),
        "m" | "meter" | "meters" | "metre" | "metres" => ("m", 100.0),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => ("km", 100_000.0),
        "ft" | "foot" | "feet" | "'" | "′" => ("ft", 30.48),
        "" => return Err("Missing length unit (use in, cm, m, ft, or km — e.g. 11.5in, 28cm, 0.3m)".into()),
        _ => return Err(format!("Unsupported length unit '{unit}' (use in, cm, m, ft, or km)")),
    };
    let cm = num * factor_cm;
    if !cm.is_finite() || cm < 0.5 || cm > 1_000_000.0 {
        return Err("Length is out of supported range (0.5 cm – 10 km)".into());
    }
    Ok((format!("{num_str}{canonical_unit}"), cm))
}

/// Parse a validated FPM length string (`28cm`, `11.5in`, `0.3m`, `5'10"`, etc.) into centimeters.
pub fn parse_fpm_length_cm(val: &str) -> Option<f64> {
    validate_fpm_size_height_value(val).ok().map(|(_, cm)| cm)
}

/// Validate a height string for `feathersizes`, supporting both compound feet+inches
/// (`5'10"`, `5'10`, `6'2.5"`) and all standard `validate_fpm_length_value` units
/// (`cm`, `mm`, `m`, `km`, `in`, `ft`).
pub fn validate_fpm_size_height_value(decoded: &str) -> Result<(String, f64), String> {
    let trimmed = decoded.trim();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err("Expected a height + unit (e.g. 170cm, 5'10\", 10m, 50ft)".into());
    }
    // Check compound feet + inches (e.g. 5'10" or 5'10 or 5′10″).
    if let Some((ft_raw, in_raw)) = trimmed.split_once('\'').or_else(|| trimmed.split_once('′')) {
        let in_clean = in_raw
            .trim()
            .trim_end_matches(['"', '″'])
            .trim();
        if !in_clean.is_empty() {
            let ft: f64 = ft_raw
                .trim()
                .replace(',', ".")
                .parse()
                .map_err(|_| "Invalid feet value (e.g. 5'10\")".to_string())?;
            let inches: f64 = in_clean
                .replace(',', ".")
                .parse()
                .map_err(|_| "Invalid inches value (e.g. 5'10\")".to_string())?;
            if !ft.is_finite() || !inches.is_finite() || ft < 0.0 || inches < 0.0 || inches >= 12.0
            {
                return Err("Feet must be ≥ 0 and inches must be between 0 and 12".into());
            }
            let cm = (ft * 12.0 + inches) * 2.54;
            if cm < 0.5 || cm > 1_000_000.0 {
                return Err("Height is out of supported range (0.5 cm – 10 km)".into());
            }
            return Ok((format!("{}'{}\"", ft_raw.trim(), in_clean), cm));
        }
    }
    validate_fpm_length_value(trimmed)
}

/// Validate a single named size preset (`name` + `height`).
pub fn validate_fpm_size_preset(name: &str, height: &str) -> Result<(FpmSizePreset, f64), String> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err("Size name cannot be empty".into());
    }
    if clean_name.chars().count() > 48 {
        return Err("Size name must be at most 48 characters".into());
    }
    if clean_name.contains('|') {
        return Err("Size name cannot contain '|'".into());
    }
    let (norm_height, cm) = validate_fpm_size_height_value(height)?;
    Ok((
        FpmSizePreset {
            name: clean_name.to_string(),
            height: norm_height,
        },
        cm,
    ))
}

/// Parse and validate `feathersizes=<name>:<height>|<name>:<height>...`.
pub fn validate_fpm_sizes_value(decoded: &str) -> Result<Vec<FpmSizePreset>, String> {
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        return Err("Size list is empty".into());
    }
    let mut out = Vec::new();
    for raw_entry in trimmed.split('|') {
        let entry = raw_entry.trim();
        if entry.is_empty() {
            continue;
        }
        let Some((name, height)) = entry.rsplit_once(':') else {
            return Err(format!(
                "Invalid size entry '{entry}' (expected Name:Height, e.g. Normal size:170cm)"
            ));
        };
        let (preset, _) = validate_fpm_size_preset(name, height)?;
        out.push(preset);
    }
    if out.is_empty() {
        return Err("Size list must contain at least one valid Name:Height entry".into());
    }
    Ok(out)
}

/// Format a list of `FpmSizePreset` entries for the `feathersizes` FPM value.
pub fn format_fpm_sizes_value(sizes: &[FpmSizePreset]) -> Result<String, String> {
    let mut parts = Vec::with_capacity(sizes.len());
    for (idx, preset) in sizes.iter().enumerate() {
        if preset.name.trim().is_empty() && preset.height.trim().is_empty() {
            continue;
        }
        let (norm, _) = validate_fpm_size_preset(&preset.name, &preset.height)
            .map_err(|e| format!("Size #{}: {e}", idx + 1))?;
        parts.push(format!("{}:{}", norm.name, norm.height));
    }
    Ok(parts.join("|"))
}

/// Format an RGB color as canonical 6-digit lowercase hex (`#rrggbb`).
pub fn format_fpm_rgb(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Validate an RGB color value for Feather FPM color keys (`featherskincolor`, `feathernailcolor`).
/// Accepts `#rrggbb`, `rrggbb`, `#rgb`, `rgb`, `r,g,b`, or `rgb(r,g,b)`.
pub fn validate_fpm_rgb_value(decoded: &str) -> Result<[u8; 3], String> {
    let trimmed = decoded.trim();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err("Expected an RGB color like #e7b090 or 231,176,144".into());
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgb(")
        .or_else(|| trimmed.strip_prefix("RGB("))
        .and_then(|s| s.strip_suffix(')'))
    {
        return parse_rgb_csv(inner);
    }
    if trimmed.contains(',') {
        return parse_rgb_csv(trimmed);
    }
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|_| "Invalid hex RGB color (expected #rrggbb)".to_string())?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|_| "Invalid hex RGB color (expected #rrggbb)".to_string())?;
            let b = u8::from_str_radix(&hex[4..6], 16)
                .map_err(|_| "Invalid hex RGB color (expected #rrggbb)".to_string())?;
            Ok([r, g, b])
        }
        3 => {
            let expand = |s: &str| -> Result<u8, String> {
                let v = u8::from_str_radix(s, 16)
                    .map_err(|_| "Invalid hex RGB color (expected #rrggbb)".to_string())?;
                Ok((v << 4) | v)
            };
            Ok([expand(&hex[0..1])?, expand(&hex[1..2])?, expand(&hex[2..3])?])
        }
        _ => Err("Expected hex #rrggbb (e.g. #e7b090) or r,g,b (0–255)".into()),
    }
}

fn parse_rgb_csv(s: &str) -> Result<[u8; 3], String> {
    let parts: Vec<&str> = s.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return Err("Expected 3 comma-separated RGB channels (0–255)".into());
    }
    let parse_ch = |p: &str| -> Result<u8, String> {
        p.parse::<u8>()
            .map_err(|_| format!("Invalid RGB channel '{p}' (must be 0–255)"))
    };
    Ok([parse_ch(parts[0])?, parse_ch(parts[1])?, parse_ch(parts[2])?])
}

/// Basic syntactic validation of an IANA timezone name (e.g. `America/New_York`, `UTC`, `Etc/GMT+5`).
pub fn is_valid_iana_timezone(tz: &str) -> bool {
    if tz.is_empty() || tz.len() > 64 {
        return false;
    }
    if tz == "UTC" || tz == "GMT" {
        return true;
    }
    let parts: Vec<&str> = tz.split('/').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return false;
    }
    parts.iter().all(|seg| {
        !seg.is_empty()
            && seg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+'))
    })
}

/// Parse all FPM records in a character's profile description in a single linear left-to-right pass
/// (Sections 3.1–3.4 & 4.2).
pub fn parse_fpm_metadata(description: &str) -> FpmMetadata {
    let mut meta = FpmMetadata::default();
    let bytes = description.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;

    while pos < len && meta.records_found < FPM_MAX_RECORDS {
        // Linearly scan for case-insensitive "[i=fpm"
        let Some(rel) = find_fpm_opener(&bytes[pos..]) else {
            break;
        };
        let opener_start = pos + rel;
        let fmt_start = opener_start + 6; // after "[i=fpm"

        // Parse format number: [1-9][0-9]* followed immediately by "://"
        let mut i = fmt_start;
        if i >= len || !matches!(bytes[i], b'1'..=b'9') {
            pos = fmt_start;
            continue;
        }
        while i < len && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let fmt_str = &description[fmt_start..i];
        if i + 3 > len || &bytes[i..i + 3] != b"://" {
            pos = i;
            continue;
        }
        let payload_start = i + 3;

        // Scan up to FPM_MAX_PAYLOAD_CHARS + 1 code points for terminating ']' (linear, no backtracking)
        let mut char_count = 0usize;
        let mut payload_end: Option<usize> = None;
        let mut over_cap = false;
        let mut scan_idx = payload_start;
        for (off, ch) in description[payload_start..].char_indices() {
            if ch == ']' {
                payload_end = Some(payload_start + off);
                break;
            }
            char_count += 1;
            scan_idx = payload_start + off + ch.len_utf8();
            if char_count > FPM_MAX_PAYLOAD_CHARS {
                over_cap = true;
                break;
            }
        }

        let Some(end_idx) = payload_end else {
            // No closing ']' within cap — advance past examined prefix and count as candidate
            meta.records_found += 1;
            if over_cap {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format: fmt_str.parse().unwrap_or(0),
                    key: "<record>".into(),
                    raw_value: String::new(),
                    accepted: false,
                    reason: format!("Payload exceeds {FPM_MAX_PAYLOAD_CHARS} characters"),
                });
            }
            pos = scan_idx.max(payload_start);
            continue;
        };

        meta.records_found += 1;
        pos = end_idx + 1;

        let Ok(format_num) = fmt_str.parse::<u32>() else {
            continue;
        };
        if format_num != 1 {
            meta.diagnostics.push(FpmCandidateDiagnostic {
                format: format_num,
                key: "<record>".into(),
                raw_value: String::new(),
                accepted: false,
                reason: format!("Unsupported FPM format {format_num} (skipped whole)"),
            });
            continue;
        }

        let payload = &description[payload_start..end_idx];
        for raw_pair in payload.split(';') {
            let Some(eq_idx) = raw_pair.find('=') else {
                continue;
            };
            let key = trim_fpm_ws(&raw_pair[..eq_idx]);
            if !is_valid_fpm_key(key) {
                continue;
            }
            let val_trimmed = trim_fpm_ws(&raw_pair[eq_idx + 1..]);
            if val_trimmed.is_empty() {
                continue;
            }
            let decoded = decode_fpm_value(val_trimmed);
            apply_fpm_pair(&mut meta, format_num, key, &decoded);
        }
    }

    meta
}

fn find_fpm_opener(haystack: &[u8]) -> Option<usize> {
    if haystack.len() < 6 {
        return None;
    }
    for i in 0..=haystack.len() - 6 {
        if haystack[i] == b'['
            && haystack[i + 1].eq_ignore_ascii_case(&b'i')
            && haystack[i + 2] == b'='
            && haystack[i + 3].eq_ignore_ascii_case(&b'f')
            && haystack[i + 4].eq_ignore_ascii_case(&b'p')
            && haystack[i + 5].eq_ignore_ascii_case(&b'm')
        {
            return Some(i);
        }
    }
    None
}

fn apply_fpm_pair(meta: &mut FpmMetadata, format: u32, key: &str, decoded: &str) {
    match key {
        "avatar" => match validate_fpm_url_value(decoded) {
            Ok(url) => {
                meta.avatar = Some(url.clone());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: url,
                    accepted: true,
                    reason: "Accepted custom portrait".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "namecolor" => {
            if let Some(col) = CharacterColor::from_str_opt(decoded) {
                meta.namecolor = Some(col);
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: col.as_str().to_string(),
                    accepted: true,
                    reason: "Accepted name color".into(),
                });
            } else {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason: "Not one of the 12 registered FPM color names".into(),
                });
            }
        }
        "timezone" => {
            if is_valid_iana_timezone(decoded) {
                meta.timezone = Some(decoded.to_string());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: true,
                    reason: "Accepted IANA timezone".into(),
                });
            } else {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason: "Invalid IANA timezone format (e.g. America/New_York)".into(),
                });
            }
        }
        "featherheightimg" => match validate_fpm_url_value(decoded) {
            Ok(url) => {
                meta.feather_height_img = Some(url.clone());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: url,
                    accepted: true,
                    reason: "Accepted Feather Height Visualiser image".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "featherpenisimg" => match validate_fpm_url_value(decoded) {
            Ok(url) => {
                meta.feather_penis_img = Some(url.clone());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: url,
                    accepted: true,
                    reason: "Accepted Feather Penis Visualiser image".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "featherpenissideimg" => match validate_fpm_url_value(decoded) {
            Ok(url) => {
                meta.feather_penis_side_img = Some(url.clone());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: url,
                    accepted: true,
                    reason: "Accepted Feather Penis Side-View Visualiser image".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "feathercumvol" => match validate_fpm_volume_value(decoded) {
            Ok(vol) => {
                meta.feather_cum_vol = Some(vol.clone());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: vol,
                    accepted: true,
                    reason: "Accepted Feather custom cumshot volume".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "featherfootlen" => match validate_fpm_length_value(decoded) {
            Ok((norm, _)) => {
                meta.feather_foot_len = Some(norm.clone());
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: norm,
                    accepted: true,
                    reason: "Accepted Feather 3D foot length".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "featherskincolor" | "feathernailcolor" => match validate_fpm_rgb_value(decoded) {
            Ok(rgb) => {
                let is_skin = key == "featherskincolor";
                if is_skin {
                    meta.feather_skin_color = Some(rgb);
                } else {
                    meta.feather_nail_color = Some(rgb);
                }
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: format_fpm_rgb(rgb),
                    accepted: true,
                    reason: if is_skin {
                        "Accepted Feather 3D model skin color".into()
                    } else {
                        "Accepted Feather 3D foot nail color".into()
                    },
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        "feathersizes" => match validate_fpm_sizes_value(decoded) {
            Ok(sizes) => {
                let summary = sizes
                    .iter()
                    .map(|s| format!("{}: {}", s.name, s.height))
                    .collect::<Vec<_>>()
                    .join(", ");
                meta.feather_sizes = sizes;
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: summary,
                    accepted: true,
                    reason: "Accepted Feather named character sizes".into(),
                });
            }
            Err(reason) => {
                meta.diagnostics.push(FpmCandidateDiagnostic {
                    format,
                    key: key.to_string(),
                    raw_value: decoded.to_string(),
                    accepted: false,
                    reason,
                });
            }
        },
        _ => {
            meta.diagnostics.push(FpmCandidateDiagnostic {
                format,
                key: key.to_string(),
                raw_value: decoded.to_string(),
                accepted: false,
                reason: "Unknown key (ignored)".into(),
            });
        }
    }
}

/// Validate a user-entered image address using the same normalization as the generator.
pub fn validate_fpm_image_input(raw: &str) -> Result<String, String> {
    validate_fpm_url_value(strip_scheme(raw))
}

fn strip_scheme(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("HTTPS://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else {
        trimmed
    }
}

/// Generate a conforming `[i=fpm1://...][/i]` record from the user's inputs.
/// Returns `Ok(bbcode)` or `Err(validation_message)` if no fields are filled or payload exceeds cap.
pub fn generate_fpm1_record(input: &FpmGeneratorInput) -> Result<String, String> {
    let mut pairs: Vec<String> = Vec::new();

    let av = strip_scheme(&input.avatar_url);
    if !av.is_empty() {
        validate_fpm_url_value(av).map_err(|e| format!("Portrait URL: {e}"))?;
        pairs.push(format!("avatar={}", encode_fpm_value(av)));
    }

    if let Some(col) = input.namecolor {
        pairs.push(format!("namecolor={}", col.as_str()));
    }

    if input.include_timezone {
        let tz = input.timezone.trim();
        if !tz.is_empty() {
            if !is_valid_iana_timezone(tz) {
                return Err("Timezone must be a valid IANA name (e.g. America/New_York).".into());
            }
            pairs.push(format!("timezone={}", encode_fpm_value(tz)));
        }
    }

    let hi = strip_scheme(&input.feather_height_img);
    if !hi.is_empty() {
        validate_fpm_url_value(hi).map_err(|e| format!("Height Visualiser URL: {e}"))?;
        pairs.push(format!("featherheightimg={}", encode_fpm_value(hi)));
    }

    let pi = strip_scheme(&input.feather_penis_img);
    if !pi.is_empty() {
        validate_fpm_url_value(pi).map_err(|e| format!("Penis Visualiser URL: {e}"))?;
        pairs.push(format!("featherpenisimg={}", encode_fpm_value(pi)));
    }

    let psi = strip_scheme(&input.feather_penis_side_img);
    if !psi.is_empty() {
        validate_fpm_url_value(psi).map_err(|e| format!("Penis Side-View URL: {e}"))?;
        pairs.push(format!("featherpenissideimg={}", encode_fpm_value(psi)));
    }

    let cv = input.feather_cum_vol.trim();
    if !cv.is_empty() {
        let norm = validate_fpm_volume_value(cv).map_err(|e| format!("Cum Output Volume: {e}"))?;
        pairs.push(format!("feathercumvol={}", encode_fpm_value(&norm)));
    }

    let fl = input.feather_foot_len.trim();
    if !fl.is_empty() {
        let (norm, _) = validate_fpm_length_value(fl).map_err(|e| format!("Foot Length: {e}"))?;
        pairs.push(format!("featherfootlen={}", encode_fpm_value(&norm)));
    }

    if input.include_skin_color {
        pairs.push(format!(
            "featherskincolor={}",
            format_fpm_rgb(input.feather_skin_color)
        ));
    }

    if input.include_nail_color {
        pairs.push(format!(
            "feathernailcolor={}",
            format_fpm_rgb(input.feather_nail_color)
        ));
    }

    if !input.feather_sizes.is_empty() {
        let encoded_sizes = format_fpm_sizes_value(&input.feather_sizes)?;
        if !encoded_sizes.is_empty() {
            pairs.push(format!("feathersizes={}", encode_fpm_value(&encoded_sizes)));
        }
    }

    if pairs.is_empty() {
        return Err("Fill in at least one field to generate FPM BBCode.".into());
    }

    let payload = pairs.join(";");
    if payload.chars().count() > FPM_MAX_PAYLOAD_CHARS {
        return Err(format!(
            "Generated payload exceeds {FPM_MAX_PAYLOAD_CHARS} characters."
        ));
    }

    Ok(format!("[i=fpm1://{payload}][/i]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spec_examples_and_feather_extensions() {
        let desc = "Hello!\n[i=fpm1://avatar=static.f-list.net/images/charimage/44262665.png;namecolor=cyan;timezone=America/New_York;featherheightimg=iili.io/height.png;featherpenisimg=jahi.b-cdn.net/pic.png;featherpenissideimg=jahi.b-cdn.net/side.png;feathercumvol=2.5L;featherfootlen=11.5in;featherskincolor=#e7b090;feathernailcolor=216,72,104][/i]";
        let m = parse_fpm_metadata(desc);
        assert_eq!(
            m.avatar.as_deref(),
            Some("https://static.f-list.net/images/charimage/44262665.png")
        );
        assert_eq!(m.namecolor, Some(CharacterColor::Cyan));
        assert_eq!(m.timezone.as_deref(), Some("America/New_York"));
        assert_eq!(
            m.feather_height_img.as_deref(),
            Some("https://iili.io/height.png")
        );
        assert_eq!(
            m.feather_penis_img.as_deref(),
            Some("https://jahi.b-cdn.net/pic.png")
        );
        assert_eq!(
            m.feather_penis_side_img.as_deref(),
            Some("https://jahi.b-cdn.net/side.png")
        );
        assert_eq!(m.feather_cum_vol.as_deref(), Some("2.5L"));
        assert_eq!(m.feather_foot_len.as_deref(), Some("11.5in"));
        assert!((parse_fpm_length_cm("11.5in").unwrap() - 29.21).abs() < 0.01);
        assert!((parse_fpm_length_cm("0.35 m").unwrap() - 35.0).abs() < 0.01);
        assert!((parse_fpm_length_cm("28cm").unwrap() - 28.0).abs() < 0.01);
        assert_eq!(m.feather_skin_color, Some([0xe7, 0xb0, 0x90]));
        assert_eq!(m.feather_nail_color, Some([216, 72, 104]));
    }

    #[test]
    fn escaping_roundtrip_preserves_percent20_and_decodes_four_reserved() {
        let orig = "iili.io/weird;path%20name[1].png?size=full&x=%3B";
        let enc = encode_fpm_value(orig);
        assert_eq!(enc, "iili.io/weird%3Bpath%20name%5B1%5D.png?size=full&x=%253B");
        assert_eq!(decode_fpm_value(&enc), orig);
    }

    #[test]
    fn cascade_fallback_chain_and_security_rejections() {
        // Fallback chain: red accepted, hue(345) rejected -> red survives
        // Avatar chain: imgchest accepted, evil.example rejected -> imgchest survives
        // Userinfo spoofing attack rejected
        let desc = concat!(
            "[i=fpm1://namecolor=red;namecolor=hue(345);",
            "avatar=imgchest.com/abc/fallback.png;",
            "avatar=static.f-list.net@evil.example/x.png;",
            "avatar=evil.example/preferred.png][/i]",
            "[i=fpm2://namecolor=blue][/i]",
            "[i=fpm://namecolor=green][/i]"
        );
        let m = parse_fpm_metadata(desc);
        assert_eq!(m.namecolor, Some(CharacterColor::Red));
        assert_eq!(
            m.avatar.as_deref(),
            Some("https://imgchest.com/abc/fallback.png")
        );
    }

    #[test]
    fn generator_roundtrips_cleanly() {
        let bbcode = generate_fpm1_record(&FpmGeneratorInput {
            avatar_url: "https://static.f-list.net/images/charimage/123.png".into(),
            namecolor: Some(CharacterColor::Purple),
            include_timezone: true,
            timezone: "Europe/Berlin".into(),
            feather_height_img: "https://iili.io/tall.png".into(),
            feather_penis_img: "https://iili.io/ref.png".into(),
            feather_penis_side_img: "https://iili.io/side.png".into(),
            feather_cum_vol: "2.5L".into(),
            feather_foot_len: "10.5\"".into(),
            include_skin_color: true,
            feather_skin_color: [164, 100, 75],
            include_nail_color: true,
            feather_nail_color: [30, 30, 35],
            feather_sizes: vec![
                FpmSizePreset {
                    name: "Normal size".into(),
                    height: "5'10\"".into(),
                },
                FpmSizePreset {
                    name: "Giant Size".into(),
                    height: "10m".into(),
                },
                FpmSizePreset {
                    name: "Even bigger giant size".into(),
                    height: "1km".into(),
                },
            ],
        })
        .unwrap();
        assert!(bbcode.starts_with("[i=fpm1://"));
        assert!(bbcode.ends_with("][/i]"));
        let parsed = parse_fpm_metadata(&bbcode);
        assert_eq!(
            parsed.avatar.as_deref(),
            Some("https://static.f-list.net/images/charimage/123.png")
        );
        assert_eq!(parsed.namecolor, Some(CharacterColor::Purple));
        assert_eq!(parsed.timezone.as_deref(), Some("Europe/Berlin"));
        assert_eq!(
            parsed.feather_height_img.as_deref(),
            Some("https://iili.io/tall.png")
        );
        assert_eq!(
            parsed.feather_penis_img.as_deref(),
            Some("https://iili.io/ref.png")
        );
        assert_eq!(
            parsed.feather_penis_side_img.as_deref(),
            Some("https://iili.io/side.png")
        );
        assert_eq!(parsed.feather_cum_vol.as_deref(), Some("2.5L"));
        assert_eq!(parsed.feather_foot_len.as_deref(), Some("10.5in"));
        assert_eq!(parsed.feather_skin_color, Some([164, 100, 75]));
        assert_eq!(parsed.feather_nail_color, Some([30, 30, 35]));
        assert_eq!(parsed.feather_sizes.len(), 3);
        assert_eq!(parsed.feather_sizes[0].name, "Normal size");
        assert_eq!(parsed.feather_sizes[0].height, "5'10\"");
        assert!((parse_fpm_length_cm(&parsed.feather_sizes[0].height).unwrap() - 177.8).abs() < 0.01);
        assert_eq!(parsed.feather_sizes[1].name, "Giant Size");
        assert!((parse_fpm_length_cm(&parsed.feather_sizes[1].height).unwrap() - 1000.0).abs() < 0.01);
        assert_eq!(parsed.feather_sizes[2].name, "Even bigger giant size");
        assert!((parse_fpm_length_cm(&parsed.feather_sizes[2].height).unwrap() - 100_000.0).abs() < 0.01);
    }
}
