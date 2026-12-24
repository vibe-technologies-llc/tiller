mod colours;
mod developing;
mod feeds;
mod mp4;
mod pixels;
mod stage;
#[cfg(test)]
pub mod test_pictures;
mod trouble;
mod video;

use self::developing::Developing;
pub use self::{
    feeds::{follow, take_a_still},
    stage::{Shot, Stage, Wish, stage},
    trouble::PictureTrouble,
};
