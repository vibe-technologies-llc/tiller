use std::error::Error;

use crate::api_error::in_full;

pub struct Trouble {
    what: &'static str,
    told: Option<String>,
}

impl Trouble {
    pub fn of(what: &'static str) -> Self {
        Self { what, told: None }
    }

    pub fn tell(&mut self, error: &dyn Error) {
        let why = in_full(error);

        if self.told.as_ref() != Some(&why) {
            tracing::warn!(why, "{} and is tried again", self.what);
            self.told = Some(why);
        }
    }

    pub fn is_over(&mut self) {
        self.told = None;
    }
}
