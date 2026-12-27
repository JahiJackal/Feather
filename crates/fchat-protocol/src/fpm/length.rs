/// Bounds shared by profile metadata and the visualiser, in centimetres.
pub const MIN_LENGTH_CM: f64 = 0.001; // 0.01 mm
pub const MAX_LENGTH_CM: f64 = 15_000_000_000.0; // 150,000 km

/// Validate a Feather length value (`featherfootlen`), supporting inches (`in`, `"`),
/// centimeters (`cm`), millimeters (`mm`), meters (`m`), kilometers (`km`), or feet (`ft`).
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
        "" => {
            return Err(
                "Missing length unit (use mm, cm, m, km, in, or ft — e.g. 11.5in, 28cm, 0.3m)"
                    .into(),
            )
        }
        _ => {
            return Err(format!(
                "Unsupported length unit '{unit}' (use mm, cm, m, km, in, or ft)"
            ))
        }
    };
    let cm = num * factor_cm;
    if !(MIN_LENGTH_CM..=MAX_LENGTH_CM).contains(&cm) {
        return Err("Length is out of supported range (0.01 mm – 150,000 km)".into());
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
        let in_clean = in_raw.trim().trim_end_matches(['"', '″']).trim();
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
            if !(MIN_LENGTH_CM..=MAX_LENGTH_CM).contains(&cm) {
                return Err("Height is out of supported range (0.01 mm – 150,000 km)".into());
            }
            return Ok((format!("{}'{}\"", ft_raw.trim(), in_clean), cm));
        }
    }
    validate_fpm_length_value(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_sizes_accept_the_full_visualiser_range() {
        assert_eq!(parse_fpm_length_cm("0.01mm"), Some(MIN_LENGTH_CM));
        assert_eq!(parse_fpm_length_cm("150000km"), Some(MAX_LENGTH_CM));
        assert_eq!(parse_fpm_length_cm("0.009mm"), None);
        assert_eq!(parse_fpm_length_cm("150001km"), None);
    }
}
