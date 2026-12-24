const WHOLE: f32 = 255.0;
const UPRIGHT_ENOUGH: f32 = 1e-3;

#[derive(Clone, Debug)]
pub struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stripe {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub half: f32,
}

impl Canvas {
    pub fn filled(size: [u32; 2], [red, green, blue]: [u8; 3]) -> Self {
        let [width, height] = size.map(|side| side as usize);

        Self {
            width,
            height,
            pixels: [red, green, blue, u8::MAX].repeat(width * height),
        }
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn paint(&mut self, stripe: Stripe, ink: [u8; 3]) {
        let reach = stripe.half + 0.5;
        let ([ax, ay], [bx, by]) = (stripe.from, stripe.to);

        let Some(rows) = inside(ay.min(by) - reach, ay.max(by) + reach, self.height) else {
            return;
        };
        let (leftmost, rightmost) = (ax.min(bx) - reach, ax.max(bx) + reach);

        if inside(leftmost, rightmost, self.width).is_none() {
            return;
        }

        let (dx, dy) = (bx - ax, by - ay);

        let length = dx.hypot(dy);
        let (dx, dy) = if length > 0.0 {
            (dx / length, dy / length)
        } else {
            (1.0, 0.0)
        };
        let whole_within = (stripe.half - 0.5).max(0.0);
        let ink = ink.map(f32::from);

        for row in rows {
            #[allow(clippy::cast_precision_loss)]
            let y = row as f32 + 0.5 - ay;

            let (left, right) = if dy.abs() > UPRIGHT_ENOUGH {
                let middle = y.mul_add(dx / dy, ax);
                let aside = reach / dy.abs();

                (leftmost.max(middle - aside), rightmost.min(middle + aside))
            } else {
                (leftmost, rightmost)
            };

            let Some(columns) = inside(left, right, self.width) else {
                continue;
            };

            let begins = row * self.width;
            let line = &mut self.pixels[(begins + columns.start) * 4..(begins + columns.end) * 4];

            #[allow(clippy::cast_precision_loss)]
            let mut x = columns.start as f32 + 0.5 - ax;

            for pixel in line.as_chunks_mut::<4>().0 {
                let along = x.mul_add(dx, y * dy).clamp(0.0, length);
                let (off_x, off_y) = (along.mul_add(-dx, x), along.mul_add(-dy, y));

                let square = off_x.mul_add(off_x, off_y * off_y);

                if square < whole_within * whole_within {
                    cover(pixel, ink);
                } else if square < reach * reach {
                    blend(pixel, ink, (reach - square.sqrt()).min(1.0));
                }

                x += 1.0;
            }
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cover(pixel: &mut [u8; 4], ink: [f32; 3]) {
    for (channel, ink) in pixel.iter_mut().zip(ink) {
        *channel = ink as u8;
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn blend(pixel: &mut [u8; 4], ink: [f32; 3], share: f32) {
    for (channel, ink) in pixel.iter_mut().zip(ink) {
        let under = f32::from(*channel);

        *channel = (ink - under).mul_add(share, under + 0.5).min(WHOLE) as u8;
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn inside(from: f32, to: f32, whole: usize) -> Option<std::ops::Range<usize>> {
    let is_there = to > 0.0 && from < whole as f32;

    is_there
        .then(|| from.max(0.0) as usize..(to.ceil().min(whole as f32)) as usize)
        .filter(|range| !range.is_empty())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const PAPER: [u8; 3] = [0x10; 3];
    const INK: [u8; 3] = [0xf0, 0x80, 0x20];

    fn pixel(canvas: &Canvas, x: usize, y: usize) -> [u8; 3] {
        let at = (y * canvas.width + x) * 4;

        canvas.pixels[at..at + 3].try_into().unwrap()
    }

    #[test]
    fn a_line_covers_its_width_and_nothing_beside_it() {
        let mut canvas = Canvas::filled([20, 10], PAPER);

        canvas.paint(
            Stripe {
                from: [5.0, 5.0],
                to: [15.0, 5.0],
                half: 2.0,
            },
            INK,
        );

        assert_eq!(pixel(&canvas, 10, 5), INK);
        assert_eq!(pixel(&canvas, 10, 3), INK);
        assert_eq!(pixel(&canvas, 10, 1), PAPER);
        assert_eq!(pixel(&canvas, 10, 8), PAPER);
        assert_eq!(pixel(&canvas, 1, 5), PAPER);
        assert_eq!(pixel(&canvas, 18, 5), PAPER);
    }

    #[test]
    fn a_line_thinner_than_a_pixel_is_faint_and_not_gone() {
        let mut canvas = Canvas::filled([20, 10], PAPER);

        canvas.paint(
            Stripe {
                from: [2.0, 5.5],
                to: [18.0, 5.5],
                half: 0.25,
            },
            INK,
        );

        let [red, ..] = pixel(&canvas, 10, 5);

        assert!(red > 0x60 && red < 0xf0);
    }

    proptest! {
        #[test]
        fn no_line_is_painted_outside_or_without_an_end(
            ends in prop::array::uniform4(-1e7_f32..1e7),
            half in 0.0_f32..300.0,
        ) {
            let mut canvas = Canvas::filled([37, 23], PAPER);
            let [ax, ay, bx, by] = ends;

            canvas.paint(Stripe { from: [ax, ay], to: [bx, by], half }, INK);

            prop_assert!(canvas.pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == u8::MAX));
        }

        #[test]
        fn a_diagonal_covers_its_middle(
            [ax, ay, bx, by] in prop::array::uniform4(3.0_f32..30.0),
        ) {
            let mut canvas = Canvas::filled([33, 33], PAPER);

            canvas.paint(Stripe { from: [ax, ay], to: [bx, by], half: 1.5 }, INK);

            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let [x, y] = [f32::midpoint(ax, bx) as usize, f32::midpoint(ay, by) as usize];

            prop_assert_eq!(pixel(&canvas, x, y), INK);
        }
    }
}
