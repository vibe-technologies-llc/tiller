use std::{ops::ControlFlow, sync::Arc};

use tiller_link::{Audience, ChannelOrder, Colours, LinkError, Painted, Piece, Video};

use super::slot::{Ending, Slot};
use crate::ShownCameraPicture;

pub struct Developing {
    slot: Arc<Slot>,
    generation: u64,
    video: Video,
    picture: Option<Vec<u8>>,
}

impl Developing {
    pub fn new(slot: Arc<Slot>, generation: u64) -> Self {
        Self {
            slot,
            generation,
            video: Video::default(),
            picture: None,
        }
    }

    fn show(&self, picture: ShownCameraPicture) -> ControlFlow<()> {
        if self.slot.show_picture(self.generation, picture) {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    }

    fn painted(&mut self) -> Option<ShownCameraPicture> {
        let (frame, tags) = self.video.take_newest()?;
        let times = shrinks_by((frame.width, frame.height), self.slot.largest_side());

        let Painted {
            width,
            height,
            bytes,
        } = Colours::tagged(tags).paint(&frame, times, ChannelOrder::Rgba);

        self.video.recycle(frame);

        Some(ShownCameraPicture::Pixels {
            width: u32::try_from(width).ok().filter(|width| *width > 0)?,
            height: u32::try_from(height).ok().filter(|height| *height > 0)?,
            rgba: bytes,
        })
    }
}

impl Audience for Developing {
    fn take(&mut self, piece: Piece) -> ControlFlow<()> {
        let taken = match piece {
            Piece::Video(piece) => self.video.take(&piece),
            Piece::Units(picture) => self.video.take_units(&picture),
            Piece::Words(_) => Ok(()),

            Piece::Picture(bytes) => {
                self.picture = Some(bytes);
                Ok(())
            }
        };

        if taken.is_err() {
            self.slot.has_ended(self.generation, Ending::UnknownVideo);
            return ControlFlow::Break(());
        }

        ControlFlow::Continue(())
    }

    fn is_up_to_date(&mut self) -> ControlFlow<()> {
        if let Some(bytes) = self.picture.take() {
            self.show(ShownCameraPicture::Jpeg { bytes })?;
        }

        self.painted()
            .map_or(ControlFlow::Continue(()), |picture| self.show(picture))
    }

    fn is_over(&mut self, why: LinkError) {
        let ending = match why {
            LinkError::Silent | LinkError::TimedOut(_) => Ending::Silent,
            _ => Ending::Broken,
        };

        self.slot.has_ended(self.generation, ending);
    }
}

fn shrinks_by((width, height): (usize, usize), largest_side: u32) -> usize {
    let Ok(largest) = usize::try_from(largest_side) else {
        return 1;
    };

    if largest == 0 {
        return 1;
    }

    let longest = width.max(height);
    let mut times = 1usize;

    while let Some(next) = times.checked_mul(2)
        && longest / next >= largest
    {
        times = next;
    }

    times
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shrunk((width, height): (usize, usize), largest_side: u32) -> (usize, usize) {
        let times = shrinks_by((width, height), largest_side);

        (width / times, height / times)
    }

    #[test]
    fn a_picture_is_halved_only_while_its_longest_side_stays_at_least_as_long_as_asked() {
        assert_eq!(shrunk((1280, 720), 912), (1280, 720));
        assert_eq!(shrunk((1920, 1080), 912), (960, 540));
        assert_eq!(shrunk((640, 480), 640), (640, 480));
        assert_eq!(shrunk((640, 480), 912), (640, 480));
        assert_eq!(shrunk((720, 1280), 912), (720, 1280));
        assert_eq!(shrunk((1080, 1920), 912), (540, 960));
        assert_eq!(shrunk((480, 640), 320), (240, 320));
        assert_eq!(shrunk((480, 640), 321), (480, 640));
        assert_eq!(shrinks_by((1920, 1080), 0), 1);
        assert_eq!(shrinks_by((1920, 1080), 1), 1024);
        assert_eq!(shrinks_by((0, 0), 640), 1);
    }
}
