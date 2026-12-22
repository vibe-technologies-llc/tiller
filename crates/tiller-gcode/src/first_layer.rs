use crate::{Bounds, motion::Stroke};

const SAME_HEIGHT: f64 = 1e-4;
const THINNER_THAN_A_PART: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feature {
    #[default]
    Part,
    Skirt,
    StartCode,
}

#[derive(Debug, Default)]
struct Layer {
    height: Option<f64>,
    part: Option<Bounds>,
    skirt: Option<Bounds>,
    next_begins: bool,
    ended: bool,
}

impl Layer {
    fn is_empty(&self) -> bool {
        self.part.is_none() && self.skirt.is_none()
    }

    fn draw(&mut self, stroke: &Stroke, feature: Feature) {
        let bounds = match feature {
            Feature::Part => &mut self.part,
            Feature::Skirt => &mut self.skirt,
            Feature::StartCode => return,
        };

        self.height = self.height.or(stroke.height);
        *bounds = Bounds::around(corners(*bounds).chain(stroke.extremes()));
    }

    fn is_only_a_line(&self) -> bool {
        Bounds::around(corners(self.part).chain(corners(self.skirt))).is_none_or(|bounds| {
            (0..2).any(|axis| bounds.maximum[axis] - bounds.minimum[axis] < THINNER_THAN_A_PART)
        })
    }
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

    pub fn draw(&mut self, stroke: &Stroke, feature: Feature) {
        let Some(layer) = &mut self.marked else {
            self.draw_unmarked(stroke, feature);
            return;
        };

        layer.ended |= layer.next_begins;

        if !layer.ended {
            layer.draw(stroke, feature);
        }
    }

    fn draw_unmarked(&mut self, stroke: &Stroke, feature: Feature) {
        if self.unmarked.ended || feature == Feature::StartCode {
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

        self.unmarked.draw(stroke, feature);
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

    pub fn bounds(&self, is_the_skirt_a_brim: bool) -> Option<Bounds> {
        let layer = self.layer();
        let brim = layer.skirt.filter(|_| is_the_skirt_a_brim);

        (!self.is_given_up)
            .then(|| Bounds::around(corners(layer.part).chain(corners(brim))))
            .flatten()
    }

    fn layer(&self) -> &Layer {
        self.marked.as_ref().unwrap_or(&self.unmarked)
    }
}
