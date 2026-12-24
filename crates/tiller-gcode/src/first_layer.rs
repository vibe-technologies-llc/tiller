use crate::{Bounds, motion::Stroke, outline::Outline};

const SAME_HEIGHT: f64 = 1e-4;
const THINNER_THAN_A_PART: f64 = 5.0;
const MOST_SKIRT_POINTS: usize = 4096;
const CLEAR_OF_THE_PART: f64 = 1.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feature {
    #[default]
    Part,
    BrimOrSupport,
    PrimeTower,
    Skirt,
    StartCode,
}

impl Feature {
    fn is_missed_by_the_outlines(self, is_in_an_object: bool) -> bool {
        match self {
            Self::BrimOrSupport => true,
            Self::Part => !is_in_an_object,
            Self::PrimeTower | Self::Skirt | Self::StartCode => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    pub feature: Feature,
    pub is_in_an_object: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub whole: Bounds,
    pub without_the_tower: Option<Bounds>,
}

#[derive(Debug)]
struct SkirtPoints {
    kept: Vec<[f64; 2]>,
    seen: usize,
    stride: usize,
}

impl Default for SkirtPoints {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            seen: 0,
            stride: 1,
        }
    }
}

impl SkirtPoints {
    fn record(&mut self, stroke: &Stroke) {
        if let Some(midpoint) = stroke.midpoint() {
            self.push(midpoint);
        } else if stroke.is_an_arc() {
            for point in stroke.extremes() {
                self.push(point);
            }
        } else {
            self.push(stroke.to);
        }
    }

    fn push(&mut self, point: [f64; 2]) {
        let should_keep = self.seen.is_multiple_of(self.stride);

        self.seen += 1;

        if !should_keep {
            return;
        }

        if self.kept.len() == MOST_SKIRT_POINTS {
            let mut write = 0;

            for read in (0..self.kept.len()).step_by(2) {
                self.kept[write] = self.kept[read];
                write += 1;
            }

            self.kept.truncate(write);
            self.stride = self.stride.saturating_mul(2);
        }

        self.kept.push(point);
    }
}

#[derive(Debug, Default)]
struct Layer {
    height: Option<f64>,
    part: Option<Bounds>,
    part_outline: Outline,
    missed_by_the_outlines: Option<Bounds>,
    prime_tower: Option<Bounds>,
    skirt: Option<Bounds>,
    skirt_points: SkirtPoints,
    next_begins: bool,
    ended: bool,
}

impl Layer {
    fn is_empty(&self) -> bool {
        self.drawn().is_none()
    }

    fn drawn(&self) -> Option<Bounds> {
        around([self.part, self.prime_tower, self.skirt])
    }

    fn draw(&mut self, stroke: &Stroke, drawn: Drawn) {
        let bounds = match drawn.feature {
            Feature::Part | Feature::BrimOrSupport => {
                self.part_outline.draw(stroke);
                &mut self.part
            }

            Feature::PrimeTower => &mut self.prime_tower,

            Feature::Skirt => {
                self.skirt_points.record(stroke);
                &mut self.skirt
            }

            Feature::StartCode => return,
        };

        self.height = self.height.or(stroke.height);
        stretch(bounds, stroke);

        if drawn
            .feature
            .is_missed_by_the_outlines(drawn.is_in_an_object)
        {
            stretch(&mut self.missed_by_the_outlines, stroke);
        }
    }

    fn is_only_a_line(&self) -> bool {
        self.drawn().is_none_or(|bounds| {
            (0..2).any(|axis| bounds.maximum[axis] - bounds.minimum[axis] < THINNER_THAN_A_PART)
        })
    }
}

fn stretch(bounds: &mut Option<Bounds>, stroke: &Stroke) {
    *bounds = Bounds::around(corners(*bounds).chain(stroke.extremes()));
}

fn around(areas: impl IntoIterator<Item = Option<Bounds>>) -> Option<Bounds> {
    Bounds::around(areas.into_iter().flat_map(corners))
}

fn corners(bounds: Option<Bounds>) -> impl Iterator<Item = [f64; 2]> {
    bounds
        .into_iter()
        .flat_map(|bounds| [bounds.minimum, bounds.maximum])
}

#[derive(Debug, Default)]
pub struct FirstLayer {
    marked: Option<Layer>,
    unmarked: Layer,
    has_dropped_a_purge: bool,
    is_given_up: bool,
}

impl FirstLayer {
    pub fn next_layer(&mut self) {
        let layer = self.marked.get_or_insert_default();

        layer.next_begins |= !layer.is_empty();
    }

    pub fn draw(&mut self, stroke: &Stroke, drawn: Drawn) {
        if self.is_given_up {
            return;
        }

        let Some(layer) = &mut self.marked else {
            self.draw_unmarked(stroke, drawn);
            return;
        };

        layer.ended |= layer.next_begins;

        if !layer.ended {
            layer.draw(stroke, drawn);
        }
    }

    fn draw_unmarked(&mut self, stroke: &Stroke, drawn: Drawn) {
        if self.unmarked.ended || drawn.feature == Feature::StartCode {
            return;
        }

        if let Some((before, now)) = self.unmarked.height.zip(stroke.height) {
            let was_purging_above = now < before - SAME_HEIGHT;
            let is_higher = now > before + SAME_HEIGHT;
            let was_purging =
                is_higher && !self.has_dropped_a_purge && self.unmarked.is_only_a_line();

            if was_purging_above || was_purging {
                self.unmarked = Layer::default();
                self.has_dropped_a_purge |= was_purging;
            } else if is_higher {
                self.unmarked.ended = true;
                return;
            }
        }

        self.unmarked.draw(stroke, drawn);
    }

    pub fn draw_later_part(&mut self, stroke: &Stroke, drawn: Drawn) -> bool {
        if drawn.feature == Feature::StartCode {
            return true;
        }

        let layer = self.marked.as_mut().unwrap_or(&mut self.unmarked);

        let Some((first, now)) = layer.height.zip(stroke.height) else {
            return true;
        };

        let is_on_the_first_layer = now <= first + SAME_HEIGHT;

        if is_on_the_first_layer {
            layer.draw(stroke, drawn);
        }

        is_on_the_first_layer
    }

    pub fn has_ended(&self) -> bool {
        self.layer().ended
    }

    pub fn give_up(&mut self) {
        self.is_given_up |= !self.has_ended();
    }

    pub fn height(&self) -> Option<f64> {
        self.layer().height
    }

    pub fn skirt_might_be_a_brim(&self) -> bool {
        let layer = self.layer();

        if self.is_given_up || layer.part_outline.is_empty() || layer.skirt_points.kept.is_empty() {
            return true;
        }

        layer
            .skirt_points
            .kept
            .iter()
            .any(|point| layer.part_outline.distance_to(*point) <= CLEAR_OF_THE_PART)
    }

    pub fn bounds(&self, is_the_skirt_a_brim: bool) -> Option<Measured> {
        let part = self.layer().part;
        let brim = self.brim(is_the_skirt_a_brim);

        self.measured([part, brim]).filter(|_| !self.is_given_up)
    }

    pub fn bounds_beside(&self, outlines: Bounds, is_the_skirt_a_brim: bool) -> Option<Measured> {
        let brim = self.brim(is_the_skirt_a_brim);
        let missed = self.layer().missed_by_the_outlines;

        self.measured([Some(outlines), missed, brim])
    }

    fn measured(&self, parts: impl IntoIterator<Item = Option<Bounds>>) -> Option<Measured> {
        let tower = self.layer().prime_tower;
        let parts = around(parts);

        Some(Measured {
            whole: around([parts, tower])?,
            without_the_tower: parts.filter(|_| tower.is_some()),
        })
    }

    fn brim(&self, is_the_skirt_a_brim: bool) -> Option<Bounds> {
        self.layer().skirt.filter(|_| is_the_skirt_a_brim)
    }

    fn layer(&self) -> &Layer {
        self.marked.as_ref().unwrap_or(&self.unmarked)
    }
}
