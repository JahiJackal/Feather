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
    fn cosmic_references_extend_jupiter_to_the_length_limit() {
        let large: Vec<_> = REF_OBJECTS
            .iter()
            .filter(|r| (35..=46).contains(&r.id))
            .collect();
        assert_eq!(large[0].kind, "jupiter");
        assert!(large
            .windows(2)
            .all(|pair| pair[0].height_cm < pair[1].height_cm));
        let last = large.last().unwrap();
        assert_eq!(last.kind, "observable_universe");
        assert_eq!(last.height_cm, fchat_protocol::MAX_LENGTH_CM);
    }

    #[test]
    fn universe_comparison_renders_at_the_same_height_as_its_reference() {
        use crate::visualiser::{comparison::Comparison, VisualizeState};
        let mut vis = VisualizeState::default();
        let cm = fchat_protocol::parse_fpm_length_cm("93 Gly").unwrap();
        vis.open_for("93 Gly".into(), cm, None, None, None, None);
        vis.ui_options.show_cards = false;
        let scene = Comparison::for_inline(&vis);
        let ctx = egui::Context::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut images = crate::media::ImageCache::new(
            reqwest::Client::new(),
            runtime.handle().clone(),
            dir.path().into(),
        );
        let _ = ctx.run(Default::default(), |ctx| {
            let stage = scene.prepare(ctx, &mut images, None, None);
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 500.));
            let rects = stage.paint(&ctx.debug_painter(), bounds, None, None);
            assert_eq!(rects.len(), 2);
            assert!(rects
                .iter()
                .all(|r| bounds.contains_rect(*r) && r.height() > 250.));
            assert!((rects[0].height() - rects[1].height()).abs() < 0.01);
        });
    }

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
