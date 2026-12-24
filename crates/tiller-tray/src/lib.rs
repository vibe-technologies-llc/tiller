mod badge;
mod error;
mod face;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(all(target_os = "linux", feature = "pretend"))]
mod pretend;
mod words;

#[cfg(target_os = "linux")]
pub use self::linux::Tray;
#[cfg(any(windows, target_os = "macos"))]
pub use self::native::Tray;
#[cfg(all(target_os = "linux", feature = "pretend"))]
pub use self::pretend::{PretendDesktop, ShownItem, ShownNotice};
pub use self::{
    badge::{Badge, Mark, Painted, Pigment},
    error::TrayError,
    face::{Bus, EntryId, Face, MenuLine, Notice, NoticeId, OnEvent, TrayEvent},
};
