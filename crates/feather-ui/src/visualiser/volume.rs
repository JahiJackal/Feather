//! Volume / Cumshot comparison math, F-List tier mapping, and 5× non-standard container ladder.

use crate::svg_silhouettes::{self, SvgSilhouetteDef};

/// Average natural lake volume (~1.55 billion liters; Verpoorter et al. global lake mean).
pub const AVG_LAKE_LITERS: f64 = 1_550_000_000.0;
/// Average volume of one of Earth's 5 oceans (~2.67 × 10^20 liters).
pub const AVG_OCEAN_LITERS: f64 = 2.67e20;
const US_GALLON_LITERS: f64 = 3.785_411_784;
const TEASPOON_LITERS: f64 = 0.005;
const CUP_LITERS: f64 = 0.24;
const BOTTLE_600ML_LITERS: f64 = 0.60;
const MILK_JUG_LITERS: f64 = US_GALLON_LITERS; // 1 US gallon milk jug (~3.785 L)
const BARREL_LITERS: f64 = 158.987_295;
const OLYMPIC_POOL_LITERS: f64 = 2_500_000.0;

/// Explicit upper volume threshold (in liters) for each container unit before stepping up
/// to the next unit on the ladder. Adjust these constants to tune unit transitions.
pub const CUP_MAX_LITERS: f64 = 0.30; // Cup: up to 300 mL
pub const BOTTLE_MAX_LITERS: f64 = 3.0; // 600mL Bottle: up to 3 L
pub const MILK_JUG_MAX_LITERS: f64 = 80.0; // Milk Jug: up to 80 L
pub const BARREL_MAX_LITERS: f64 = 500.0; // Standard Barrel: up to 500 L
pub const OLYMPIC_POOL_MAX_LITERS: f64 = 0.01 * AVG_OCEAN_LITERS; // Olympic Pool: up to 1% Ocean

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VolumeAmount {
    Zero,
    Liters(f64),
    Infinite,
}

impl VolumeAmount {
    pub fn from_liters(liters: f64) -> Self {
        if !liters.is_finite() {
            Self::Infinite
        } else if liters <= 0.0 {
            Self::Zero
        } else {
            Self::Liters(liters)
        }
    }
}

/// Standard F-List "Cumshot size" infotag tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CumshotTier {
    Nothing,
    Realistic,
    SemiRealistic,
    Unrealistic,
    Excessive,
    DozensOfGallons,
    Lakes,
    Infinite,
}

impl CumshotTier {
    pub const ALL: &'static [Self] = &[
        Self::Nothing,
        Self::Realistic,
        Self::SemiRealistic,
        Self::Unrealistic,
        Self::Excessive,
        Self::DozensOfGallons,
        Self::Lakes,
        Self::Infinite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Nothing => "Nothing",
            Self::Realistic => "Realistic",
            Self::SemiRealistic => "Semi Realistic",
            Self::Unrealistic => "Unrealistic",
            Self::Excessive => "Excessive / Liters to Gallons",
            Self::DozensOfGallons => "Dozens of Gallons",
            Self::Lakes => "Lakes",
            Self::Infinite => "Infinite",
        }
    }

    pub fn volume(self) -> VolumeAmount {
        match self {
            Self::Nothing => VolumeAmount::Zero,
            // 2/3 of a teaspoon (~3.33 ml)
            Self::Realistic => VolumeAmount::Liters(TEASPOON_LITERS * (2.0 / 3.0)),
            // A few teaspoons (3 tsp = 15 ml)
            Self::SemiRealistic => VolumeAmount::Liters(TEASPOON_LITERS * 3.0),
            // Around 300 ml
            Self::Unrealistic => VolumeAmount::Liters(0.30),
            // Around 2 liters
            Self::Excessive => VolumeAmount::Liters(2.0),
            // 2 dozen US gallons (~90.85 L)
            Self::DozensOfGallons => VolumeAmount::Liters(24.0 * US_GALLON_LITERS),
            // Average natural lake volume × 3 (~4.65 billion L)
            Self::Lakes => VolumeAmount::Liters(AVG_LAKE_LITERS * 3.0),
            Self::Infinite => VolumeAmount::Infinite,
        }
    }
}

/// Non-standard container unit ladder (steps up whenever count reaches 5 of the current unit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeUnit {
    Cup,
    Bottle1L,
    MilkJug,
    Barrel,
    OlympicPool,
    Ocean,
}

impl VolumeUnit {
    pub const ALL: &'static [Self] = &[
        Self::Cup,
        Self::Bottle1L,
        Self::MilkJug,
        Self::Barrel,
        Self::OlympicPool,
        Self::Ocean,
    ];

    pub fn liters(self) -> f64 {
        match self {
            Self::Cup => CUP_LITERS,
            Self::Bottle1L => BOTTLE_600ML_LITERS,
            Self::MilkJug => MILK_JUG_LITERS,
            Self::Barrel => BARREL_LITERS,
            Self::OlympicPool => OLYMPIC_POOL_LITERS,
            Self::Ocean => AVG_OCEAN_LITERS,
        }
    }

    /// Real-world physical height (cm) used to scale containers proportionally on the stage.
    pub fn height_cm(self) -> f64 {
        match self {
            Self::Cup => 11.5,            // standard 1-cup measuring cup (~4.5")
            Self::Bottle1L => 22.0,       // standard 600 mL bottle (~8.7")
            Self::MilkJug => 26.5,        // standard 1-gallon milk jug (~10.4", wider)
            Self::Barrel => 88.0,         // standard 42-gal barrel (~34.6")
            Self::OlympicPool => 2_500.0, // 50m × 25m Olympic pool perspective height
            Self::Ocean => 25_000.0,      // towering ocean scale
        }
    }

    pub fn singular(self) -> &'static str {
        match self {
            Self::Cup => "Cup",
            Self::Bottle1L => "600mL Bottle",
            Self::MilkJug => "Milk Jug",
            Self::Barrel => "Standard Barrel",
            Self::OlympicPool => "Olympic Pool",
            Self::Ocean => "Ocean",
        }
    }

    pub fn plural(self) -> &'static str {
        match self {
            Self::Cup => "Cups",
            Self::Bottle1L => "600mL Bottles",
            Self::MilkJug => "Milk Jugs",
            Self::Barrel => "Standard Barrels",
            Self::OlympicPool => "Olympic Pools",
            Self::Ocean => "Oceans",
        }
    }

    pub fn svg(self) -> SvgSilhouetteDef {
        let key = match self {
            Self::Cup => "measuring_cup",
            Self::Bottle1L => "soda_bottle",
            Self::MilkJug => "milk_jug",
            Self::Barrel => "barrel",
            Self::OlympicPool => "olympic_pool",
            Self::Ocean => "ocean",
        };
        svg_silhouettes::require(key)
    }
}

/// Pick the non-standard container unit using the explicit per-unit range thresholds:
/// Cup (≤ 300 mL) → 1L Bottle (≤ 1.5 L) → Milk Jug (≤ 80 L) → Standard Barrel (≤ 500 L)
/// → Olympic Pool → Ocean.
pub fn select_volume_unit(liters: f64) -> (VolumeUnit, f64) {
    let unit = if liters <= CUP_MAX_LITERS {
        VolumeUnit::Cup
    } else if liters <= BOTTLE_MAX_LITERS {
        VolumeUnit::Bottle1L
    } else if liters <= MILK_JUG_MAX_LITERS {
        VolumeUnit::MilkJug
    } else if liters <= BARREL_MAX_LITERS {
        VolumeUnit::Barrel
    } else if liters <= OLYMPIC_POOL_MAX_LITERS {
        VolumeUnit::OlympicPool
    } else {
        VolumeUnit::Ocean
    };
    (unit, liters / unit.liters())
}

/// Parse an F-List "Cumshot size" infotag string into a `CumshotTier`.
pub fn parse_cumshot_tier(text: &str) -> Option<CumshotTier> {
    let low = text.trim().to_ascii_lowercase();
    if low.is_empty() {
        return None;
    }
    if low == "nothing" || low == "none" {
        Some(CumshotTier::Nothing)
    } else if low.contains("semi") && low.contains("realistic") {
        Some(CumshotTier::SemiRealistic)
    } else if low.contains("unrealistic") {
        Some(CumshotTier::Unrealistic)
    } else if low.contains("realistic") {
        Some(CumshotTier::Realistic)
    } else if low.contains("excessive") || low.contains("liters to gallons") {
        Some(CumshotTier::Excessive)
    } else if low.contains("dozen") && low.contains("gallon") {
        Some(CumshotTier::DozensOfGallons)
    } else if low.contains("lake") {
        Some(CumshotTier::Lakes)
    } else if low.contains("infinit") || low == "∞" {
        Some(CumshotTier::Infinite)
    } else {
        None
    }
}

/// Parse a custom volume string (e.g. `"300ml"`, `"2.5L"`, `"24gal"`, `"3tsp"`, `"infinite"`)
/// or an F-List cumshot tier label into a `VolumeAmount`.
pub fn parse_volume_string(text: &str) -> Option<VolumeAmount> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(tier) = parse_cumshot_tier(trimmed) {
        return Some(tier.volume());
    }
    let low = trimmed.to_ascii_lowercase();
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
        return None;
    }
    let num: f64 = low[..i].parse().ok()?;
    if !num.is_finite() || num < 0.0 {
        return None;
    }
    let unit = low[i..].trim();
    let mult = match unit {
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" | "cc" => 0.001,
        "l" | "liter" | "liters" | "litre" | "litres" => 1.0,
        "tsp" | "teaspoon" | "teaspoons" => TEASPOON_LITERS,
        "tbsp" | "tablespoon" | "tablespoons" => TEASPOON_LITERS * 3.0,
        "oz" | "floz" | "fl oz" => 0.029_573_529_562_5,
        "cup" | "cups" => CUP_LITERS,
        "pt" | "pint" | "pints" => 0.473_176_473,
        "qt" | "quart" | "quarts" => 0.946_352_946,
        "gal" | "gallon" | "gallons" | "jug" | "jugs" | "milkjug" | "milkjugs" => US_GALLON_LITERS,
        "barrel" | "barrels" | "bbl" => BARREL_LITERS,
        "pool" | "pools" | "olympicpool" | "olympicpools" => OLYMPIC_POOL_LITERS,
        "lake" | "lakes" => AVG_LAKE_LITERS,
        "ocean" | "oceans" => AVG_OCEAN_LITERS,
        _ => return None,
    };
    Some(VolumeAmount::from_liters(num * mult))
}

pub fn format_short_volume_metric(amount: VolumeAmount) -> String {
    match amount {
        VolumeAmount::Zero => "0 ml".into(),
        VolumeAmount::Infinite => "∞".into(),
        VolumeAmount::Liters(l) => {
            if l >= 1e21 {
                format!("{:.2e} km³", l / 1e12)
            } else if l >= 1e12 {
                format!("{:.2} km³", l / 1e12)
            } else if l >= 1e9 {
                format!("{:.2}B L", l / 1e9)
            } else if l >= 1e6 {
                format!("{:.2}M L", l / 1e6)
            } else if l >= 1_000.0 {
                format!("{:.1} m³", l / 1_000.0)
            } else if l >= 1.0 {
                format!("{:.2} L", l)
            } else {
                format!("{:.1} ml", l * 1_000.0)
            }
        }
    }
}

pub fn format_short_volume_imperial(amount: VolumeAmount) -> String {
    match amount {
        VolumeAmount::Zero => "0 fl oz".into(),
        VolumeAmount::Infinite => "Infinite".into(),
        VolumeAmount::Liters(l) => {
            let gal = l / US_GALLON_LITERS;
            if gal >= 1e18 {
                format!("{gal:.2e} gal")
            } else if gal >= 1e9 {
                format!("{:.2}B gal", gal / 1e9)
            } else if gal >= 1e6 {
                format!("{:.2}M gal", gal / 1e6)
            } else if gal >= 1_000.0 {
                format!("{:.1}k gal", gal / 1_000.0)
            } else if gal >= 1.0 {
                format!("{:.1} gal", gal)
            } else {
                let floz = l / 0.029_573_529_562_5;
                format!("{:.2} fl oz", floz)
            }
        }
    }
}

pub fn format_container_summary(amount: VolumeAmount) -> String {
    match amount {
        VolumeAmount::Zero => "Nothing (0 ml)".into(),
        VolumeAmount::Infinite => "∞ Infinite (Oceans+)".into(),
        VolumeAmount::Liters(l) => {
            let (unit, count) = select_volume_unit(l);
            let name = if (count - 1.0).abs() < 0.05 {
                unit.singular()
            } else {
                unit.plural()
            };
            format!("{} {name}", format_count(count))
        }
    }
}

pub(super) fn format_count(c: f64) -> String {
    if c >= 1e15 {
        format!("{c:.2e}")
    } else if c >= 1_000_000.0 {
        format!("{:.2}M", c / 1_000_000.0)
    } else if c >= 10_000.0 {
        format!("{:.1}k", c / 1_000.0)
    } else if c >= 100.0 {
        format!("{:.0}", c)
    } else if (c - c.round()).abs() < 0.03 {
        format!("{:.0}", c.round())
    } else {
        format!("{:.2}", c)
    }
}

#[derive(Debug, Clone)]
pub struct VolumeStageEntry {
    pub character: bool,
    pub title: String,
    pub tier_label: String,
    pub amount: VolumeAmount,
    pub is_target: bool,
    pub avatar: Option<egui::TextureId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_unit_ranges_match_thresholds() {
        // Cup: up to 300 mL (Realistic, Semi Realistic, Unrealistic)
        for tier in [
            CumshotTier::Realistic,
            CumshotTier::SemiRealistic,
            CumshotTier::Unrealistic,
        ] {
            let VolumeAmount::Liters(l) = tier.volume() else {
                panic!("expected liters");
            };
            assert_eq!(select_volume_unit(l).0, VolumeUnit::Cup);
        }

        // 600mL Bottle: > 300 mL up to 3.0 L (includes Excessive = 2 L ≈ 3.33 bottles)
        assert_eq!(select_volume_unit(0.31).0, VolumeUnit::Bottle1L);
        assert_eq!(select_volume_unit(2.0).0, VolumeUnit::Bottle1L);
        assert_eq!(select_volume_unit(3.0).0, VolumeUnit::Bottle1L);

        // Milk Jug: > 3.0 L up to 80 L
        assert_eq!(select_volume_unit(3.1).0, VolumeUnit::MilkJug);
        assert_eq!(select_volume_unit(80.0).0, VolumeUnit::MilkJug);

        // Standard Barrel: > 80 L up to 500 L (includes Dozens of Gallons ≈ 90.85 L)
        let VolumeAmount::Liters(doz_l) = CumshotTier::DozensOfGallons.volume() else {
            panic!("expected liters");
        };
        assert_eq!(select_volume_unit(doz_l).0, VolumeUnit::Barrel);
        assert_eq!(select_volume_unit(500.0).0, VolumeUnit::Barrel);

        // Olympic Pool: > 500 L (includes Lakes)
        let VolumeAmount::Liters(lake_l) = CumshotTier::Lakes.volume() else {
            panic!("expected liters");
        };
        let (u, c) = select_volume_unit(lake_l);
        assert_eq!(u, VolumeUnit::OlympicPool);
        assert!(c > 1_000.0);

        // Ocean: > 1% of average ocean
        assert_eq!(select_volume_unit(AVG_OCEAN_LITERS).0, VolumeUnit::Ocean);
    }

    #[test]
    fn cosmic_volume_labels_fit_on_cards() {
        let amount = VolumeAmount::from_liters((fchat_protocol::MAX_LENGTH_CM / 170.).powi(3));
        assert!(format_short_volume_metric(amount).len() < 20);
        assert!(format_short_volume_imperial(amount).len() < 20);
        assert!(format_container_summary(amount).len() < 30);
    }

    #[test]
    fn parses_flist_tiers_and_custom_volume_strings() {
        assert_eq!(parse_cumshot_tier("Nothing"), Some(CumshotTier::Nothing));
        assert_eq!(
            parse_cumshot_tier("Realistic"),
            Some(CumshotTier::Realistic)
        );
        assert_eq!(
            parse_cumshot_tier("Semi-Realistic"),
            Some(CumshotTier::SemiRealistic)
        );
        assert_eq!(
            parse_cumshot_tier("Unrealistic"),
            Some(CumshotTier::Unrealistic)
        );
        assert_eq!(
            parse_cumshot_tier("Excessive / Liters to Gallons"),
            Some(CumshotTier::Excessive)
        );
        assert_eq!(
            parse_cumshot_tier("Dozens of Gallons"),
            Some(CumshotTier::DozensOfGallons)
        );
        assert_eq!(parse_cumshot_tier("Lakes"), Some(CumshotTier::Lakes));
        assert_eq!(parse_cumshot_tier("Infinite"), Some(CumshotTier::Infinite));

        assert_eq!(
            parse_volume_string("300ml"),
            Some(VolumeAmount::Liters(0.30))
        );
        assert_eq!(parse_volume_string("2.5L"), Some(VolumeAmount::Liters(2.5)));
        assert_eq!(
            parse_volume_string("infinite"),
            Some(VolumeAmount::Infinite)
        );
    }
}
