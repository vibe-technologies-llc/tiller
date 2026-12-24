use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::error::DesktopError;

const SETTINGS_FILE: &str = "desktop.toml";
const FOLDER: &str = "tiller";
#[cfg(target_os = "linux")]
const AUTOSTART: &str = "autostart";
const FILMS: &str = "films";
const DOWNLOADS: &str = "Downloads";
const MOVES_IT: &str = "XDG_CONFIG_HOME";

pub fn settings_file() -> Result<PathBuf, DesktopError> {
    settings_folder(|name| env::var_os(name))
        .map(|folder| folder.join(SETTINGS_FILE))
        .ok_or(DesktopError::NoConfigFolder)
}

#[cfg(target_os = "linux")]
pub fn autostart_folder() -> Option<PathBuf> {
    autostart_folder_in(|name| env::var_os(name))
}

pub fn films_folder() -> Option<PathBuf> {
    cache_folder(|name| env::var_os(name)).map(|folder| folder.join(FOLDER).join(FILMS))
}

pub fn unusual_folder() -> Option<PathBuf> {
    named_by_the_environment_alone(|name| env::var_os(name))
}

pub fn downloads() -> PathBuf {
    let home = env::home_dir().unwrap_or_else(env::temp_dir);
    let downloads = home.join(DOWNLOADS);

    if Path::is_dir(&downloads) {
        downloads
    } else {
        home
    }
}

fn named_by_the_environment_alone(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let usual = settings_folder(|name| (name != MOVES_IT).then(|| named(name)).flatten());

    settings_folder(named).filter(|folder| Some(folder) != usual.as_ref())
}

fn settings_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    config_folder(named).map(|folder| folder.join(FOLDER))
}

#[cfg(target_os = "linux")]
fn autostart_folder_in(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    config_folder(named).map(|folder| folder.join(AUTOSTART))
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
    absolute(named(MOVES_IT)).or_else(|| absolute(named("HOME")).map(|home| home.join(".config")))
}

#[cfg(target_os = "windows")]
fn cache_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(named("LOCALAPPDATA"))
}

#[cfg(target_os = "macos")]
fn cache_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(named("HOME")).map(|home| home.join("Library").join("Caches"))
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn cache_folder(named: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(named("XDG_CACHE_HOME"))
        .or_else(|| absolute(named("HOME")).map(|home| home.join(".cache")))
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

    #[test]
    fn the_autostart_folder_sits_beside_tiller_in_the_config_folder() {
        let autostart = |xdg: Option<&str>, home: Option<&str>| {
            autostart_folder_in(|name| {
                match name {
                    "XDG_CONFIG_HOME" => xdg,
                    "HOME" => home,
                    _ => None,
                }
                .map(OsString::from)
            })
        };

        assert_eq!(
            autostart(Some("/elsewhere"), Some("/home/someone")),
            Some(PathBuf::from("/elsewhere/autostart"))
        );
        assert_eq!(
            autostart(None, Some("/home/someone")),
            Some(PathBuf::from("/home/someone/.config/autostart"))
        );
        assert_eq!(autostart(None, None), None);
    }

    #[test]
    fn what_can_be_fetched_again_lies_in_the_cache() {
        let folder = |xdg: Option<&str>| {
            cache_folder(|name| {
                match name {
                    "XDG_CACHE_HOME" => xdg,
                    "HOME" => Some("/home/someone"),
                    _ => None,
                }
                .map(OsString::from)
            })
        };

        assert_eq!(folder(None), Some(PathBuf::from("/home/someone/.cache")));
        assert_eq!(folder(Some("/fast")), Some(PathBuf::from("/fast")));
    }

    #[test]
    fn only_a_folder_nobody_would_guess_is_unusual() {
        let unusual = |xdg: Option<&str>| {
            named_by_the_environment_alone(|name| {
                match name {
                    "XDG_CONFIG_HOME" => xdg,
                    "HOME" => Some("/home/someone"),
                    _ => None,
                }
                .map(OsString::from)
            })
        };

        assert_eq!(unusual(None), None);
        assert_eq!(unusual(Some("/home/someone/.config")), None);
        assert_eq!(
            unusual(Some("/elsewhere")),
            Some(PathBuf::from("/elsewhere/tiller"))
        );
    }
}
