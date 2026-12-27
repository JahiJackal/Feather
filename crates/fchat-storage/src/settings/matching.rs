use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatchingSettings {
    pub enabled: bool,
    pub summary: bool,
    pub collapsed: bool,
    pub complementary: bool,
    pub disabled: Vec<MatchCategory>,
}

impl Default for MatchingSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            summary: true,
            collapsed: false,
            complementary: true,
            disabled: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchCategory {
    Gender,
    Pairing,
    Species,
    Body,
    Role,
    Position,
    Kinks,
    Posts,
    Age,
}

impl MatchCategory {
    pub const ALL: [Self; 9] = [
        Self::Gender,
        Self::Pairing,
        Self::Species,
        Self::Body,
        Self::Role,
        Self::Position,
        Self::Kinks,
        Self::Posts,
        Self::Age,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Gender => "Gender & orientation",
            Self::Pairing => "Human / anthro",
            Self::Species => "Species",
            Self::Body => "Body type",
            Self::Role => "Dominance / submission",
            Self::Position => "Position",
            Self::Kinks => "General kinks",
            Self::Posts => "Post length",
            Self::Age => "Age",
        }
    }
}
