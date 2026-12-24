use tiller_protocol::calls::webcams::Rotation;

const WHOLE: f64 = 100.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CameraTurn {
    pub rotation: Rotation,
    pub is_mirrored_across: bool,
    pub is_mirrored_down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureRoom {
    pub width: u32,
    pub height: u32,
    pub picture_width_percent: f64,
    pub picture_height_percent: f64,
}

impl CameraTurn {
    pub fn degrees(self) -> u16 {
        self.rotation.into()
    }

    pub fn across(self) -> i8 {
        if self.is_mirrored_across { -1 } else { 1 }
    }

    pub fn down(self) -> i8 {
        if self.is_mirrored_down { -1 } else { 1 }
    }

    pub fn is_sideways(self) -> bool {
        matches!(
            self.rotation,
            Rotation::Clockwise | Rotation::CounterClockwise
        )
    }

    pub fn room_for(self, (width, height): (u32, u32)) -> PictureRoom {
        if !self.is_sideways() || width == 0 || height == 0 {
            return PictureRoom {
                width,
                height,
                picture_width_percent: WHOLE,
                picture_height_percent: WHOLE,
            };
        }

        let ratio = f64::from(width) / f64::from(height);

        PictureRoom {
            width: height,
            height: width,
            picture_width_percent: WHOLE * ratio,
            picture_height_percent: WHOLE / ratio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_on_its_side_gets_room_of_the_other_shape_and_fills_it() {
        let turn = CameraTurn {
            rotation: Rotation::Clockwise,
            ..CameraTurn::default()
        };

        let room = turn.room_for((1600, 800));

        assert_eq!((room.width, room.height), (800, 1600));
        assert_eq!(
            (room.picture_width_percent, room.picture_height_percent),
            (200.0, 50.0)
        );
        assert_eq!(turn.degrees(), 90);
    }

    #[test]
    fn a_picture_upright_or_upside_down_keeps_its_shape() {
        for rotation in [Rotation::Upright, Rotation::UpsideDown] {
            let turn = CameraTurn {
                rotation,
                ..CameraTurn::default()
            };

            let room = turn.room_for((640, 480));

            assert_eq!((room.width, room.height), (640, 480));
            assert_eq!(
                (room.picture_width_percent, room.picture_height_percent),
                (100.0, 100.0)
            );
        }
    }
}
