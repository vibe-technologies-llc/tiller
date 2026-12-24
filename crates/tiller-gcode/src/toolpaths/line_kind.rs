use crate::language::marks;

const NAMES_OF_A_FEATURE: [&str; 3] = ["TYPE:", "FEATURE:", "feature "];

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum LineKind {
    OuterWall,
    InnerWall,
    Overhang,
    Surface,
    SolidInfill,
    SparseInfill,
    Support,
    Adhesion,
    Tower,
    OwnGcode,
    #[default]
    NotNamed,
}

impl LineKind {
    pub const ALL: [Self; 11] = [
        Self::OuterWall,
        Self::InnerWall,
        Self::Overhang,
        Self::Surface,
        Self::SolidInfill,
        Self::SparseInfill,
        Self::Support,
        Self::Adhesion,
        Self::Tower,
        Self::OwnGcode,
        Self::NotNamed,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::OuterWall => "Outer wall",
            Self::InnerWall => "Inner wall",
            Self::Overhang => "Overhang or bridge",
            Self::Surface => "Top or bottom",
            Self::SolidInfill => "Solid infill",
            Self::SparseInfill => "Sparse infill",
            Self::Support => "Support",
            Self::Adhesion => "Skirt, brim or raft",
            Self::Tower => "Prime tower",
            Self::OwnGcode => "Own G-code",
            Self::NotNamed => "Not named",
        }
    }

    pub(super) fn named_in(comment: &str) -> Option<Self> {
        let name = NAMES_OF_A_FEATURE
            .iter()
            .find_map(|prefix| comment.strip_prefix(prefix))?;

        Some(
            marks::feature_called(name.trim())
                .map_or(Self::NotNamed, |feature| Self::of_a_feature(feature.title)),
        )
    }

    pub(super) fn numbered(number: u8) -> Self {
        Self::ALL
            .get(usize::from(number))
            .copied()
            .unwrap_or_default()
    }

    fn of_a_feature(title: &str) -> Self {
        match title {
            "Outer wall" => Self::OuterWall,
            "Inner wall" | "Thin wall" | "Gap fill" => Self::InnerWall,
            "Overhanging wall" | "Bridge" => Self::Overhang,
            "Top surface" | "Bottom surface" | "Top or bottom" | "Ironing" => Self::Surface,
            "Solid infill" => Self::SolidInfill,
            "Sparse infill" => Self::SparseInfill,
            "Support" | "Support interface" | "Support transition" => Self::Support,
            "Skirt" | "Brim" | "Raft" => Self::Adhesion,
            "Prime tower" | "Ooze shield" | "Flushing" => Self::Tower,
            "Own G-code" => Self::OwnGcode,
            _ => Self::NotNamed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feature_is_told_in_every_slicers_words() {
        for (comment, kind) in [
            ("TYPE:External perimeter", LineKind::OuterWall),
            ("TYPE:WALL-INNER", LineKind::InnerWall),
            ("FEATURE: Overhang wall", LineKind::Overhang),
            ("TYPE:SKIN", LineKind::Surface),
            ("TYPE:Internal solid infill", LineKind::SolidInfill),
            ("feature infill", LineKind::SparseInfill),
            ("TYPE:Support material interface", LineKind::Support),
            ("TYPE:Skirt/Brim", LineKind::Adhesion),
            ("TYPE:Wipe tower", LineKind::Tower),
            ("TYPE:Custom", LineKind::OwnGcode),
            ("TYPE:Something new", LineKind::NotNamed),
        ] {
            assert_eq!(LineKind::named_in(comment), Some(kind), "{comment}");
        }

        assert_eq!(LineKind::named_in("LAYER_CHANGE"), None);
    }

    #[test]
    fn a_kind_is_found_again_by_its_number() {
        for kind in LineKind::ALL {
            assert_eq!(LineKind::numbered(kind as u8), kind);
        }

        assert_eq!(LineKind::numbered(200), LineKind::NotNamed);
    }
}
