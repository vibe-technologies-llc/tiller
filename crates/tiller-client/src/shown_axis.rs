use crate::{Axis, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownAxis {
    pub position: String,
    pub is_homed: bool,
    pub is_old: bool,
}

impl ShownAxis {
    pub fn of(session: &Session, axis: Axis) -> Self {
        let known = session.known();

        Self {
            position: axis.position(known.printer),
            is_homed: axis.is_homed(known.printer),
            is_old: known.old_since.is_some(),
        }
    }
}
