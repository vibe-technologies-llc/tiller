use rusty_h264_common::YuvFrame;

use super::ColourTags;

pub const BYTES_A_PIXEL: usize = 4;

const FRACTION: i32 = 16;
const GREY: i32 = 128;
const HALF: i32 = 1 << (FRACTION - 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    darkest: i32,
    light: i32,
    red_of_v: i32,
    green_of_u: i32,
    green_of_v: i32,
    blue_of_u: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelOrder {
    Bgra,
    Rgba,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painted {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matrix {
    Bt601,
    Bt709,
    Bt2020,
}

struct Plane<'a> {
    samples: &'a [u8],
    width: usize,
    times: usize,
}

impl Default for Colours {
    fn default() -> Self {
        Self::new(Matrix::Bt709, false)
    }
}

impl Matrix {
    pub fn numbered(number: u16) -> Self {
        match number {
            5 | 6 => Self::Bt601,
            9 | 10 => Self::Bt2020,
            _ => Self::Bt709,
        }
    }

    fn weights(self) -> (f64, f64) {
        match self {
            Self::Bt601 => (0.299, 0.114),
            Self::Bt709 => (0.2126, 0.0722),
            Self::Bt2020 => (0.2627, 0.0593),
        }
    }
}

impl Colours {
    pub fn new(matrix: Matrix, is_full_range: bool) -> Self {
        let (red, blue) = matrix.weights();

        let green = 1.0 - red - blue;
        let (darkest, light, colour) = if is_full_range {
            (0, 1.0, 1.0)
        } else {
            (16, 255.0 / 219.0, 255.0 / 224.0)
        };

        let red_of_v = 2.0 * (1.0 - red) * colour;
        let blue_of_u = 2.0 * (1.0 - blue) * colour;

        Self {
            darkest,
            light: fixed(light),
            red_of_v: fixed(red_of_v),
            green_of_u: fixed(blue_of_u * blue / green),
            green_of_v: fixed(red_of_v * red / green),
            blue_of_u: fixed(blue_of_u),
        }
    }

    pub fn tagged(tags: ColourTags) -> Self {
        Self::new(Matrix::numbered(tags.matrix), tags.is_full_range)
    }

    pub fn paint(self, frame: &YuvFrame, times: usize, order: ChannelOrder) -> Painted {
        let (width, height) = (frame.width / times, frame.height / times);
        let light = Plane {
            samples: &frame.y,
            width: frame.width,
            times,
        };
        let [blueness, redness] = [&frame.u, &frame.v].map(|samples| Plane {
            samples,
            width: frame.width / 2,
            times: times.div_ceil(2),
        });
        let is_whole = times == 1;

        let mut bytes = vec![0; width * height * BYTES_A_PIXEL];
        let [mut ys, mut us, mut vs] = [(); 3].map(|()| vec![0; width]);

        for (line, painted) in bytes
            .chunks_exact_mut((width * BYTES_A_PIXEL).max(1))
            .enumerate()
        {
            light.line(line, &mut ys);

            if is_whole && line % 2 == 0 {
                blueness.doubled(line / 2, &mut us);
                redness.doubled(line / 2, &mut vs);
            } else if !is_whole {
                blueness.line(line, &mut us);
                redness.line(line, &mut vs);
            }

            let samples = ys.iter().zip(&us).zip(&vs);

            for (pixel, ((y, u), v)) in painted.as_chunks_mut().0.iter_mut().zip(samples) {
                *pixel = self.pixel(*y, *u, *v);
            }
        }

        if order == ChannelOrder::Rgba {
            for pixel in bytes.as_chunks_mut::<BYTES_A_PIXEL>().0 {
                pixel.swap(0, 2);
            }
        }

        Painted {
            width,
            height,
            bytes,
        }
    }

    fn pixel(self, y: u8, u: u8, v: u8) -> [u8; BYTES_A_PIXEL] {
        let light = (i32::from(y) - self.darkest) * self.light + HALF;
        let (u, v) = (i32::from(u) - GREY, i32::from(v) - GREY);

        [
            shade(light + u * self.blue_of_u),
            shade(light - u * self.green_of_u - v * self.green_of_v),
            shade(light + v * self.red_of_v),
            u8::MAX,
        ]
    }
}

impl Plane<'_> {
    fn line(&self, line: usize, into: &mut [u8]) {
        let of_one = |line: usize| {
            self.samples
                .get(line * self.width..)
                .unwrap_or_default()
                .iter()
        };

        match self.times {
            1 => {
                for (to, from) in into.iter_mut().zip(of_one(line)) {
                    *to = *from;
                }
            }

            times => {
                let top = line * times;
                let parts = u32::try_from(times * times).unwrap_or(1);

                for (column, to) in into.iter_mut().enumerate() {
                    let sum: u32 = (top..top + times)
                        .map(|line| {
                            let from = line * self.width + column * times;

                            self.samples
                                .get(from..from + times)
                                .unwrap_or_default()
                                .iter()
                                .map(|sample| u32::from(*sample))
                                .sum::<u32>()
                        })
                        .sum();

                    *to = byte(sum / parts);
                }
            }
        }
    }

    fn doubled(&self, line: usize, into: &mut [u8]) {
        let from = self.samples.get(line * self.width..).unwrap_or_default();

        for (two, sample) in into.chunks_mut(2).zip(from) {
            two.fill(*sample);
        }
    }
}

fn byte(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

#[allow(clippy::cast_possible_truncation)]
fn fixed(factor: f64) -> i32 {
    (factor * f64::from(1 << FRACTION)).round() as i32
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn shade(value: i32) -> u8 {
    (value >> FRACTION).clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn even(width: usize, height: usize, [y, u, v]: [u8; 3]) -> YuvFrame {
        YuvFrame {
            width,
            height,
            y: vec![y; width * height],
            u: vec![u; width * height / 4],
            v: vec![v; width * height / 4],
        }
    }

    fn painted(colours: Colours, sample: [u8; 3]) -> [u8; 3] {
        let [blue, green, red, _] = colours.pixel(sample[0], sample[1], sample[2]);

        [red, green, blue]
    }

    #[test]
    fn black_white_and_red_come_out_as_such_in_every_matrix_and_range() {
        for (colours, black, white, red) in [
            (
                Colours::default(),
                [16, 128, 128],
                [235, 128, 128],
                [63, 102, 240],
            ),
            (
                Colours::new(Matrix::Bt601, false),
                [16, 128, 128],
                [235, 128, 128],
                [81, 90, 240],
            ),
            (
                Colours::new(Matrix::Bt601, true),
                [0, 128, 128],
                [255, 128, 128],
                [76, 85, 255],
            ),
        ] {
            assert_eq!(painted(colours, black), [0, 0, 0]);
            assert_eq!(painted(colours, white), [255, 255, 255]);

            let [r, g, b] = painted(colours, red);

            assert!(r >= 253 && g <= 2 && b <= 2, "{r} {g} {b}");
        }
    }

    #[test]
    fn a_frame_is_painted_whole_or_smaller_by_two_and_four_in_the_same_colours() {
        let frame = even(16, 8, [63, 102, 240]);
        let pixel = Colours::default().pixel(63, 102, 240);

        for times in [1, 2, 4] {
            let (width, height) = (16 / times, 8 / times);

            assert_eq!(
                Colours::default().paint(&frame, times, ChannelOrder::Bgra),
                Painted {
                    width,
                    height,
                    bytes: pixel.repeat(width * height),
                },
                "{times}"
            );
        }
    }

    #[test]
    fn each_colour_stands_over_the_four_pixels_it_belongs_to() {
        let mut frame = even(4, 4, [128, 128, 128]);

        frame.v[1] = 240;

        let painted = Colours::default().paint(&frame, 1, ChannelOrder::Bgra);
        let grey = Colours::default().pixel(128, 128, 128);
        let red = Colours::default().pixel(128, 128, 240);

        let coloured = [grey, grey, red, red].concat();
        let plain = [grey; 4].concat();

        assert_eq!(
            painted,
            Painted {
                width: 4,
                height: 4,
                bytes: [coloured.clone(), coloured, plain.clone(), plain].concat(),
            }
        );
    }

    #[test]
    fn the_channels_come_out_in_the_order_asked_for() {
        let frame = even(2, 2, [63, 102, 240]);
        let [blue, green, red, alpha] = Colours::default().pixel(63, 102, 240);

        let painted = Colours::default().paint(&frame, 1, ChannelOrder::Rgba);

        assert_eq!(painted.bytes, [red, green, blue, alpha].repeat(4));
    }
}
