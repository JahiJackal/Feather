//! Per-character anatomical view categories and sub-views (`Person`, `Foot`, `Penis`)
//! shared by the Visualiser stage, floating figure card, saved characters, and snapshots.

use super::model::FootPose;
use super::TargetShape;

/// Top-level anatomical category shown in the figure card's segmented toggle bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CharacterViewCategory {
    Person,
    Foot,
    Penis,
}

impl CharacterViewCategory {
    pub const ALL: &'static [Self] = &[Self::Person, Self::Foot, Self::Penis];

    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Foot => "Foot",
            Self::Penis => "Penis",
        }
    }

    pub fn default_view(self) -> CharacterViewKind {
        match self {
            Self::Person => CharacterViewKind::Person,
            Self::Foot => CharacterViewKind::Foot,
            Self::Penis => CharacterViewKind::Penis,
        }
    }

    pub fn sub_views(self) -> &'static [CharacterViewKind] {
        match self {
            Self::Person => &[],
            Self::Foot => &[
                CharacterViewKind::Foot,
                CharacterViewKind::FootTop,
                CharacterViewKind::FootSide,
                CharacterViewKind::FootSideDown,
            ],
            Self::Penis => &[CharacterViewKind::Penis, CharacterViewKind::PenisSide],
        }
    }
}

/// Which anatomical/visual view of a character is currently shown on the Visualiser stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CharacterViewKind {
    #[default]
    Person,
    Penis,
    PenisSide,
    Foot,
    FootTop,
    FootSide,
    FootSideDown,
}

impl CharacterViewKind {
    pub const ALL: &'static [Self] = &[
        Self::Person,
        Self::Penis,
        Self::PenisSide,
        Self::Foot,
        Self::FootTop,
        Self::FootSide,
        Self::FootSideDown,
    ];

    pub fn for_shape(shape: TargetShape, side: bool) -> Self {
        Self::for_shape_pose(shape, side, false, false)
    }

    pub fn for_shape_pose(
        shape: TargetShape,
        side: bool,
        foot_down: bool,
        foot_top: bool,
    ) -> Self {
        match shape {
            TargetShape::Phallic => {
                if side {
                    Self::PenisSide
                } else {
                    Self::Penis
                }
            }
            TargetShape::Foot => {
                if foot_down {
                    Self::FootSideDown
                } else if foot_top {
                    Self::FootTop
                } else if side {
                    Self::FootSide
                } else {
                    Self::Foot
                }
            }
            _ => Self::Person,
        }
    }

    pub fn category(self) -> CharacterViewCategory {
        match self {
            Self::Person => CharacterViewCategory::Person,
            Self::Foot | Self::FootTop | Self::FootSide | Self::FootSideDown => {
                CharacterViewCategory::Foot
            }
            Self::Penis | Self::PenisSide => CharacterViewCategory::Penis,
        }
    }

    pub fn sub_view_label(self) -> Option<&'static str> {
        match self {
            Self::Person => None,
            Self::Penis => Some("Top view"),
            Self::PenisSide => Some("Side view"),
            Self::Foot => Some("Sole"),
            Self::FootTop => Some("Top view"),
            Self::FootSide => Some("Side up"),
            Self::FootSideDown => Some("Side down"),
        }
    }

    pub fn foot_pose(self) -> FootPose {
        match self {
            Self::FootTop => FootPose::Top,
            Self::FootSide => FootPose::SideUp,
            Self::FootSideDown => FootPose::SideDown,
            _ => FootPose::Sole,
        }
    }

    pub fn is_penis(self) -> bool {
        matches!(self, Self::Penis | Self::PenisSide)
    }

    pub fn is_foot(self) -> bool {
        matches!(
            self,
            Self::Foot | Self::FootTop | Self::FootSide | Self::FootSideDown
        )
    }

    /// Whether the rendered texture's length axis runs horizontally in texture space and is
    /// rotated -90° CCW in Vertical stage mode (`PenisSide`, `FootSide`).
    pub fn is_horizontal_source(self) -> bool {
        matches!(self, Self::PenisSide | Self::FootSide)
    }

    /// Whether any side-profile view is active (including flat `FootSideDown`).
    pub fn is_side_view(self) -> bool {
        matches!(self, Self::PenisSide | Self::FootSide | Self::FootSideDown)
    }
}
