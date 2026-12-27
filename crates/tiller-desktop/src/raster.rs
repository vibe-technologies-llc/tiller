use gpui::{ImageDecodeLimits, ImageDecoder, ImageFormat, RenderImage};
use tiller_client::LONGEST_SIDE;
use tiller_theme::Colour;

const BYTES_A_PIXEL: u64 = 4;
const LARGEST_WHEN_DRAWN: u64 = LONGEST_SIDE as u64 * LONGEST_SIDE as u64 * BYTES_A_PIXEL;
const HUES: usize = 12;
const EVERY_NTH_PIXEL: usize = 3;
const SOLID: f32 = 128.0;
const TELLS_A_COLOUR: f32 = 40.0;
const LEAST_SHARE_IN_COLOUR: f32 = 0.04;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG: &[u8] = b"\xff\xd8\xff";

#[derive(Clone, Copy, Default)]
struct Hue {
    sums: [f32; 3],
    weight: f32,
}

pub fn decoded(bytes: &[u8], decoder: &dyn ImageDecoder) -> Option<RenderImage> {
    let limits = ImageDecodeLimits {
        max_image_bytes: LARGEST_WHEN_DRAWN,
        max_frame_bytes: LARGEST_WHEN_DRAWN,
    };

    decoder
        .decode(bytes, Some(&format_of(bytes)?), limits)
        .ok()
        .flatten()
}

pub fn main_colour(pixels: &[u8]) -> Option<Colour> {
    let mut hues = [Hue::default(); HUES];
    let (mut opaque, mut coloured) = (0.0, 0.0);

    for pixel in pixels.as_chunks::<4>().0.iter().step_by(EVERY_NTH_PIXEL) {
        let [blue, green, red, alpha] = pixel.map(f32::from);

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

fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(PNG) {
        Some(ImageFormat::PNG)
    } else if bytes.starts_with(JPEG) {
        Some(ImageFormat::JPEG)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_png_and_a_jpeg_are_taken_for_a_picture() {
        assert_eq!(format_of(b"\x89PNG\r\n\x1a\n..."), Some(ImageFormat::PNG));
        assert_eq!(format_of(b"\xff\xd8\xff\xe0..."), Some(ImageFormat::JPEG));
        assert_eq!(format_of(b"<svg onload=\"...\">"), None);
        assert_eq!(format_of(b""), None);
    }

    fn picture(colours: &[([u8; 3], usize)]) -> Vec<u8> {
        colours
            .iter()
            .flat_map(|([red, green, blue], count)| {
                [*blue, *green, *red, 255].repeat(count * EVERY_NTH_PIXEL)
            })
            .collect()
    }

    #[test]
    fn the_colour_most_of_a_picture_is_made_of_stands_for_it() {
        let orange_on_grey =
            picture(&[([60, 60, 60], 80), ([230, 120, 20], 20), ([20, 60, 200], 5)]);

        assert_eq!(
            main_colour(&orange_on_grey),
            Some(Colour {
                red: 230,
                green: 120,
                blue: 20
            })
        );
    }

    #[test]
    fn a_grey_or_empty_picture_has_no_colour_of_its_own() {
        assert_eq!(main_colour(&picture(&[([90, 92, 91], 50)])), None);
        assert_eq!(main_colour(&[0; 400]), None);
        assert_eq!(main_colour(&[]), None);
    }
}
