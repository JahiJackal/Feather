pub fn format_short_metric(cm: f64) -> String {
    if cm >= 10_000.0 {
        format!("{:.0} m", cm / 100.0)
    } else if cm >= 100.0 {
        format!("{:.2} m", cm / 100.0)
    } else {
        format!("{:.1} cm", cm)
    }
}

pub fn format_short_imperial(cm: f64) -> String {
    let total_in = cm / 2.54;
    if total_in >= 1200.0 {
        format!("{:.0} ft", total_in / 12.0)
    } else if total_in >= 12.0 {
        let mut ft = (total_in / 12.0).floor() as u64;
        let mut rem = total_in - (ft as f64) * 12.0;
        if (rem * 10.0).round() >= 120.0 {
            ft += 1;
            rem = 0.0;
        }
        if rem < 0.05 {
            format!("{ft}'")
        } else {
            format!("{ft}'{rem:.1}\"")
        }
    } else {
        format!("{total_in:.1}\"")
    }
}

/// Format a weight (kg) compactly with metric units (`g` → `kg` → `t` → `kt` → `Mt`).
pub fn format_short_weight(kg: f64) -> String {
    if kg >= 1_000_000_000.0 {
        format!("{:.2} Mt", kg / 1_000_000_000.0)
    } else if kg >= 1_000_000.0 {
        format!("{:.2} kt", kg / 1_000_000.0)
    } else if kg >= 1_000.0 {
        format!("{:.2} t", kg / 1_000.0)
    } else if kg >= 100.0 {
        format!("{:.0} kg", kg)
    } else if kg >= 1.0 {
        format!("{:.2} kg", kg)
    } else {
        format!("{:.0} g", kg * 1_000.0)
    }
}

/// Format a weight (kg) compactly with imperial units (`oz` → `lb` → short `t`).
pub fn format_short_weight_imperial(kg: f64) -> String {
    let lb = kg * 2.204_622_6;
    if lb >= 2_000_000_000.0 {
        format!("{:.2} Mt", lb / 2_000_000_000.0)
    } else if lb >= 2_000_000.0 {
        format!("{:.2} kt", lb / 2_000_000.0)
    } else if lb >= 2_000.0 {
        format!("{:.2} t", lb / 2_000.0)
    } else if lb >= 100.0 {
        format!("{:.0} lb", lb)
    } else if lb >= 1.0 {
        format!("{:.2} lb", lb)
    } else {
        format!("{:.2} oz", lb * 16.0)
    }
}
