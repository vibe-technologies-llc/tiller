use tiller_gcode::Toolpaths;

use crate::{Nudge, Turn};

const MARGIN: f64 = 0.06;
const WITHOUT_A_PRINT: f64 = 200.0;
const SMALLEST: f64 = 5.0;
const CLOSEST: f64 = 60.0;
const FARTHEST: f64 = 0.4;
const A_STEP_CLOSER: f64 = 1.5;
const A_STEP_ASIDE: f64 = 0.12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewerFace {
    #[default]
    FromAbove,
    InSpace,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewerCamera {
    pub face: ViewerFace,
    turn: Turn,
    closeness: f64,
    aside: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Extent {
    pub minimum: [f64; 3],
    pub maximum: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintedArea {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Projection {
    pub scale: f64,
    pub upright: f64,
    axes: [[f64; 2]; 3],
    origin: [f64; 2],
}

impl ViewerFace {
    pub const LABEL: &str = "Seen";
    pub const ALL: [Self; 2] = [Self::FromAbove, Self::InSpace];
    pub const NAMES: [&str; 2] = ["From above", "In space"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

impl Default for ViewerCamera {
    fn default() -> Self {
        Self::on(ViewerFace::default())
    }
}

impl ViewerCamera {
    pub const CLOSER: &str = "Closer";
    pub const FARTHER: &str = "Farther away";
    pub const WHOLE: &str = "Whole print";

    pub fn on(face: ViewerFace) -> Self {
        Self {
            face,
            turn: Turn::FIRST,
            closeness: 1.0,
            aside: [0.0; 2],
        }
    }

    #[must_use]
    pub fn whole(self) -> Self {
        Self {
            closeness: 1.0,
            aside: [0.0; 2],
            ..self
        }
    }

    #[must_use]
    pub fn turned_back(self) -> Self {
        Self::on(self.face)
    }

    pub fn is_whole(self) -> bool {
        self == self.whole()
    }

    pub fn label_of(self, nudge: Nudge) -> &'static str {
        match (self.face, nudge) {
            (ViewerFace::InSpace, nudge) => nudge.label(),
            (ViewerFace::FromAbove, Nudge::Left) => "Move left",
            (ViewerFace::FromAbove, Nudge::Right) => "Move right",
            (ViewerFace::FromAbove, Nudge::Higher) => "Move up",
            (ViewerFace::FromAbove, Nudge::Lower) => "Move down",
        }
    }

    #[must_use]
    pub fn nudged(self, nudge: Nudge) -> Self {
        let step = A_STEP_ASIDE / self.closeness;
        let [right, down] = self.aside;

        match self.face {
            ViewerFace::InSpace => Self {
                turn: self.turn.nudged(nudge),
                ..self
            },

            ViewerFace::FromAbove => Self {
                aside: match nudge {
                    Nudge::Left => [right - step, down],
                    Nudge::Right => [right + step, down],
                    Nudge::Higher => [right, down - step],
                    Nudge::Lower => [right, down + step],
                }
                .map(within_reach),
                ..self
            },
        }
    }

    #[must_use]
    pub fn turned_by(self, by: [f64; 2]) -> Self {
        Self {
            turn: self.turn.dragged(by),
            ..self
        }
    }

    #[must_use]
    pub fn moved_by(self, by: [f64; 2], area: PaintedArea) -> Self {
        let whole = area.shorter_side() * self.closeness;

        Self {
            aside: std::array::from_fn(|axis| within_reach(self.aside[axis] - by[axis] / whole)),
            ..self
        }
    }

    #[must_use]
    pub fn dragged(self, by: [f64; 2], moves: bool, area: PaintedArea) -> Self {
        if moves || self.face == ViewerFace::FromAbove {
            self.moved_by(by, area)
        } else {
            self.turned_by(by)
        }
    }

    #[must_use]
    pub fn closer(self) -> Self {
        self.brought_closer(A_STEP_CLOSER, None)
    }

    #[must_use]
    pub fn farther(self) -> Self {
        self.brought_closer(1.0 / A_STEP_CLOSER, None)
    }

    #[must_use]
    pub fn closer_to(self, times: f64, at: [f64; 2], area: PaintedArea) -> Self {
        let from_the_middle = [at[0] - area.width / 2.0, at[1] - area.height / 2.0];

        self.brought_closer(
            times,
            Some(from_the_middle.map(|pixels| pixels / area.shorter_side())),
        )
    }

    fn brought_closer(self, times: f64, around: Option<[f64; 2]>) -> Self {
        let closeness = (self.closeness * times).clamp(FARTHEST, CLOSEST);
        let around = around.unwrap_or_default();

        let held = |axis: usize| around[axis] * (1.0 / self.closeness - 1.0 / closeness);

        Self {
            closeness,
            aside: std::array::from_fn(|axis| within_reach(self.aside[axis] + held(axis))),
            ..self
        }
    }

    pub fn turn(self) -> Turn {
        match self.face {
            ViewerFace::FromAbove => Turn::FROM_ABOVE,
            ViewerFace::InSpace => self.turn,
        }
    }

    pub(super) fn projection(self, extent: Extent, area: PaintedArea) -> Projection {
        let turn = self.turn();
        let sides: [f64; 3] =
            std::array::from_fn(|axis| (extent.maximum[axis] - extent.minimum[axis]).max(SMALLEST));
        let middle: [f64; 3] =
            std::array::from_fn(|axis| f64::midpoint(extent.minimum[axis], extent.maximum[axis]));

        let [across, along] = match self.face {
            ViewerFace::FromAbove => [sides[0], sides[1]],

            ViewerFace::InSpace => {
                let radius = sides[0].hypot(sides[1]) / 2.0;

                [2.0 * radius, 2.0 * turn.stretch(radius, sides[2] / 2.0)]
            }
        };

        let used = 1.0 - 2.0 * MARGIN;
        let whole = (area.width * used / across).min(area.height * used / along);
        let scale = whole * self.closeness;
        let shift = area.shorter_side() * self.closeness;

        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| {
            let [right, down, _] = turn.seen(axis);

            [right * scale, down * scale]
        });
        let halves = [area.width / 2.0, area.height / 2.0];

        let origin = std::array::from_fn(|side| {
            let to_the_middle: f64 = (0..3).map(|axis| middle[axis] * axes[axis][side]).sum();

            self.aside[side].mul_add(-shift, halves[side] - to_the_middle)
        });

        Projection {
            scale,
            upright: axes[2][1].abs(),
            axes,
            origin,
        }
    }
}

impl PaintedArea {
    fn shorter_side(self) -> f64 {
        self.width.min(self.height).max(1.0)
    }
}

impl Projection {
    #[allow(clippy::cast_possible_truncation)]
    pub fn place(&self, [x, y, z]: [f64; 3]) -> [f32; 2] {
        std::array::from_fn(|side| {
            let place = x.mul_add(
                self.axes[0][side],
                y.mul_add(
                    self.axes[1][side],
                    z.mul_add(self.axes[2][side], self.origin[side]),
                ),
            );

            place as f32
        })
    }
}

impl Extent {
    pub fn of(paths: &Toolpaths) -> Self {
        let top = paths
            .layers()
            .iter()
            .map(|layer| layer.height)
            .fold(0.0, f64::max);

        paths.bounds().map_or(
            Self {
                minimum: [0.0; 3],
                maximum: [WITHOUT_A_PRINT, WITHOUT_A_PRINT, top],
            },
            |bounds| Self {
                minimum: [bounds.minimum[0], bounds.minimum[1], 0.0],
                maximum: [bounds.maximum[0], bounds.maximum[1], top],
            },
        )
    }
}

fn within_reach(aside: f64) -> f64 {
    aside.clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: PaintedArea = PaintedArea {
        width: 800.0,
        height: 600.0,
    };
    const PRINT: Extent = Extent {
        minimum: [50.0, 60.0, 0.0],
        maximum: [150.0, 160.0, 40.0],
    };

    fn is_near(one: [f32; 2], other: [f32; 2]) -> bool {
        (one[0] - other[0]).hypot(one[1] - other[1]) < 0.05
    }

    #[test]
    fn the_whole_print_is_in_the_middle_with_its_back_at_the_top() {
        let seen = ViewerCamera::default().projection(PRINT, AREA);

        assert!(is_near(seen.place([100.0, 110.0, 0.0]), [400.0, 300.0]));

        let front_left = seen.place([50.0, 60.0, 0.0]);
        let back_right = seen.place([150.0, 160.0, 0.0]);

        assert!(front_left[0] < back_right[0] && front_left[1] > back_right[1]);
        assert!(front_left[1] < 600.0 && back_right[1] > 0.0);
    }

    #[test]
    fn turned_any_way_the_print_stays_inside() {
        let mut camera = ViewerCamera::on(ViewerFace::InSpace);

        for turned in 0..40 {
            camera = camera.nudged(if turned % 9 == 0 {
                Nudge::Lower
            } else {
                Nudge::Left
            });

            let seen = camera.projection(PRINT, AREA);

            for corner in 0..8 {
                let [x, y] = seen.place(std::array::from_fn(|axis| {
                    if corner >> axis & 1 == 0 {
                        PRINT.minimum[axis]
                    } else {
                        PRINT.maximum[axis]
                    }
                }));

                assert!((0.0..800.0).contains(&x) && (0.0..600.0).contains(&y));
            }
        }
    }

    #[test]
    fn what_is_dragged_stays_under_the_pointer() {
        let camera = ViewerCamera::default().closer();
        let corner = [60.0, 70.0, 0.0];

        let before = camera.projection(PRINT, AREA).place(corner);
        let after = camera
            .dragged([30.0, -20.0], false, AREA)
            .projection(PRINT, AREA)
            .place(corner);

        assert!(is_near(after, [before[0] + 30.0, before[1] - 20.0]));
    }

    #[test]
    fn the_place_under_the_pointer_stays_there_when_it_comes_closer() {
        let corner = [60.0, 70.0, 0.0];

        for face in ViewerFace::ALL {
            let camera = ViewerCamera::on(face);
            let [x, y] = camera.projection(PRINT, AREA).place(corner);

            let closer = camera.closer_to(2.0, [f64::from(x), f64::from(y)], AREA);

            assert!(is_near(
                closer.projection(PRINT, AREA).place(corner),
                [x, y]
            ));
            assert_ne!(closer, camera);
        }
    }

    #[test]
    fn neither_closeness_nor_a_drag_loses_the_print() {
        let closest = (0..100).fold(ViewerCamera::default(), |camera, _| camera.closer());
        let farthest = (0..100).fold(closest, |camera, _| camera.farther());
        let dragged = farthest.dragged([1e9, -1e9], false, AREA);

        assert!((closest.closeness - CLOSEST).abs() < 1e-9);
        assert!((farthest.closeness - FARTHEST).abs() < 1e-9);
        assert_eq!(dragged.aside, [-1.0, 1.0]);
        assert_eq!(dragged.whole(), ViewerCamera::default());
    }
}
