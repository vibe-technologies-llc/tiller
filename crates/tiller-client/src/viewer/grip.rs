use super::{PaintedArea, ViewerCamera};

const A_DRAG_BEGINS_AFTER: f64 = 4.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewerGrip {
    holds: Vec<(i32, [f64; 2])>,
    has_begun: bool,
}

impl ViewerGrip {
    pub fn take(&mut self, finger: i32, at: [f64; 2]) {
        self.let_go(finger);

        if self.holds.len() < 2 {
            self.holds.push((finger, at));
            self.has_begun = self.holds.len() == 2;
        }
    }

    pub fn let_go(&mut self, finger: i32) {
        self.holds.retain(|(held, _)| *held != finger);
        self.has_begun &= !self.holds.is_empty();
    }

    pub fn is_dragging(&self) -> bool {
        self.has_begun
    }

    pub fn move_on(
        &mut self,
        finger: i32,
        to: [f64; 2],
        moves: bool,
        camera: ViewerCamera,
        area: PaintedArea,
    ) -> Option<ViewerCamera> {
        let before = self.holds.clone();
        let held = self.holds.iter_mut().find(|(held, _)| *held == finger)?;
        let by = [to[0] - held.1[0], to[1] - held.1[1]];

        if !self.has_begun && by[0].hypot(by[1]) < A_DRAG_BEGINS_AFTER {
            return None;
        }

        self.has_begun = true;
        held.1 = to;

        let (&[(_, one), (_, other)], &[(_, was_one), (_, was_other)]) =
            (self.holds.as_slice(), before.as_slice())
        else {
            return Some(camera.dragged(by, moves, area));
        };

        let apart =
            |one: [f64; 2], other: [f64; 2]| (one[0] - other[0]).hypot(one[1] - other[1]).max(1.0);
        let between = [
            f64::midpoint(one[0], other[0]),
            f64::midpoint(one[1], other[1]),
        ];

        Some(camera.moved_by(by.map(|side| side / 2.0), area).closer_to(
            apart(one, other) / apart(was_one, was_other),
            between,
            area,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ViewerFace;

    const AREA: PaintedArea = PaintedArea {
        width: 400.0,
        height: 300.0,
    };

    #[test]
    fn a_press_that_hardly_moves_is_no_drag() {
        let camera = ViewerCamera::default();

        let mut grip = ViewerGrip::default();

        assert_eq!(grip.move_on(1, [9.0, 9.0], false, camera, AREA), None);

        grip.take(1, [10.0, 10.0]);

        assert_eq!(grip.move_on(1, [11.0, 12.0], false, camera, AREA), None);

        let dragged = grip.move_on(1, [30.0, 10.0], false, camera, AREA).unwrap();

        assert_eq!(dragged, camera.dragged([20.0, 0.0], false, AREA));
        assert!(grip.is_dragging());

        grip.let_go(1);

        assert!(!grip.is_dragging());
    }

    #[test]
    fn two_fingers_bring_it_closer_as_they_part() {
        let camera = ViewerCamera::on(ViewerFace::InSpace);

        let mut grip = ViewerGrip::default();

        grip.take(1, [100.0, 150.0]);
        grip.take(2, [300.0, 150.0]);

        let closer = grip
            .move_on(2, [350.0, 150.0], false, camera, AREA)
            .unwrap();
        let back = grip
            .move_on(2, [300.0, 150.0], false, closer, AREA)
            .unwrap();

        assert_ne!(closer, camera);
        assert_ne!(closer, back);
        assert_eq!(closer.turn(), camera.turn());

        grip.take(3, [0.0, 0.0]);

        assert_eq!(grip.move_on(3, [90.0, 90.0], false, camera, AREA), None);
    }
}
