use tiller_protocol::calls::timelapse::{ParkPosition, TimelapseMode};

pub const MODES: [(&str, TimelapseMode); 2] = [
    ("At every layer", TimelapseMode::LayerMacro),
    ("By the clock", TimelapseMode::Hyperlapse),
];
pub const LENGTHS: [(&str, bool); 2] = [("The same every time", true), ("By its speed", false)];

pub struct ParkingPlace;

impl ParkingPlace {
    pub fn all() -> [(&'static str, ParkPosition); 8] {
        [
            ("Back left", ParkPosition::BackLeft),
            ("Back right", ParkPosition::BackRight),
            ("Front left", ParkPosition::FrontLeft),
            ("Front right", ParkPosition::FrontRight),
            ("The middle", ParkPosition::Center),
            ("A place of your own", ParkPosition::Custom),
            ("Sideways only, to a place in X", ParkPosition::XOnly),
            ("Back and forth only, to a place in Y", ParkPosition::YOnly),
        ]
    }

    pub fn is_ones_own(place: ParkPosition) -> bool {
        matches!(
            place,
            ParkPosition::Custom | ParkPosition::XOnly | ParkPosition::YOnly
        )
    }
}
