use super::{in_a_row, lacking, outdated};
use crate::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupHint {
    pub title: &'static str,
    pub words: String,
}

impl SetupHint {
    pub const LOOK: &str = "Look at it";
    pub const PUT_ASIDE: &str = "Do not show again";
    pub const PUTTING_ASIDE: &str = "Putting the hint aside";

    pub fn of(session: &Session) -> Option<Self> {
        let setup = session.setup();
        let shown = setup.shown()?;

        if setup.is_put_aside() != Some(false) {
            return None;
        }

        let (lacking, outdated) = (lacking(shown), outdated(shown));

        if !lacking.is_empty() {
            let is_are = if lacking.len() == 1 { "is" } else { "are" };

            return Some(Self {
                title: "Klipper's configuration lacks something",
                words: format!(
                    "{} {is_are} missing. You are shown each line before anything is changed.",
                    in_a_row(&lacking)
                ),
            });
        }

        (!outdated.is_empty()).then(|| Self {
            title: "There are newer macros for Klipper",
            words: format!(
                "{} can be brought up to date. You are shown each line before anything is changed.",
                in_a_row(&outdated)
            ),
        })
    }
}
