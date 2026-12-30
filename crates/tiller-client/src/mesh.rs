mod blank;
mod by_hand;
mod cartographer;
mod contact;
mod deed;
mod elsewhere;
mod example;
mod face;
mod flat_map;
mod flatness;
mod heights;
mod measuring;
mod misfit;
mod probe;
mod profiles;
mod shape;
mod surface;
mod table;
mod turn;

pub use self::{
    blank::MeshBlank,
    by_hand::{Bisect, ByHand, ByHandDeed, HandButton, MeshPoint},
    cartographer::{
        CartographerButton, CartographerCalibration, CartographerDeed, CartographerKind,
        CartographerModel, CartographerModels, CartographerReason, CartographerStanding,
        CartographerStep, CartographerStepKind, CartographerStepState, CartographerUnsaved,
    },
    deed::{MeshDeed, ProbeWay},
    face::MeshFace,
    flat_map::{DrawnMap, FlatMap, MapCell, MapName, MapSide},
    flatness::{Flatness, Grade},
    heights::{HeightScale, ScaleMark, deviation},
    measuring::Measuring,
    misfit::MeshMisfit,
    probe::{BedContact, Probe},
    profiles::{MeshProfile, MeshProfiles},
    shape::{BedShape, Neighbour, PointReading, Probed},
    surface::{DrawnSurface, Extreme, Piece, SideName, SurfaceView},
    table::{MeshRow, MeshTable},
    turn::{Nudge, Turn},
};
pub(crate) use self::{
    by_hand::ManualMesh,
    cartographer::{CartographerTrack, touch_temperature_problem},
    elsewhere::{Elsewhere, Sight},
    measuring::Measurement,
};

#[allow(clippy::cast_precision_loss)]
fn real(count: usize) -> f64 {
    count as f64
}
