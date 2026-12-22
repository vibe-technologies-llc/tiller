use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::error::DesktopError;

const SETTINGS_FILE: &str = "desktop.toml";
const FOLDER: &str = "tiller";

pub fn settings_file() -> Result<PathBuf, DesktopError> {
    config_folder(|name| env::var_os(name))
        .map(|folder| folder.join(FOLDER).join(SETTINGS_FILE))
        .ok_or(DesktopError::NoConfigFolder)
}

#[cfg(target_os = "windows")]
fn config_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(named("APPDATA"))
}

#[cfg(target_os = "macos")]
fn config_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(named("HOME")).map(|home| home.join("Library").join("Application Support"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn config_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(named("XDG_CONFIG_HOME"))
        .or_else(|| absolute(named("HOME")).map(|home| home.join(".config")))
}

fn absolute(path: Option<OsString>) -> Option<PathBuf> {
    path.map(PathBuf::from)
        .filter(|path| Path::is_absolute(path))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn folder(xdg: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
        config_folder(|name| {
            match name {
                "XDG_CONFIG_HOME" => xdg,
                "HOME" => home,
                _ => None,
            }
            .map(OsString::from)
        })
    }

    #[test]
    fn the_config_folder_is_the_one_the_desktop_names_and_otherwise_the_usual_one() {
        let usual = Some(PathBuf::from("/home/someone/.config"));

        assert_eq!(
            folder(Some("/elsewhere"), Some("/home/someone")),
            Some(PathBuf::from("/elsewhere"))
        );
        assert_eq!(folder(None, Some("/home/someone")), usual);
        assert_eq!(folder(Some(""), Some("/home/someone")), usual);
        assert_eq!(folder(Some("relative"), Some("/home/someone")), usual);
        assert_eq!(folder(None, None), None);
    }
}
