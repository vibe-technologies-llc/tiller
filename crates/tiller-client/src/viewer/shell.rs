use tiller_gcode::{LineKind, Step, Toolpaths};

const MOST_LAYERS: usize = 120;
const MOST_CORNERS_OF_A_LAYER: usize = 400;
const CLOSEST_CORNERS: f64 = 0.8;

#[derive(Debug, Default, PartialEq)]
pub struct Shell {
    ribs: Vec<Rib>,
    gap: f64,
}

#[derive(Debug, PartialEq)]
pub struct Rib {
    pub layer: usize,
    pub look: Step,
    pub corners: Vec<[f64; 3]>,
}

#[derive(Debug)]
pub struct ShellMaker {
    shell: Shell,
    apart: f64,
    every: usize,
    is_of_walls: bool,
    next: usize,
}

impl Shell {
    pub fn up_to(&self, layer: usize) -> &[Rib] {
        &self.ribs[..self.ribs.partition_point(|rib| rib.layer <= layer)]
    }

    pub fn gap(&self) -> f64 {
        self.gap
    }
}

impl ShellMaker {
    #[allow(clippy::cast_precision_loss)]
    pub fn of(paths: &Toolpaths) -> Self {
        let layers = paths.layers();
        let every = layers.len().div_ceil(MOST_LAYERS).max(1);

        let lengths = |is_wanted: fn(LineKind) -> bool| -> f64 {
            paths
                .tally()
                .kinds()
                .filter(|(kind, _)| is_wanted(*kind))
                .map(|(_, length)| length)
                .sum()
        };
        let walls = lengths(|kind| kind == LineKind::OuterWall);
        let is_of_walls = walls > 0.0;

        let length = if is_of_walls {
            walls
        } else {
            lengths(|_| true)
        };

        let of_a_layer = length / layers.len().max(1) as f64;
        let height = layers.last().map_or(0.0, |layer| layer.height);

        Self {
            shell: Shell {
                ribs: Vec::new(),
                gap: height / layers.len().max(1) as f64 * every as f64,
            },
            apart: (of_a_layer / MOST_CORNERS_OF_A_LAYER as f64).max(CLOSEST_CORNERS),
            every,
            is_of_walls,
            next: 0,
        }
    }

    pub fn go_on(&mut self, paths: &Toolpaths) -> bool {
        let layer = self.next;

        if layer >= paths.layers().len() {
            return true;
        }

        self.next += self.every;

        let mut rib: Option<Rib> = None;
        let mut left_out: Option<[f64; 3]> = None;
        let mut taken = 0;

        for step in paths.steps(layer) {
            let is_wanted = step.prints && (!self.is_of_walls || step.kind == LineKind::OuterWall);

            let goes_on = is_wanted
                && rib.as_ref().is_some_and(|rib| {
                    let end = left_out.or(rib.corners.last().copied());

                    end == Some(step.from) && looks_the_same(&rib.look, &step)
                });

            if !goes_on {
                self.keep(rib.take(), left_out.take());

                if is_wanted && taken < 4 * MOST_CORNERS_OF_A_LAYER {
                    rib = Some(Rib {
                        layer,
                        look: step,
                        corners: vec![step.from],
                    });
                }
            }

            let Some(rib) = &mut rib else {
                continue;
            };

            let is_far = rib
                .corners
                .last()
                .is_none_or(|last| distance(*last, step.to) >= self.apart);

            if is_far {
                rib.corners.push(step.to);
                left_out = None;
                taken += 1;
            } else {
                left_out = Some(step.to);
            }
        }

        self.keep(rib, left_out);
        false
    }

    pub fn finish(self) -> Shell {
        self.shell
    }

    fn keep(&mut self, rib: Option<Rib>, left_out: Option<[f64; 3]>) {
        if let Some(mut rib) = rib {
            rib.corners.extend(left_out);
            self.shell.ribs.push(rib);
        }
    }
}

#[allow(clippy::float_cmp)]
fn looks_the_same(one: &Step, other: &Step) -> bool {
    (one.kind, one.tool) == (other.kind, other.tool) && one.speed == other.speed
}

fn distance(one: [f64; 3], other: [f64; 3]) -> f64 {
    (one[0] - other[0]).hypot(one[1] - other[1])
}
