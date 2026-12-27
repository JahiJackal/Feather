use crate::svg_silhouettes::{self, SvgSilhouetteDef};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetShape {
    Male,
    Female,
    Cylinder,
    Phallic,
    Foot,
    BoxPillar,
    Sphere,
}

impl TargetShape {
    pub const ALL: &'static [Self] = &[
        Self::Male,
        Self::Female,
        Self::Cylinder,
        Self::Phallic,
        Self::Foot,
        Self::BoxPillar,
        Self::Sphere,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Male => "Human (Male)",
            Self::Female => "Human (Female)",
            Self::Cylinder => "Cylinder / Rod",
            Self::Phallic => "Phallic",
            Self::Foot => "Foot (3D)",
            Self::BoxPillar => "Box / Pillar",
            Self::Sphere => "Sphere / Circle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefCategory {
    Micro,
    Small,
    PeopleAndEveryday,
    Buildings,
    Macro,
}

impl RefCategory {
    fn from_manifest(s: &str) -> Self {
        match s {
            "micro" => Self::Micro,
            "macro" => Self::Macro,
            "small" => Self::Small,
            "buildings" => Self::Buildings,
            _ => Self::PeopleAndEveryday,
        }
    }
}

/// Stable key of a built-in reference object from `assets/silhouettes/silhouettes.json`.
pub type RefObjectKind = &'static str;

#[derive(Debug, Clone, Copy)]
pub struct RefObjectSpec {
    pub id: u8,
    pub kind: RefObjectKind,
    pub svg_key: &'static str,
    pub name: &'static str,
    pub height_cm: f64,
    pub weight_kg: f64,
    pub category: RefCategory,
}

/// Built-in comparison reference objects loaded from `assets/silhouettes/silhouettes.json`.
pub static REF_OBJECTS: LazyLock<Vec<RefObjectSpec>> = LazyLock::new(|| {
    svg_silhouettes::BUILTIN_REFERENCES
        .iter()
        .map(|e| RefObjectSpec {
            id: e.id,
            kind: e.key,
            svg_key: e.svg_key,
            name: e.name,
            height_cm: e.height_cm,
            weight_kg: e.weight_kg,
            category: RefCategory::from_manifest(e.category),
        })
        .collect()
});

pub(crate) fn target_shape_svg(shape: TargetShape, penis_side_view: bool) -> SvgSilhouetteDef {
    let key = match shape {
        TargetShape::Male => "human_male",
        TargetShape::Female => "human_female",
        TargetShape::Cylinder => "cylinder",
        TargetShape::Phallic => {
            if penis_side_view {
                "phallic_side"
            } else {
                "phallic"
            }
        }
        TargetShape::Foot => "cylinder",
        TargetShape::BoxPillar => "box_pillar",
        TargetShape::Sphere => "sphere",
    };
    svg_silhouettes::require(key)
}

pub(crate) fn ref_object_svg(kind: RefObjectKind) -> SvgSilhouetteDef {
    let svg_key = REF_OBJECTS
        .iter()
        .find(|r| r.kind == kind)
        .map(|r| r.svg_key)
        .unwrap_or(kind);
    svg_silhouettes::require(svg_key)
}

/// Infer the most appropriate silhouette shape for a character's profile measurement
/// based on the Info field name (e.g. Height, Penis Length, Bust) and character gender.
pub fn infer_profile_shape(
    field_label: Option<&str>,
    gender: fchat_protocol::Gender,
    cm: f64,
) -> Option<TargetShape> {
    let human_shape = match gender {
        fchat_protocol::Gender::Female
        | fchat_protocol::Gender::Shemale
        | fchat_protocol::Gender::Herm
        | fchat_protocol::Gender::Transgender => TargetShape::Female,
        _ => TargetShape::Male,
    };

    if let Some(lbl) = field_label {
        let low = lbl.to_ascii_lowercase();
        if low.contains("penis")
            || low.contains("cock")
            || low.contains("dick")
            || low.contains("shaft")
            || low.contains("member")
            || low.contains("phallus")
        {
            return Some(TargetShape::Phallic);
        }
        if low.contains("tail")
            || low.contains("horn")
            || low.contains("tongue")
            || low.contains("girth")
            || low.contains("clit")
            || (low.contains("length") && !low.contains("height"))
        {
            return Some(TargetShape::Cylinder);
        }
        if low.contains("breast")
            || low.contains("bust")
            || low.contains("boob")
            || low.contains("ball")
            || low.contains("testicle")
            || low.contains("butt")
            || low.contains("hip")
        {
            return Some(TargetShape::Sphere);
        }
        if low.contains("height") || low.contains("stature") || low.contains("tall") {
            return Some(human_shape);
        }
    }

    if cm >= 42.0 {
        Some(human_shape)
    } else {
        Some(TargetShape::Cylinder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn micro_and_macro_references_have_visible_artwork_at_the_declared_size() {
        for spec in REF_OBJECTS
            .iter()
            .filter(|r| matches!(r.category, RefCategory::Micro | RefCategory::Macro))
        {
            let def = ref_object_svg(spec.kind);
            let image = svg_silhouettes::rasterize_svg_silhouette(
                def.svg_xml,
                def.vb_w,
                def.vb_h,
                96,
                egui::Color32::WHITE,
            );
            let mut rows = image.pixels.chunks_exact(image.width());
            for row in [rows.next().unwrap(), rows.next_back().unwrap()] {
                assert!(row.iter().any(|pixel| pixel.a() > 0), "{}", spec.kind);
            }
        }
    }
}
