#[cfg(test)]
use std::path::Path;

use super::Standing;
use crate::error::DesktopError;

#[derive(Clone, Debug, Default)]
pub struct Autostart;

impl Autostart {
    #[cfg(not(test))]
    pub fn of_this_system() -> Self {
        Self
    }

    #[cfg(test)]
    pub fn in_test_folder(_: Option<&Path>) -> Self {
        Self
    }

    #[allow(clippy::unused_self)]
    pub const fn is_offered(&self) -> bool {
        false
    }

    #[allow(clippy::unnecessary_wraps, clippy::unused_self)]
    pub fn read(&self) -> Result<Standing, DesktopError> {
        Ok(Standing::Off)
    }

    #[allow(clippy::unnecessary_wraps, clippy::unused_self)]
    pub fn set(&self, _: bool) -> Result<Standing, DesktopError> {
        Ok(Standing::Off)
    }
}
