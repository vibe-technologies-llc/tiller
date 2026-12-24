use std::sync::Arc;

use super::{Colouring, DecodedFile, LegendKey, PaintedArea, ViewerCamera, ViewerInks};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Printed {
    #[default]
    Whole,
    UpTo(u64),
    Nothing,
}

#[derive(Clone, Debug)]
pub struct ViewerScene {
    pub(super) file: Arc<DecodedFile>,
    pub(super) layer: usize,
    pub(super) printed: Printed,
    pub(super) nozzle: Option<[f64; 3]>,
    pub(super) bed: Option<[[f64; 2]; 2]>,
    pub(super) colouring: Colouring,
    pub(super) alone: Option<LegendKey>,
    pub(super) shows_moves: bool,
    pub(super) camera: ViewerCamera,
    pub(super) inks: ViewerInks,
    pub(super) area: PaintedArea,
    pub(super) pixels_for_one: f64,
    pub(super) is_led_by_hand: bool,
}

impl PartialEq for ViewerScene {
    fn eq(&self, other: &Self) -> bool {
        self.has_the_ground_of(other)
            && self.printed == other.printed
            && self.nozzle == other.nozzle
            && self.shows_moves == other.shows_moves
    }
}

impl ViewerScene {
    pub(super) fn has_the_ground_of(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.file, &other.file)
            && self.layer == other.layer
            && self.bed == other.bed
            && self.colouring == other.colouring
            && self.alone == other.alone
            && self.camera == other.camera
            && self.inks == other.inks
            && self.size() == other.size()
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn size(&self) -> [u32; 2] {
        [self.area.width, self.area.height]
            .map(|side| (side * self.pixels_for_one).round().clamp(1.0, 8192.0) as u32)
    }
}
