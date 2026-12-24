const MEANT_AS_A_DRAG: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub id: String,
    pub pointer: i32,
    grabbed_at: f64,
    held_at: f64,
    is_meant: bool,
}

impl Drag {
    pub fn begun(id: String, pointer: i32, at: f64) -> Self {
        Self {
            id,
            pointer,
            grabbed_at: at,
            held_at: at,
            is_meant: false,
        }
    }

    pub fn moved_to(&mut self, at: f64) {
        self.held_at = at;
        self.is_meant |= self.moved_by().abs() >= MEANT_AS_A_DRAG;
    }

    pub fn moved_by(&self) -> f64 {
        self.held_at - self.grabbed_at
    }

    pub fn is_meant(&self) -> bool {
        self.is_meant
    }

    pub fn rows_down(&self, row: f64) -> f64 {
        self.held_at / row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_that_hardly_moves_is_no_drag() {
        let mut drag = Drag::begun("id1".to_owned(), 1, 100.0);

        drag.moved_to(103.0);

        assert!(!drag.is_meant());

        drag.moved_to(90.0);
        drag.moved_to(100.0);

        assert!(drag.is_meant());
    }
}
