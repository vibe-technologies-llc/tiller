use gpui::{Bounds, Pixels, Point, ShapedLine, px, size};
use tiller_client::Thumb;

pub const ROW: Pixels = px(20.0);
pub const TRACK: Pixels = px(14.0);
const THUMB: Pixels = px(8.0);
const SHORTEST_THUMB: Pixels = px(24.0);
const BESIDE_THE_THUMB: Pixels = px(3.0);

pub struct Painted {
    pub bounds: Bounds<Pixels>,
    pub left: Pixels,
    pub rows: Vec<PaintedRow>,
    pub caret: Option<Bounds<Pixels>>,
    pub composed: Option<Bounds<Pixels>>,
    pub thumb: Option<Thumb>,
}

pub struct PaintedRow {
    pub index: usize,
    pub top: Pixels,
    pub written: Written,
}

pub struct Written {
    pub line: ShapedLine,
    pub starts_at: usize,
    pub begins: Pixels,
    pub whole: Pixels,
    pub stride: Option<Pixels>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub row: usize,
    pub byte: usize,
}

#[allow(clippy::cast_possible_truncation)]
pub fn length(pixels: f64) -> Pixels {
    px(pixels as f32)
}

#[allow(clippy::cast_precision_loss)]
pub fn times(stride: Pixels, count: usize) -> Pixels {
    stride * count as f32
}

impl Written {
    pub fn x_of(&self, byte: usize) -> Pixels {
        match self.stride {
            Some(stride) => times(stride, byte),
            None => self.begins + self.line.x_for_index(byte - self.starts_at),
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn byte_at(&self, x: Pixels) -> usize {
        match self.stride {
            Some(stride) => {
                let last = (self.whole / stride).round() as usize;

                ((x / stride).round().max(0.0) as usize).min(last)
            }

            None => self.starts_at + self.line.closest_index_for_x(x - self.begins),
        }
    }
}

impl Painted {
    pub fn hit(&self, at: Point<Pixels>) -> Option<Hit> {
        let last = self.rows.len().checked_sub(1)?;
        let row = self
            .rows
            .iter()
            .position(|row| at.y < row.top + ROW)
            .unwrap_or(last);
        let row = &self.rows[row];

        Some(Hit {
            row: row.index,
            byte: row.written.byte_at(at.x - self.left),
        })
    }

    #[cfg(test)]
    pub fn place_of(&self, row: usize, byte: usize) -> Option<Point<Pixels>> {
        let row = self.rows.iter().find(|known| known.index == row)?;

        Some(Point {
            x: self.left + row.written.x_of(byte) + px(1.0),
            y: row.top + ROW / 2.0,
        })
    }

    pub fn track(&self) -> Bounds<Pixels> {
        track_of(self.bounds)
    }

    pub fn is_on_the_track(&self, at: Point<Pixels>) -> bool {
        self.thumb.is_some() && self.track().contains(&at)
    }

    pub fn share_of_the_track(&self, at: Point<Pixels>) -> f64 {
        f64::from((at.y - self.bounds.top()) / self.bounds.size.height)
    }
}

pub fn track_of(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    Bounds::new(
        Point {
            x: bounds.right() - TRACK,
            y: bounds.top(),
        },
        size(TRACK, bounds.size.height),
    )
}

pub fn thumb_within(track: Bounds<Pixels>, thumb: Thumb) -> Bounds<Pixels> {
    let height = track.size.height;
    let long = (height * length(thumb.length).as_f32())
        .max(SHORTEST_THUMB)
        .min(height);

    let from = (height * length(thumb.from).as_f32()).min(height - long);

    Bounds::new(
        Point {
            x: track.right() - BESIDE_THE_THUMB - THUMB,
            y: track.top() + from,
        },
        size(THUMB, long),
    )
}
