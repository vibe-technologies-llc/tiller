use std::{ops::ControlFlow, sync::Arc};

use gpui::ImageDecoder;
use tiller_link::{Audience, LinkError, Piece};

use super::{PictureTrouble, Stage, video::Video};
use crate::raster::decoded;

const MOST_UNREADABLE: usize = 5;

pub struct Developing {
    stage: Stage,
    decoder: Arc<dyn ImageDecoder>,
    video: Video,
    picture: Option<Vec<u8>>,
    unreadable: usize,
}

impl Developing {
    pub fn new(stage: Stage, decoder: Arc<dyn ImageDecoder>) -> Self {
        Self {
            stage,
            decoder,
            video: Video::default(),
            picture: None,
            unreadable: 0,
        }
    }

    fn develop_a_picture(&mut self, bytes: &[u8]) -> ControlFlow<()> {
        if let Some(image) = decoded(bytes, &*self.decoder) {
            self.unreadable = 0;
            return self.stage.show_an_image(image);
        }

        self.unreadable += 1;

        if self.unreadable < MOST_UNREADABLE {
            return ControlFlow::Continue(());
        }

        self.stage.is_over(PictureTrouble::NoPicture);
        ControlFlow::Break(())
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

        match taken {
            Ok(()) => ControlFlow::Continue(()),

            Err(why) => {
                self.stage.is_over(why);
                ControlFlow::Break(())
            }
        }
    }

    fn is_up_to_date(&mut self) -> ControlFlow<()> {
        if let Some(bytes) = self.picture.take() {
            self.develop_a_picture(&bytes)?;
        }

        let wish = self.stage.wish();

        self.video
            .develop(|size| wish.shrinks_by(size))
            .map_or(ControlFlow::Continue(()), |pixels| self.stage.show(pixels))
    }

    fn is_over(&mut self, why: LinkError) {
        self.stage.is_over(why.into());
    }
}
