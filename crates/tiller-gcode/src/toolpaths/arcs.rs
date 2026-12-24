use std::f64::consts::TAU;

use crate::motion::Arc;

const OFF_THE_ARC: f64 = 0.01;
const FEWEST_CORNERS: f64 = 1.0;
const MOST_CORNERS: f64 = 180.0;
const COARSEST_TURN: f64 = TAU / 8.0;

pub fn along(arc: Arc, from: [f64; 3], to: [f64; 3]) -> impl Iterator<Item = [f64; 3]> {
    let Arc { centre, clockwise } = arc;

    let spoke = |point: [f64; 3]| [point[0] - centre[0], point[1] - centre[1]];
    let (first, last) = (spoke(from), spoke(to));

    let (first_radius, last_radius) = (first[0].hypot(first[1]), last[0].hypot(last[1]));
    let start = first[1].atan2(first[0]);

    let turned = last[1].atan2(last[0]) - start;
    let forth = if clockwise { -turned } else { turned }.rem_euclid(TAU);
    let sweep = if forth < 1e-9 { TAU } else { forth };
    let way = if clockwise { -sweep } else { sweep };

    let longest_turn = if first_radius > OFF_THE_ARC {
        2.0 * (1.0 - OFF_THE_ARC / first_radius).acos()
    } else {
        COARSEST_TURN
    };
    let corners = (sweep / longest_turn.min(COARSEST_TURN))
        .ceil()
        .clamp(FEWEST_CORNERS, MOST_CORNERS);

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = corners as u32;

    (1..=count).map(move |corner| {
        if corner == count {
            return to;
        }

        let share = f64::from(corner) / corners;
        let radius = (last_radius - first_radius).mul_add(share, first_radius);
        let (sine, cosine) = way.mul_add(share, start).sin_cos();

        [
            radius.mul_add(cosine, centre[0]),
            radius.mul_add(sine, centre[1]),
            (to[2] - from[2]).mul_add(share, from[2]),
        ]
    })
}
