use std::{sync::Arc, time::Duration};

use gpui::{ImageFrame, RenderImage};
use tiller_client::CameraTurn;
use tiller_protocol::calls::webcams::Rotation;

pub const BYTES_A_PIXEL: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    width: usize,
    height: usize,
    bgra: Vec<u8>,
}

impl Pixels {
    pub fn new(width: usize, height: usize, bgra: Vec<u8>) -> Self {
        Self {
            width,
            height,
            bgra,
        }
    }

    pub fn shrunk(width: usize, height: usize, bgra: &[u8], times: usize) -> Self {
        let (narrow, low) = (width / times, height / times);
        let line = width * BYTES_A_PIXEL;
        let parts = u32::try_from(times * times).unwrap_or(1);

        let mut small = Vec::with_capacity(narrow * low * BYTES_A_PIXEL);
        let mut sums = vec![[0_u32; BYTES_A_PIXEL]; narrow];

        for lines in bgra.chunks_exact(line * times).take(low) {
            sums.fill([0; BYTES_A_PIXEL]);

            for line in lines.chunks_exact(line) {
                for (sum, group) in sums
                    .iter_mut()
                    .zip(line.chunks_exact(times * BYTES_A_PIXEL))
                {
                    for pixel in group.as_chunks::<BYTES_A_PIXEL>().0 {
                        for (sum, part) in sum.iter_mut().zip(pixel) {
                            *sum += u32::from(*part);
                        }
                    }
                }
            }

            small.extend(sums.iter().flatten().map(|sum| byte(sum / parts)));
        }

        Self::new(narrow, low, small)
    }

    pub fn turned(self, turn: CameraTurn) -> Self {
        if turn == CameraTurn::default() {
            return self;
        }

        let (width, height) = if turn.is_sideways() {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let source = self.bgra.as_chunks::<BYTES_A_PIXEL>().0;

        let first = self.source_of(turn, [0, 0]);
        let across = self.source_of(turn, [1, 0]).wrapping_sub(first);
        let down = self.source_of(turn, [0, 1]).wrapping_sub(first);
        let mut bgra = vec![0; self.bgra.len()];

        for (line, turned) in bgra
            .chunks_exact_mut((width * BYTES_A_PIXEL).max(1))
            .enumerate()
        {
            let mut from = first.wrapping_add(down.wrapping_mul(line));

            for pixel in turned.as_chunks_mut::<BYTES_A_PIXEL>().0 {
                *pixel = source[from];
                from = from.wrapping_add(across);
            }
        }

        Self::new(width, height, bgra)
    }

    fn source_of(&self, turn: CameraTurn, [across, down]: [usize; 2]) -> usize {
        let from_the_end = |length: usize, at: usize| length.wrapping_sub(1).wrapping_sub(at);
        let (width, height) = if turn.is_sideways() {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };

        let across = if turn.is_mirrored_across {
            from_the_end(width, across)
        } else {
            across
        };
        let down = if turn.is_mirrored_down {
            from_the_end(height, down)
        } else {
            down
        };

        let (across, down) = match turn.rotation {
            Rotation::Upright => (across, down),
            Rotation::Clockwise => (down, from_the_end(self.height, across)),

            Rotation::UpsideDown => (
                from_the_end(self.width, across),
                from_the_end(self.height, down),
            ),

            Rotation::CounterClockwise => (from_the_end(self.width, down), across),
        };

        down.wrapping_mul(self.width).wrapping_add(across)
    }

    pub fn into_image(self) -> Option<Arc<RenderImage>> {
        let frame = ImageFrame::from_bgra(
            u32::try_from(self.width).ok()?,
            u32::try_from(self.height).ok()?,
            self.bgra,
            Duration::ZERO,
        )
        .ok()?;

        Some(Arc::new(RenderImage::from_frames([frame])))
    }
}

pub fn byte(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(lines: &[&str]) -> Pixels {
        let bgra = lines
            .iter()
            .flat_map(|line| line.bytes())
            .flat_map(|letter| [letter, letter, letter, u8::MAX])
            .collect();

        Pixels::new(lines[0].len(), lines.len(), bgra)
    }

    fn turned(rotation: Rotation, is_mirrored_across: bool, is_mirrored_down: bool) -> Vec<String> {
        let turned = picture(&["ab", "cd", "ef"]).turned(CameraTurn {
            rotation,
            is_mirrored_across,
            is_mirrored_down,
        });

        turned
            .bgra
            .chunks(turned.width * BYTES_A_PIXEL)
            .map(|line| {
                line.iter()
                    .step_by(4)
                    .map(|letter| char::from(*letter))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_picture_is_turned_first_and_mirrored_after() {
        assert_eq!(turned(Rotation::Upright, false, false), ["ab", "cd", "ef"]);
        assert_eq!(turned(Rotation::Clockwise, false, false), ["eca", "fdb"]);
        assert_eq!(
            turned(Rotation::UpsideDown, false, false),
            ["fe", "dc", "ba"]
        );
        assert_eq!(
            turned(Rotation::CounterClockwise, false, false),
            ["bdf", "ace"]
        );

        assert_eq!(turned(Rotation::Upright, true, false), ["ba", "dc", "fe"]);
        assert_eq!(turned(Rotation::Upright, false, true), ["ef", "cd", "ab"]);
        assert_eq!(turned(Rotation::Clockwise, true, false), ["ace", "bdf"]);
        assert_eq!(turned(Rotation::Clockwise, false, true), ["fdb", "eca"]);
    }

    #[test]
    fn a_picture_that_is_shrunk_keeps_the_middle_of_what_it_puts_together() {
        let light = [200, 100, 0, 255];
        let dark = [0, 100, 40, 255];

        let line = [light, dark, light, light, light].concat();
        let bgra = [line.clone(), line.clone(), line].concat();

        assert_eq!(
            Pixels::shrunk(5, 3, &bgra, 2),
            Pixels::new(2, 1, [[100, 100, 20, 255], light].concat())
        );
    }
}
