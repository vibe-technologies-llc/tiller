use std::fmt;

use crate::Reason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MeshMisfit {
    NoneLoaded,
    AlreadyLoaded,
    ReservedName,
    UnfitName(String),
}

impl From<MeshMisfit> for Reason {
    fn from(misfit: MeshMisfit) -> Self {
        Self::Mesh(misfit)
    }
}

impl fmt::Display for MeshMisfit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoneLoaded => formatter.write_str("No mesh is loaded"),
            Self::AlreadyLoaded => formatter.write_str("It is loaded already"),

            Self::ReservedName => {
                formatter.write_str("Klipper keeps that name for the mesh measured last")
            }

            Self::UnfitName(name) => write!(
                formatter,
                "{name:?} cannot name a profile. Letters from A to Z, digits, spaces and . _ - ( ) \
                 can"
            ),
        }
    }
}
