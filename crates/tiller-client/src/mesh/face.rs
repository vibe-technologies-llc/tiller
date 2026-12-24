#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MeshFace {
    #[default]
    Surface,
    Map,
    Numbers,
}

impl MeshFace {
    pub const ALL: [Self; 3] = [Self::Surface, Self::Map, Self::Numbers];
    pub const LABEL: &str = "Shown as";

    pub fn label(self) -> &'static str {
        match self {
            Self::Surface => "Surface",
            Self::Map => "Map",
            Self::Numbers => "Numbers",
        }
    }
}
