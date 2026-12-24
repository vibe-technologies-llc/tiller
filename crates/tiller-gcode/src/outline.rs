use std::{array, f64::consts::TAU, sync::LazyLock};

use crate::motion::Stroke;

const DIRECTIONS: usize = 32;
const STRAIGHT_ENOUGH: f64 = 0.01;
const PARTS_OF_A_MILLIMETRE: f64 = 1000.0;

static TOWARDS: LazyLock<[[f64; 2]; DIRECTIONS]> = LazyLock::new(|| {
    array::from_fn(|index| {
        #[allow(clippy::cast_precision_loss)]
        let (sine, cosine) = (TAU * index as f64 / DIRECTIONS as f64).sin_cos();

        [cosine, sine]
    })
});

#[derive(Clone, Debug)]
pub struct Outline {
    reached: [f64; DIRECTIONS],
    farthest: [[f64; 2]; DIRECTIONS],
    last_drawn: Option<[f64; 2]>,
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            reached: [f64::NEG_INFINITY; DIRECTIONS],
            farthest: [[0.0; 2]; DIRECTIONS],
            last_drawn: None,
        }
    }
}

impl Outline {
    pub fn around(corners: &[[f64; 2]]) -> Self {
        let mut outline = Self::default();

        for corner in corners {
            outline.draw(&Stroke::straight(None, *corner));
        }

        outline
    }

    pub fn distance_to(&self, point: [f64; 2]) -> f64 {
        TOWARDS
            .iter()
            .zip(&self.reached)
            .map(|([x, y], reached)| point[0] * x + point[1] * y - reached)
            .fold(0.0, f64::max)
    }

    pub fn draw(&mut self, stroke: &Stroke) {
        for end in stroke.ends() {
            if self.last_drawn.replace(end) != Some(end) {
                self.stretch_to(end);
            }
        }

        if stroke.is_an_arc() {
            for bulge in TOWARDS
                .iter()
                .filter_map(|direction| stroke.bulge(*direction))
            {
                self.stretch_to(bulge);
            }
        }
    }

    fn stretch_to(&mut self, point: [f64; 2]) {
        let reaches = TOWARDS.map(|[x, y]| point[0] * x + point[1] * y);

        let is_farther = reaches
            .iter()
            .zip(&self.reached)
            .fold(false, |farther, (reach, reached)| {
                farther || reach > reached
            });

        if !is_farther {
            return;
        }

        for (index, reach) in reaches.into_iter().enumerate() {
            if reach > self.reached[index] {
                self.reached[index] = reach;
                self.farthest[index] = point;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.last_drawn.is_none()
    }

    pub fn corners(&self) -> Vec<[f64; 2]> {
        let mut corners = Vec::new();

        if self.is_empty() {
            return corners;
        }

        for point in self.farthest {
            add_corner(&mut corners, point.map(rounded));
        }

        while let [first, .., before, last] = corners[..]
            && is_on_the_way(before, last, first)
        {
            corners.pop();
        }

        while let [first, second, .., last] = corners[..]
            && is_on_the_way(last, first, second)
        {
            corners.remove(0);
        }

        corners
    }
}

fn add_corner(corners: &mut Vec<[f64; 2]>, corner: [f64; 2]) {
    while let [.., before, last] = corners[..]
        && is_on_the_way(before, last, corner)
    {
        corners.pop();
    }

    if corners.last() != Some(&corner) {
        corners.push(corner);
    }
}

fn is_on_the_way(from: [f64; 2], point: [f64; 2], to: [f64; 2]) -> bool {
    let way = [to[0] - from[0], to[1] - from[1]];
    let step = [point[0] - from[0], point[1] - from[1]];
    let length = way[0].hypot(way[1]);

    if length == 0.0 {
        return step[0].hypot(step[1]) == 0.0;
    }

    (way[0] * step[1] - way[1] * step[0]).abs() / length < STRAIGHT_ENOUGH
}

fn rounded(value: f64) -> f64 {
    (value * PARTS_OF_A_MILLIMETRE).round() / PARTS_OF_A_MILLIMETRE + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{Command, Motion};

    fn corners(gcode: &str) -> Vec<[f64; 2]> {
        let mut motion = Motion::default();
        let mut outline = Outline::default();

        for line in gcode.lines() {
            let command = Command::parse(line.as_bytes()).unwrap();

            if let Some(stroke) = motion.apply(&command) {
                outline.draw(&stroke);
            }
        }

        outline.corners()
    }

    #[test]
    fn a_square_has_four_corners_whatever_is_drawn_inside_and_along_it() {
        let gcode = "M83\nG1 X20 Y15\nG1 Y20 E1\nG1 X10 E1\nG1 Y10 E1\nG1 X20 E1\nG1 Y15 E1\n\
                     G1 X12 Y13 E1";

        assert_eq!(
            corners(gcode),
            [[20.0, 20.0], [10.0, 20.0], [10.0, 10.0], [20.0, 10.0]]
        );
    }

    #[test]
    fn a_turned_square_has_four_corners_too() {
        let gcode = "M83\nG1 X20 Y10\nG1 X15 Y15 E1\nG1 X10 Y20 E1\nG1 X0 Y10 E1\nG1 X10 Y0 E1\n\
                     G1 X20 Y10 E1";

        assert_eq!(
            corners(gcode),
            [[20.0, 10.0], [10.0, 20.0], [0.0, 10.0], [10.0, 0.0]]
        );
    }

    #[test]
    fn a_circle_of_one_arc_is_round() {
        let circle = corners("M83\nG1 X150 Y100\nG2 I-50 E9");

        assert_eq!(circle.len(), DIRECTIONS);
        assert!(circle.iter().all(|[x, y]| {
            ((x - 100.0).hypot(y - 100.0) - 50.0).abs() < 2.0 / PARTS_OF_A_MILLIMETRE
        }));
    }

    #[test]
    fn a_point_is_as_far_as_the_nearest_side_or_corner_and_not_at_all_inside() {
        let square = Outline::around(&[[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0]]);

        let is_about = |point, wanted: f64| (square.distance_to(point) - wanted).abs() < 0.03;

        assert!(is_about([15.0, 12.0], 0.0));
        assert!(is_about([15.0, 25.0], 5.0));
        assert!(is_about([23.0, 24.0], 5.0));
    }

    #[test]
    fn a_lone_line_is_its_two_ends_and_nothing_has_no_corners() {
        assert_eq!(
            corners("M83\nG1 X1 Y1\nG1 X5 Y5 E1"),
            [[5.0, 5.0], [1.0, 1.0]]
        );
        assert_eq!(corners("G1 X5 Y5"), Vec::<[f64; 2]>::new());
    }
}
