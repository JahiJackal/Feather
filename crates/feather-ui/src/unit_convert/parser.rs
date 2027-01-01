use regex::Regex;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementMatch {
    pub byte_start: usize,
    pub byte_end: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub original: String,
    pub converted: String,
    /// Exact length in centimeters (Some for length measurements, None for weights).
    pub length_cm: Option<f64>,
}

fn fmt_trimmed(val: f64, decimals: usize) -> String {
    let s = format!("{val:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn format_inches_to_metric(total_inches: f64) -> String {
    let cm = total_inches * 2.54;
    if cm < 1.0 {
        let mm = cm * 10.0;
        format!("{} mm ({} cm)", fmt_trimmed(mm, 3), fmt_trimmed(cm, 4))
    } else if cm >= 100.0 {
        let m = cm / 100.0;
        format!("{} cm ({:.2} m)", fmt_trimmed(cm, 1), m)
    } else {
        format!("{} cm", fmt_trimmed(cm, 1))
    }
}

fn format_cm_to_imperial(cm: f64) -> String {
    if cm < 1.0 || cm >= 100_000.0 {
        return crate::visualiser::stage::format_short_imperial(cm);
    }
    let total_in = cm / 2.54;
    if total_in >= 12.0 {
        let mut feet = (total_in / 12.0).floor() as u64;
        let mut rem_in = total_in - (feet as f64) * 12.0;
        // Avoid displaying 5'12.0" due to rounding
        if (rem_in * 10.0).round() >= 120.0 {
            feet += 1;
            rem_in = 0.0;
        }
        format!(
            "{feet}'{}\" ({} in)",
            fmt_trimmed(rem_in, 1),
            fmt_trimmed(total_in, 1)
        )
    } else if total_in < 1.0 {
        format!(
            "{}\" ({} in)",
            fmt_trimmed(total_in, 2),
            fmt_trimmed(total_in, 2)
        )
    } else {
        format!(
            "{}\" ({} in)",
            fmt_trimmed(total_in, 1),
            fmt_trimmed(total_in, 1)
        )
    }
}

struct UnitRegexes {
    /// Compound feet + inches with quote marks: 1'6", 5' 10", 5'10, 5’10.5”, 5′10″, 5'10''
    ft_in_sym: Regex,
    /// Compound feet + inches with words: 1 foot 6 inches, 5 ft 10 in, 5 feet, 10 inches, 5 feet and 10 inches
    ft_in_words: Regex,
    /// Standalone feet: 6 feet, 1 foot, 5.5 ft, 6ft, 6 ft.
    feet_only: Regex,
    /// Standalone inches with quote marks: 8", 8.5”, 8.5″, 8''
    in_sym: Regex,
    /// Standalone inches with words: 8 inches, 1 inch, 8.5 in, 8in, 8 in.
    in_words: Regex,
    /// Compound meters + cm: 1m50cm, 1m 50cm, 1m50, 2 meters 10 cm
    m_cm: Regex,
    /// Standalone metric and astronomical lengths, including spelled-out units.
    metric: Regex,
    /// Pounds: 150 lbs, 150lb, 150 pounds, 1 pound
    lbs: Regex,
    /// Kilograms: 70 kg, 70kg, 70 kilograms, 70 kilos
    kg: Regex,
}

fn regexes() -> &'static UnitRegexes {
    static CELL: OnceLock<UnitRegexes> = OnceLock::new();
    CELL.get_or_init(|| UnitRegexes {
        ft_in_sym: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*['’′]\s*(\d+(?:\.\d+)?)\s*(?:["”″]|'')?"#,
        )
        .unwrap(),
        ft_in_words: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*(?:feet|foot|ft\.?)\s*(?:,?\s*(?:and\s+)?)?(\d+(?:\.\d+)?)\s*(?:inches|inch|in\.?|["”″]|'')(?:\b|[^\w]|$)"#,
        )
        .unwrap(),
        feet_only: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*(?:feet|foot|ft\.?)(?:\b|[^\w]|$)"#,
        )
        .unwrap(),
        in_sym: Regex::new(
            r#"(?:^|[^\w.'’′])(\d+(?:\.\d+)?)\s*(?:["”″]|'')"#,
        )
        .unwrap(),
        in_words: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*(inches|inch|in\.?)(?:\b|[^\w]|$)"#,
        )
        .unwrap(),
        m_cm: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+)\s*(?:meters|metres|meter|metre|m)\s*(\d+(?:\.\d+)?)\s*(?:centimeters|centimetres|centimeter|centimetre|cm\.?)?(?:\b|[^\w]|$)"#,
        )
        .unwrap(),
        metric: Regex::new(
            r#"(?i)(?:^|[^\w.])((?:\d+\.)?\d+|\.\d+)\s*(?:[mck]?m|(?:milli|centi|kilo)?met(?:er|re)s?|au|astronomical units?|[kmg]?ly|light[- ]years?)\b"#,
        )
        .unwrap(),
        lbs: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*(?:pounds|pound|lbs\.?|lb\.?)(?:\b|[^\w]|$)"#,
        )
        .unwrap(),
        kg: Regex::new(
            r#"(?i)(?:^|[^\w.])(\d+(?:\.\d+)?)\s*(?:kilograms|kilogram|kilos|kilo|kgs\.?|kg\.?)(?:\b|[^\w]|$)"#,
        )
        .unwrap(),
    })
}

fn trim_match_bounds(text: &str, m_start: usize, m_end: usize, num_start: usize) -> (usize, usize) {
    let start = num_start.max(m_start);
    let mut end = m_end;
    // Trim trailing non-unit boundary character captured by `(?:[^\w]|$)` (keep quote/inch marks and `.` only if part of unit)
    while end > start {
        let prev = text[start..end].chars().next_back().unwrap();
        if prev.is_alphanumeric() || matches!(prev, '"' | '”' | '″' | '\'' | '’' | '′') {
            break;
        }
        end -= prev.len_utf8();
    }
    (start, end)
}

fn overlaps(existing: &[(usize, usize, String, Option<f64>)], start: usize, end: usize) -> bool {
    existing.iter().any(|&(s, e, _, _)| start < e && end > s)
}

/// Find all non-overlapping Imperial and Metric measurements in `text` with their conversions.
pub fn find_measurements(text: &str) -> Vec<MeasurementMatch> {
    if !text.bytes().any(|b| b.is_ascii_digit()) {
        return Vec::new();
    }

    let rx = regexes();
    let mut raw: Vec<(usize, usize, String, Option<f64>)> = Vec::new();

    // 1. Compound feet + inches (quote syntax: 1'6", 5' 10", 5'10)
    for cap in rx.ft_in_sym.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_ft = cap.get(1).unwrap();
        let g_in = cap.get(2).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_ft.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let (Ok(ft), Ok(inc)) = (g_ft.as_str().parse::<f64>(), g_in.as_str().parse::<f64>()) {
            if ft >= 0.0 && ft <= 1000.0 && inc >= 0.0 && inc < 120.0 {
                let total_in = ft * 12.0 + inc;
                if total_in > 0.0 {
                    raw.push((
                        start,
                        end,
                        format_inches_to_metric(total_in),
                        Some(total_in * 2.54),
                    ));
                }
            }
        }
    }

    // 2. Compound feet + inches (word syntax: 1 foot 6 inches, 5 ft 10 in)
    for cap in rx.ft_in_words.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_ft = cap.get(1).unwrap();
        let g_in = cap.get(2).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_ft.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let (Ok(ft), Ok(inc)) = (g_ft.as_str().parse::<f64>(), g_in.as_str().parse::<f64>()) {
            if ft >= 0.0 && ft <= 1000.0 && inc >= 0.0 && inc < 120.0 {
                let total_in = ft * 12.0 + inc;
                if total_in > 0.0 {
                    raw.push((
                        start,
                        end,
                        format_inches_to_metric(total_in),
                        Some(total_in * 2.54),
                    ));
                }
            }
        }
    }

    // 3. Standalone feet (6 feet, 5.5 ft, 1 foot)
    for cap in rx.feet_only.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_ft = cap.get(1).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_ft.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let Ok(ft) = g_ft.as_str().parse::<f64>() {
            if ft > 0.0 && ft <= 10000.0 {
                let total_in = ft * 12.0;
                raw.push((
                    start,
                    end,
                    format_inches_to_metric(total_in),
                    Some(total_in * 2.54),
                ));
            }
        }
    }

    // 4. Standalone inches (quote syntax: 8", 8.5", 8'')
    for cap in rx.in_sym.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_in = cap.get(1).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_in.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let Ok(inc) = g_in.as_str().parse::<f64>() {
            if inc > 0.0 && inc <= 10000.0 {
                raw.push((start, end, format_inches_to_metric(inc), Some(inc * 2.54)));
            }
        }
    }

    // 5. Standalone inches (word syntax: 8 inches, 8.5 in, 1 inch)
    for cap in rx.in_words.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_in = cap.get(1).unwrap();
        let g_unit = cap.get(2).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_in.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        // Guard against ratios/phrases like "1 in 10" or "2 in 3" when using bare "in"
        if g_unit.as_str().eq_ignore_ascii_case("in") {
            let after = text[end..].trim_start();
            if after.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                continue;
            }
        }
        if let Ok(inc) = g_in.as_str().parse::<f64>() {
            if inc > 0.0 && inc <= 10000.0 {
                raw.push((start, end, format_inches_to_metric(inc), Some(inc * 2.54)));
            }
        }
    }

    // 5b. Compound meters + cm (1m50cm, 1m 50cm, 1m50, 2 meters 10 cm)
    for cap in rx.m_cm.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_m = cap.get(1).unwrap();
        let g_cm = cap.get(2).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_m.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let (Ok(m), Ok(cm_rem)) = (g_m.as_str().parse::<f64>(), g_cm.as_str().parse::<f64>()) {
            if m >= 0.0 && m <= 1000.0 && cm_rem >= 0.0 && cm_rem < 100.0 {
                let total_cm = m * 100.0 + cm_rem;
                if total_cm > 0.0 {
                    raw.push((start, end, format_cm_to_imperial(total_cm), Some(total_cm)));
                }
            }
        }
    }

    // Standalone metric lengths share the profile parser's units and bounds.
    for cap in rx.metric.captures_iter(text) {
        let start = cap.get(1).unwrap().start();
        let end = cap.get(0).unwrap().end();
        if overlaps(&raw, start, end) {
            continue;
        }
        if let Some(cm) = fchat_protocol::parse_fpm_length_cm(&text[start..end]) {
            raw.push((start, end, format_cm_to_imperial(cm), Some(cm)));
        }
    }

    // Pounds (150 lbs, 150 pounds)
    for cap in rx.lbs.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_lb = cap.get(1).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_lb.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let Ok(lb) = g_lb.as_str().parse::<f64>() {
            if lb > 0.0 && lb <= 100_000.0 {
                let kg = lb * 0.45359237;
                raw.push((start, end, format!("{} kg", fmt_trimmed(kg, 1)), None));
            }
        }
    }

    // Kilograms (70 kg, 70 kilograms)
    for cap in rx.kg.captures_iter(text) {
        let full = cap.get(0).unwrap();
        let g_kg = cap.get(1).unwrap();
        let (start, end) = trim_match_bounds(text, full.start(), full.end(), g_kg.start());
        if overlaps(&raw, start, end) {
            continue;
        }
        if let Ok(kg) = g_kg.as_str().parse::<f64>() {
            if kg > 0.0 && kg <= 100_000.0 {
                let lb = kg * 2.20462262;
                raw.push((start, end, format!("{} lbs", fmt_trimmed(lb, 1)), None));
            }
        }
    }

    if raw.is_empty() {
        return Vec::new();
    }

    raw.sort_by_key(|(s, _, _, _)| *s);

    // Precompute byte -> char mapping once
    let mut byte_to_char = vec![0usize; text.len() + 1];
    let mut ci = 0usize;
    for (bi, ch) in text.char_indices() {
        byte_to_char[bi] = ci;
        ci += 1;
        for k in (bi + 1)..(bi + ch.len_utf8()) {
            byte_to_char[k] = ci;
        }
    }
    byte_to_char[text.len()] = ci;

    raw.into_iter()
        .map(
            |(byte_start, byte_end, converted, length_cm)| MeasurementMatch {
                byte_start,
                byte_end,
                char_start: byte_to_char[byte_start],
                char_end: byte_to_char[byte_end],
                original: text[byte_start..byte_end].to_string(),
                converted,
                length_cm,
            },
        )
        .collect()
}
