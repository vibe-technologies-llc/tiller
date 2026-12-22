use std::io::Cursor;

use png::{ColorType, Decoder, Limits, Transformations};

use crate::{
    ImageFormat, Thumbnail,
    image::{MOST_CONVERTED_PIXELS, encode_png},
};

const SIDE: usize = 32;
const MOST_DECODER_MEMORY: usize = 16 * 1024 * 1024;

struct Pixels {
    width: usize,
    height: usize,
    channels: usize,
    samples: Vec<u8>,
}

impl Pixels {
    fn decode(png: &[u8], width: u32, height: u32) -> Option<Self> {
        let limits = Limits {
            bytes: MOST_DECODER_MEMORY,
        };
        let mut decoder = Decoder::new_with_limits(Cursor::new(png), limits);

        decoder.set_transformations(Transformations::normalize_to_color8());

        let mut reader = decoder.read_info().ok()?;

        let mut samples = vec![0; reader.output_buffer_size()?];

        let frame = reader.next_frame(&mut samples).ok()?;

        if (frame.width, frame.height) != (width, height) {
            return None;
        }

        Some(Self {
            width: usize::try_from(width).ok()?,
            height: usize::try_from(height).ok()?,
            channels: frame.color_type.samples(),
            samples,
        })
    }

    fn rgba_at(&self, x: usize, y: usize) -> [u32; 4] {
        let start = (y * self.width + x) * self.channels;

        let [red, green, blue, alpha] = match self.samples[start..start + self.channels] {
            [grey] => [grey, grey, grey, u8::MAX],
            [grey, alpha] => [grey, grey, grey, alpha],
            [red, green, blue] => [red, green, blue, u8::MAX],
            [red, green, blue, alpha] => [red, green, blue, alpha],
            _ => [0; 4],
        };

        [red, green, blue, alpha].map(u32::from)
    }

    fn average(&self, across: (usize, usize), down: (usize, usize)) -> [u8; 4] {
        let mut colours = [0_u64; 3];
        let mut opacity = 0_u64;
        let mut count = 0_u64;

        for y in down.0..down.1 {
            for x in across.0..across.1 {
                let [red, green, blue, alpha] = self.rgba_at(x, y);

                for (sum, colour) in colours.iter_mut().zip([red, green, blue]) {
                    *sum += u64::from(colour * alpha);
                }

                opacity += u64::from(alpha);
                count += 1;
            }
        }

        let share = |sum: u64, of: u64| {
            sum.checked_div(of)
                .and_then(|share| u8::try_from(share).ok())
                .unwrap_or_default()
        };
        let [red, green, blue] = colours.map(|sum| share(sum, opacity));

        [red, green, blue, share(opacity, count)]
    }
}

pub fn miniature_of(thumbnails: &[Thumbnail]) -> Option<Thumbnail> {
    let is_small = |thumbnail: &Thumbnail| {
        [thumbnail.width, thumbnail.height].map(usize::try_from) == [Ok(SIDE); 2]
    };

    if thumbnails.iter().any(is_small) {
        return None;
    }

    let largest = thumbnails
        .iter()
        .filter(|thumbnail| {
            thumbnail.format == ImageFormat::Png
                && thumbnail.width * thumbnail.height <= MOST_CONVERTED_PIXELS
        })
        .max_by_key(|thumbnail| thumbnail.width * thumbnail.height)?;

    shrink(&Pixels::decode(
        &largest.bytes,
        largest.width,
        largest.height,
    )?)
}

fn shrink(pixels: &Pixels) -> Option<Thumbnail> {
    let longest = pixels.width.max(pixels.height).max(SIDE);
    let [width, height] = [pixels.width, pixels.height].map(|side| (side * SIDE / longest).max(1));

    let [left, top] = [width, height].map(|side| (SIDE - side) / 2);

    let covered = |target: usize, from: usize, to: usize| {
        let start = target * from / to;

        (start, ((target + 1) * from / to).max(start + 1))
    };

    let mut small = vec![0; SIDE * SIDE * 4];

    for y in 0..height {
        for x in 0..width {
            let colour = pixels.average(
                covered(x, pixels.width, width),
                covered(y, pixels.height, height),
            );
            let start = ((top + y) * SIDE + left + x) * 4;

            small[start..start + 4].copy_from_slice(&colour);
        }
    }

    let side = u32::try_from(SIDE).ok()?;

    Some(Thumbnail {
        format: ImageFormat::Png,
        width: side,
        height: side,
        bytes: encode_png(side, side, ColorType::Rgba, &small)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const NOTHING: [u8; 4] = [0; 4];

    fn png(width: u32, height: u32, colours: ColorType, pixel: &[u8]) -> Thumbnail {
        let count = usize::try_from(width * height).unwrap();

        Thumbnail {
            format: ImageFormat::Png,
            width,
            height,
            bytes: encode_png(width, height, colours, &pixel.repeat(count)).unwrap(),
        }
    }

    fn pixels_of(thumbnail: &Thumbnail) -> Vec<[u8; 4]> {
        let pixels = Pixels::decode(&thumbnail.bytes, thumbnail.width, thumbnail.height).unwrap();

        pixels.samples.as_chunks().0.to_vec()
    }

    #[test]
    fn a_wide_image_is_shrunk_into_the_middle_of_a_square() {
        let small = miniature_of(&[
            png(16, 16, ColorType::Rgb, &[0, 255, 0]),
            png(400, 200, ColorType::Rgb, &[255, 0, 0]),
        ])
        .unwrap();

        let pixels = pixels_of(&small);

        assert_eq!((small.width, small.height), (32, 32));
        assert!(pixels[..8 * 32].iter().all(|pixel| *pixel == NOTHING));
        assert!(pixels[8 * 32..24 * 32].iter().all(|pixel| *pixel == RED));
        assert!(pixels[24 * 32..].iter().all(|pixel| *pixel == NOTHING));
    }

    #[test]
    fn a_tiny_image_is_not_blown_up_and_every_kind_of_png_is_read() {
        for (colours, pixel, seen) in [
            (ColorType::Grayscale, vec![7], [7, 7, 7, 255]),
            (ColorType::GrayscaleAlpha, vec![7, 128], [7, 7, 7, 128]),
            (ColorType::Rgba, vec![1, 2, 3, 4], [1, 2, 3, 4]),
        ] {
            let small = miniature_of(&[png(2, 2, colours, &pixel)]).unwrap();

            let pixels = pixels_of(&small);

            assert_eq!(pixels[15 * 32 + 15], seen);
            assert_eq!(pixels.iter().filter(|pixel| **pixel != NOTHING).count(), 4);
        }
    }

    #[test]
    fn none_is_made_where_there_is_one_or_nothing_to_make_it_from() {
        let mut broken = png(64, 64, ColorType::Rgb, &[1, 2, 3]);
        let small = png(32, 32, ColorType::Rgb, &[1, 2, 3]);
        let large = png(64, 64, ColorType::Rgb, &[1, 2, 3]);

        broken.bytes.truncate(60);

        assert_eq!(miniature_of(&[large, small]), None);
        assert_eq!(miniature_of(&[broken]), None);
        assert_eq!(miniature_of(&[]), None);
    }
}
