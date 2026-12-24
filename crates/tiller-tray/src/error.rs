use thiserror::Error;

#[derive(Debug, Error)]
pub enum TrayError {
    #[cfg(target_os = "linux")]
    #[error("no session bus answers, so there is neither a tray nor a notification")]
    NoBus(#[source] zbus::Error),
    #[cfg(target_os = "linux")]
    #[error("the thread behind the tray could not be started")]
    NoThread(#[source] std::io::Error),
    #[cfg(target_os = "linux")]
    #[error("the tray of this desktop did not take the icon")]
    NotTaken(#[source] zbus::Error),
    #[cfg(target_os = "linux")]
    #[error("this desktop did not show a notification")]
    NotShown(#[source] zbus::Error),
    #[cfg(any(windows, target_os = "macos"))]
    #[error("the system did not take the icon")]
    NotTaken(#[source] tray_icon::Error),
    #[cfg(any(windows, target_os = "macos"))]
    #[error("the icon has a shape the system does not take")]
    BadIcon(#[source] tray_icon::BadIcon),
    #[cfg(any(windows, target_os = "macos"))]
    #[error("the menu of the icon could not be built")]
    BadMenu(#[source] tray_icon::menu::Error),
}
