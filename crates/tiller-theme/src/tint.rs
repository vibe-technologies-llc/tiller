#[cfg(test)]
mod tests;

use crate::Colour;

const HUES: usize = 12;
const EVERY_NTH_PIXEL: usize = 3;
const SOLID: f32 = 128.0;
const TELLS_A_COLOUR: f32 = 40.0;
const LEAST_SHARE_IN_COLOUR: f32 = 0.04;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channels {
    Bgra,
    Rgba,
}

#[derive(Clone, Copy, Default)]
struct Hue {
    sums: [f32; 3],
    weight: f32,
}

#[must_use]
pub fn main_colour(pixels: &[u8], channels: Channels) -> Option<Colour> {
    let mut hues = [Hue::default(); HUES];
    let (mut opaque, mut coloured) = (0.0, 0.0);

    for pixel in pixels.as_chunks::<4>().0.iter().step_by(EVERY_NTH_PIXEL) {
        let ([red, green, blue], alpha) = channels.read(*pixel);

        let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));

        if alpha < SOLID {
            continue;
        }

        opaque += 1.0;

        let colour = most - least;

        if colour < TELLS_A_COLOUR {
            continue;
        }

        let sixths = if most.total_cmp(&red).is_eq() {
            ((green - blue) / colour).rem_euclid(6.0)
        } else if most.total_cmp(&green).is_eq() {
            (blue - red) / colour + 2.0
        } else {
            (red - green) / colour + 4.0
        };

        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            clippy::cast_sign_loss
        )]
        let place = (sixths / 6.0 * HUES as f32) as usize % HUES;

        hues[place].take([red, green, blue], colour);
        coloured += 1.0;
    }

    if coloured < opaque * LEAST_SHARE_IN_COLOUR || coloured == 0.0 {
        return None;
    }

    hues.iter()
        .max_by(|one, other| one.weight.total_cmp(&other.weight))
        .map(Hue::colour)
}

impl Channels {
    fn read(self, pixel: [u8; 4]) -> ([f32; 3], f32) {
        let [first, green, third, alpha] = pixel.map(f32::from);

        let (red, blue) = match self {
            Self::Bgra => (third, first),
            Self::Rgba => (first, third),
        };

        ([red, green, blue], alpha)
    }
}

impl Hue {
    fn take(&mut self, colour: [f32; 3], weight: f32) {
        for (sum, channel) in self.sums.iter_mut().zip(colour) {
            *sum += channel * weight;
        }

        self.weight += weight;
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn colour(&self) -> Colour {
        let [red, green, blue] = self
            .sums
            .map(|sum| (sum / self.weight.max(1.0)).clamp(0.0, 255.0) as u8);

        Colour { red, green, blue }
    }
}
