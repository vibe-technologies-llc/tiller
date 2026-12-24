#[cfg(test)]
pub mod pretend;
#[cfg(not(test))]
mod system;

use gpui::{App, Task};
use tiller_client::Announced;

#[cfg(test)]
use self::pretend as system;
use crate::error::DesktopError;

#[derive(Clone, Debug)]
pub enum Sighting {
    Appears(Announced),
    Leaves(String),
}

pub fn look_out(cx: &App) -> Task<Result<system::Lookout, DesktopError>> {
    system::look_out(cx)
}
