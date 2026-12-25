use tiller_link::{ChannelOrder, Colours, Painted};

use super::{PictureTrouble, pixels::Pixels};

#[derive(Default)]
pub struct Video(tiller_link::Video);

impl Video {
    pub fn take(&mut self, piece: &[u8]) -> Result<(), PictureTrouble> {
        self.0.take(piece).map_err(PictureTrouble::UnknownVideo)
    }

    pub fn take_units(&mut self, picture: &[u8]) -> Result<(), PictureTrouble> {
        self.0
            .take_units(picture)
            .map_err(PictureTrouble::UnknownVideo)
    }

    pub fn develop(&mut self, times: impl FnOnce((usize, usize)) -> usize) -> Option<Pixels> {
        let (frame, tags) = self.0.take_newest()?;

        let Painted {
            width,
            height,
            bytes,
        } = Colours::tagged(tags).paint(
            &frame,
            times((frame.width, frame.height)),
            ChannelOrder::Bgra,
        );

        self.0.recycle(frame);
        Some(Pixels::new(width, height, bytes))
    }
}

#[cfg(test)]
mod tests;
