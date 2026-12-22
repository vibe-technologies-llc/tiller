pub type Position = [f64; 4];

pub const EXTRUDER_AXIS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Z => "z",
        }
    }
}

pub fn difference(to: Position, from: Position) -> Position {
    std::array::from_fn(|axis| to[axis] - from[axis])
}

pub fn between(from: Position, to: Position, share: f64) -> Position {
    std::array::from_fn(|axis| (to[axis] - from[axis]).mul_add(share, from[axis]))
}

pub fn travel(from: Position, to: Position) -> f64 {
    let [x, y, z, _] = difference(to, from);

    x.hypot(y).hypot(z)
}
