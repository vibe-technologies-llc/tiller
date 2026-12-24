#[cfg_attr(target_os = "linux", path = "autostart/linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "autostart/elsewhere.rs")]
mod system;

pub use self::system::Autostart;

#[cfg(target_os = "linux")]
pub const ARGUMENT: &str = "--in-the-tray";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Off,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    On,
    Foreign,
}
