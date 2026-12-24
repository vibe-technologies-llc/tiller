use std::{ops::ControlFlow, sync::Arc};

use async_channel::{Receiver, Sender, bounded};
use gpui::RenderImage;
use parking_lot::Mutex;
use tiller_client::CameraTurn;

use super::{
    PictureTrouble,
    pixels::{BYTES_A_PIXEL, Pixels},
};

const SHRINKS_BY: [usize; 2] = [4, 2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wish {
    pub turn: CameraTurn,
    pub room: (usize, usize),
}

pub enum Shot {
    Picture {
        image: Arc<RenderImage>,
        turn: CameraTurn,
    },
    Over(PictureTrouble),
}

#[derive(Clone)]
pub struct Stage {
    wish: Arc<Mutex<Wish>>,
    shots: Sender<Shot>,
}

pub fn stage(wish: &Arc<Mutex<Wish>>) -> (Stage, Receiver<Shot>) {
    let (shots, shown) = bounded(1);
    let stage = Stage {
        wish: Arc::clone(wish),
        shots,
    };

    (stage, shown)
}

impl Wish {
    pub fn shrinks_by(self, (width, height): (usize, usize)) -> usize {
        let (across, down) = if self.turn.is_sideways() {
            (self.room.1, self.room.0)
        } else {
            self.room
        };

        let has_room = across > 0 && down > 0;

        SHRINKS_BY
            .into_iter()
            .find(|times| has_room && width / times >= across && height / times >= down)
            .unwrap_or(1)
    }
}

impl Stage {
    pub fn wish(&self) -> Wish {
        *self.wish.lock()
    }

    pub fn show(&self, pixels: Pixels) -> ControlFlow<()> {
        let turn = self.wish().turn;

        pixels
            .turned(turn)
            .into_image()
            .map_or(ControlFlow::Continue(()), |image| {
                self.hand_over(image, turn)
            })
    }

    pub fn show_an_image(&self, image: RenderImage) -> ControlFlow<()> {
        let wish = self.wish();
        let size = image.size(0);
        let [width, height] =
            [size.width, size.height].map(|side| usize::try_from(side.0).unwrap_or_default());

        let times = wish.shrinks_by((width, height));
        let is_as_wished = times == 1 && wish.turn == CameraTurn::default();

        match image.as_bytes(0) {
            Some(bgra) if !is_as_wished && bgra.len() == width * height * BYTES_A_PIXEL => {
                self.show(Pixels::shrunk(width, height, bgra, times))
            }

            _ => self.hand_over(Arc::new(image), CameraTurn::default()),
        }
    }

    pub fn is_over(&self, why: PictureTrouble) {
        let _nobody_may_watch = self.shots.force_send(Shot::Over(why));
    }

    fn hand_over(&self, image: Arc<RenderImage>, turn: CameraTurn) -> ControlFlow<()> {
        match self.shots.force_send(Shot::Picture { image, turn }) {
            Ok(_one_nobody_saw) => ControlFlow::Continue(()),
            Err(_) => ControlFlow::Break(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::calls::webcams::Rotation;

    use super::*;

    fn one_pixel(shade: u8) -> Pixels {
        Pixels::new(1, 1, vec![shade; BYTES_A_PIXEL])
    }

    #[test]
    fn a_picture_is_never_made_smaller_than_the_room_it_is_drawn_in() {
        let upright = |room| Wish {
            room,
            ..Wish::default()
        };
        let sideways = Wish {
            turn: CameraTurn {
                rotation: Rotation::Clockwise,
                ..CameraTurn::default()
            },
            room: (360, 640),
        };

        assert_eq!(upright((1920, 1080)).shrinks_by((1920, 1080)), 1);
        assert_eq!(upright((961, 540)).shrinks_by((1920, 1080)), 1);
        assert_eq!(upright((960, 540)).shrinks_by((1920, 1080)), 2);
        assert_eq!(upright((300, 169)).shrinks_by((1920, 1080)), 4);
        assert_eq!(upright((0, 0)).shrinks_by((1920, 1080)), 1);
        assert_eq!(sideways.shrinks_by((1280, 720)), 2);
    }

    #[test]
    fn whoever_looks_late_sees_the_newest_picture_alone() {
        let (stage, shown) = stage(&Arc::default());

        for shade in [1, 2, 3] {
            assert!(stage.show(one_pixel(shade)).is_continue());
        }

        let Ok(Shot::Picture { image, .. }) = shown.try_recv() else {
            panic!("nothing was shown");
        };

        assert_eq!(image.as_bytes(0), Some(&[3; BYTES_A_PIXEL][..]));
        assert!(shown.try_recv().is_err());

        drop(shown);

        assert!(stage.show(one_pixel(4)).is_break());
    }
}
