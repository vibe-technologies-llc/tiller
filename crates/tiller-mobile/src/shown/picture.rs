use std::fmt::{self, Debug, Formatter};

use tiller_client::{Hue, PaintedArea, ViewerInks};

use crate::{MobileError, connection::PictureWish};

const LONGEST_SIDE: u32 = 4096;
const MOST_PIXELS: u64 = 4096 * 2048;
const HIGHEST_DENSITY: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PrinterPictureArea {
    pub width_pixels: u32,
    pub height_pixels: u32,
    pub density: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PrinterViewerColours {
    pub panel: String,
    pub border: String,
    pub muted: String,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct ShownViewerPicture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub is_whole: bool,
}

impl Debug for ShownViewerPicture {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShownViewerPicture")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("is_whole", &self.is_whole)
            .finish_non_exhaustive()
    }
}

impl PrinterPictureArea {
    pub(crate) fn wish(self, colours: &PrinterViewerColours) -> Result<PictureWish, MobileError> {
        let Self {
            width_pixels: width,
            height_pixels: height,
            density,
        } = self;

        let has_sides = [width, height]
            .iter()
            .all(|side| (1..=LONGEST_SIDE).contains(side));

        if !has_sides || u64::from(width) * u64::from(height) > MOST_PIXELS {
            return Err(MobileError::NotAPictureSize { width, height });
        }

        if !(density.is_finite() && density > 0.0 && density <= HIGHEST_DENSITY) {
            return Err(MobileError::NotANumber);
        }

        let density = density.max(1.0);

        Ok(PictureWish {
            area: PaintedArea {
                width: f64::from(width) / density,
                height: f64::from(height) / density,
            },
            density,
            inks: colours.inks()?,
        })
    }
}

impl PrinterViewerColours {
    fn inks(&self) -> Result<ViewerInks, MobileError> {
        let hue = |colour: &String| {
            Hue::from_css(colour).ok_or_else(|| MobileError::NotAColour {
                colour: colour.clone(),
            })
        };

        Ok(ViewerInks::on(
            hue(&self.panel)?,
            hue(&self.border)?,
            hue(&self.muted)?,
            hue(&self.text)?,
        ))
    }
}
