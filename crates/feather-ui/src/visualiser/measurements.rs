use fchat_protocol::{astronomical_unit, AU_CM, LIGHT_YEAR_CM};
pub(super) use fchat_protocol::{MAX_LENGTH_CM as MAX_CM, MIN_LENGTH_CM as MIN_CM};

pub(super) fn scale_range(base_cm: f64) -> std::ops::RangeInclusive<f64> {
    MIN_CM / base_cm..=MAX_CM / base_cm
}

pub(super) fn scaled_length(base_cm: f64, scale: f64) -> f64 {
    (base_cm * scale).clamp(MIN_CM, MAX_CM)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LengthUnit {
    Mm,
    #[default]
    Cm,
    M,
    Km,
    Au,
    Ly,
    Kly,
    Mly,
    Gly,
    Ft,
    In,
}

impl LengthUnit {
    pub const ALL: &'static [Self] = &[
        Self::Mm,
        Self::Cm,
        Self::M,
        Self::Km,
        Self::Ft,
        Self::In,
        Self::Au,
        Self::Ly,
        Self::Kly,
        Self::Mly,
        Self::Gly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Cm => "cm",
            Self::M => "m",
            Self::Km => "km",
            Self::Au => "AU",
            Self::Ly => "ly",
            Self::Kly => "kly",
            Self::Mly => "Mly",
            Self::Gly => "Gly",
            Self::Ft => "ft",
            Self::In => "in",
        }
    }

    pub(crate) fn menu_label(self) -> &'static str {
        match self {
            Self::Au => "AU · astronomical units",
            Self::Ly => "ly · light-years",
            Self::Kly => "kly · thousand light-years",
            Self::Mly => "Mly · million light-years",
            Self::Gly => "Gly · billion light-years",
            _ => self.label(),
        }
    }

    fn cm_per_unit(self) -> f64 {
        match self {
            Self::Mm => 0.1,
            Self::Cm => 1.0,
            Self::M => 100.0,
            Self::Km => 100_000.0,
            Self::Au => AU_CM,
            Self::Ly => LIGHT_YEAR_CM,
            Self::Kly => 1e3 * LIGHT_YEAR_CM,
            Self::Mly => 1e6 * LIGHT_YEAR_CM,
            Self::Gly => 1e9 * LIGHT_YEAR_CM,
            Self::Ft => 30.48,
            Self::In => 2.54,
        }
    }

    pub fn from_cm(self, cm: f64) -> f64 {
        cm / self.cm_per_unit()
    }

    pub fn to_cm(self, value: f64) -> f64 {
        value * self.cm_per_unit()
    }

    pub fn speed(self, length_label: bool, value: f64) -> f64 {
        let normal = match (self, length_label) {
            (Self::Mm, _) => 0.1,
            (Self::Cm, true) => 0.1,
            (Self::Cm, false) => 1.0,
            (Self::M, true) => 0.005,
            (Self::M, false)
            | (Self::Km | Self::Au | Self::Ly | Self::Kly | Self::Mly | Self::Gly, _)
            | (Self::Ft, true) => 0.01,
            (Self::Ft, false) => 0.05,
            (Self::In, true) => 0.1,
            (Self::In, false) => 0.5,
        };
        f64::clamp(normal, value * 0.001, value * 0.05)
    }
}

fn compact(value: f64, places: usize) -> String {
    format!("{value:.places$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

/// Keep a single unit along a cosmic axis, even across a prefix boundary.
pub(super) fn ruler_label(cm: f64, max_cm: f64, horizontal: bool) -> String {
    if cm == 0. {
        return "0".into();
    }
    if let Some((scale, unit)) = astronomical_unit(max_cm) {
        return format!("{} {unit}", compact(cm / scale, 4));
    }
    let metric = format_short_metric(cm);
    let imperial = format_short_imperial(cm);
    if horizontal || metric.len() + imperial.len() > 14 {
        format!("{metric}\n{imperial}")
    } else {
        format!("{metric} / {imperial}")
    }
}

pub fn format_short_metric(cm: f64) -> String {
    if let Some((scale, unit)) = astronomical_unit(cm) {
        format!("{} {unit}", compact(cm / scale, 4))
    } else if cm >= 100_000.0 {
        format!("{} km", compact(cm / 100_000.0, 5))
    } else if cm >= 10_000.0 {
        format!("{:.0} m", cm / 100.0)
    } else if cm >= 100.0 {
        format!("{:.2} m", cm / 100.0)
    } else if cm < 1.0 {
        format!("{} mm", compact(cm * 10.0, 3))
    } else if cm < 10.0 {
        format!("{} cm", compact(cm, 3))
    } else {
        format!("{:.1} cm", cm)
    }
}

pub fn format_short_imperial(cm: f64) -> String {
    let total_in = cm / 2.54;
    if astronomical_unit(cm).is_some() {
        format!("{:.3e} mi", cm / 160_934.4)
    } else if cm >= 160_934_400.0 {
        format!("{:.0} mi", cm / 160_934.4)
    } else if cm >= 100_000.0 {
        format!("{} mi", compact(cm / 160_934.4, 2))
    } else if total_in >= 1200.0 {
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
    } else if total_in < 1.0 {
        format!("{}\"", compact(total_in, 5))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn astronomical_ticks_keep_one_unit_across_the_axis() {
        let step = crate::visualiser::stage::nice_grid_step_cm(MAX_CM);
        assert_eq!(ruler_label(step, MAX_CM, false), "20 Gly");
        assert_eq!(
            ruler_label(0.25 * LIGHT_YEAR_CM, LIGHT_YEAR_CM, true),
            "0.25 ly"
        );
        assert_eq!(ruler_label(0., MAX_CM, true), "0");
        for &unit in LengthUnit::ALL {
            let cm = fchat_protocol::parse_fpm_length_cm(&format!("1 {}", unit.label())).unwrap();
            assert_eq!(unit.to_cm(1.), cm);
        }
    }

    #[test]
    fn lengths_and_ruler_ticks_cover_both_extremes() {
        assert_eq!(LengthUnit::Mm.to_cm(0.01), MIN_CM);
        assert_eq!(LengthUnit::Gly.to_cm(93.), MAX_CM);
        assert_eq!(
            format_short_metric(LengthUnit::Km.to_cm(150_000.)),
            "150000 km"
        );
        assert_eq!(format_short_metric(2. * AU_CM), "2 AU");
        assert_eq!(format_short_metric(100_000. * LIGHT_YEAR_CM), "100 kly");
        assert_eq!(format_short_metric(MIN_CM), "0.01 mm");
        assert_eq!(format_short_metric(MAX_CM), "93 Gly");
        for cm in [
            MIN_CM,
            0.007,
            1.791,
            170.,
            377_600.,
            AU_CM,
            LIGHT_YEAR_CM,
            MAX_CM,
        ] {
            let step = crate::visualiser::stage::nice_grid_step_cm(cm);
            assert!((3.0..=8.0).contains(&(cm / step)));
            assert_ne!(format_short_metric(step), "0 mm");
            assert_ne!(format_short_imperial(step), "0\"");
            for base in [MIN_CM, 170., MAX_CM] {
                assert!(scale_range(base).contains(&(cm / base)));
                assert!((scaled_length(base, cm / base) / cm - 1.).abs() < 1e-12);
            }
        }
    }
}
