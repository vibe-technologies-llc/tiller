use crate::{
    first_layer::{Drawn, Feature, FirstLayer},
    motion::{Command, Motion, Stroke},
    number,
    object::Boundary,
};

const LAYERS_WITH_A_HEIGHT: usize = 2;
const SKIRT: &str = "skirt";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    NextLayer { index: Option<u32> },
    Feature(Feature),
    LayerTop(f64),
    LayerHeight(f64),
}

impl Mark {
    fn parse(comment: &str) -> Option<Self> {
        if matches!(comment, "LAYER_CHANGE" | "CHANGE_LAYER") {
            return Some(Self::NextLayer { index: None });
        }

        let after = |prefix: &str| comment.strip_prefix(prefix).map(str::trim);

        if let Some(name) = after("TYPE:")
            .or_else(|| after("FEATURE:"))
            .or_else(|| after("feature "))
        {
            return Some(Self::Feature(feature(name)));
        }

        if let Some(height) = after("Z:").or_else(|| after("Z_HEIGHT:")) {
            return number::leading(height).map(Self::LayerTop);
        }

        if let Some(height) = after("HEIGHT:") {
            return number::leading(height).map(Self::LayerHeight);
        }

        Self::numbered_layer(comment)
    }

    fn numbered_layer(comment: &str) -> Option<Self> {
        if let Some(index) = comment.strip_prefix("LAYER:") {
            return Some(Self::NextLayer {
                index: number::leading_integer(index),
            });
        }

        let from_zero = comment
            .strip_prefix("--- layer ")
            .or_else(|| comment.strip_prefix("<layer "))
            .and_then(number::leading_integer);

        let from_one = || {
            let (index, _) = comment.strip_prefix("layer ")?.split_once(", Z")?;

            index.parse::<u32>().ok()?.checked_sub(1)
        };

        from_zero
            .or_else(from_one)
            .map(|index| Self::NextLayer { index: Some(index) })
    }
}

pub fn begins_a_layer(comment: &str) -> bool {
    matches!(Mark::parse(comment), Some(Mark::NextLayer { .. }))
}

fn feature(name: &str) -> Feature {
    let is_a_skirt = name
        .get(..SKIRT.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(SKIRT));
    let has_any = |wanted: &[&str]| {
        name.split(|character: char| !character.is_ascii_alphanumeric())
            .any(|word| wanted.iter().any(|name| word.eq_ignore_ascii_case(name)))
    };

    if is_a_skirt {
        Feature::Skirt
    } else if name.eq_ignore_ascii_case("custom") {
        Feature::StartCode
    } else if has_any(&["brim", "raft", "support"]) {
        Feature::BrimOrSupport
    } else if has_any(&["tower", "pillar"]) {
        Feature::PrimeTower
    } else {
        Feature::Part
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Temperatures {
    pub extruder: Option<f64>,
    pub bed: Option<f64>,
    pub chamber: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Moves {
    motion: Motion,
    drawn: Drawn,
    layer_index: Option<u32>,
    layer_heights: [Option<f64>; LAYERS_WITH_A_HEIGHT],
    highest_printed: Option<f64>,
    highest_marked: Option<f64>,
    pub waited_for: Temperatures,
    commented_temperatures: Temperatures,
    pub first_layer: FirstLayer,
}

impl Moves {
    pub fn read_command(&mut self, command: &Command) {
        record_temperature(&mut self.waited_for, command);

        let Some((stroke, drawn)) = self.stroke_of(command) else {
            return;
        };

        if drawn.feature != Feature::StartCode {
            self.highest_printed = higher(self.highest_printed, stroke.height);
        }

        self.first_layer.draw(&stroke, drawn);
    }

    pub fn stroke_of(&mut self, command: &Command) -> Option<(Stroke, Drawn)> {
        Some((self.motion.apply(command)?, self.drawn))
    }

    pub fn read_boundary(&mut self, boundary: Boundary) {
        self.drawn.is_in_an_object = boundary == Boundary::Start;
    }

    pub fn read_comment(&mut self, comment: &str) {
        match Mark::parse(comment) {
            Some(Mark::NextLayer { index }) => {
                self.layer_index = index;
                self.first_layer.next_layer();
            }

            Some(Mark::Feature(feature)) => self.drawn.feature = feature,

            Some(Mark::LayerTop(top)) => {
                self.highest_marked = higher(self.highest_marked, Some(top));
            }

            Some(Mark::LayerHeight(height)) => {
                let layer = self
                    .layer_index
                    .and_then(|index| self.layer_heights.get_mut(usize::try_from(index).ok()?));

                if let Some(layer) = layer {
                    layer.get_or_insert(height);
                }
            }

            None => {
                if self.first_layer.height().is_none()
                    && let Some(command) = Command::parse(comment.as_bytes())
                {
                    record_temperature(&mut self.commented_temperatures, &command);
                }
            }
        }
    }

    pub fn skip(&mut self) {
        self.motion.lose_position();
        self.first_layer.give_up();
        self.drawn = Drawn::default();
        self.layer_index = None;
        self.highest_printed = None;
        self.highest_marked = None;
    }

    pub fn after_a_skip(&self) -> Self {
        let mut moves = Self {
            motion: self.motion.clone(),
            ..Self::default()
        };

        moves.skip();
        moves
    }

    pub fn highest(&self) -> Option<f64> {
        self.highest_marked.or(self.highest_printed)
    }

    pub fn layers_counted_from_marks(&self) -> Option<u32> {
        self.layer_index?.checked_add(1)
    }

    pub fn marked_layer_height(&self, index: usize) -> Option<f64> {
        *self.layer_heights.get(index)?
    }

    pub fn first_layer_temperatures(&self) -> Temperatures {
        Temperatures {
            extruder: self
                .waited_for
                .extruder
                .or(self.commented_temperatures.extruder),
            bed: self.waited_for.bed.or(self.commented_temperatures.bed),
            chamber: self
                .waited_for
                .chamber
                .or(self.commented_temperatures.chamber),
        }
    }
}

fn record_temperature(temperatures: &mut Temperatures, command: &Command) {
    let target = match (command.letter, command.number) {
        (b'M', 109) => &mut temperatures.extruder,
        (b'M', 190) => &mut temperatures.bed,
        (b'M', 191) => &mut temperatures.chamber,
        _ => return,
    };

    *target = target.or_else(|| command.value(b'S').filter(|degrees| *degrees > 0.0));
}

fn higher(one: Option<f64>, other: Option<f64>) -> Option<f64> {
    one.into_iter().chain(other).reduce(f64::max)
}
