use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use super::PackageKit;

const GIT: &str = "/usr/bin/git";
const APT_GET: &str = "/usr/bin/apt-get";
const NOWHERE: &str = "/nonexistent";

#[derive(Clone, Copy, Debug)]
pub struct ToolBounds {
    pub question: Duration,
    pub fetch: Duration,
    pub install: Duration,
    pub packages: Duration,
    pub lock: Duration,
    pub largest_answer: usize,
}

impl Default for ToolBounds {
    fn default() -> Self {
        Self {
            question: Duration::from_secs(90),
            fetch: Duration::from_mins(10),
            install: Duration::from_mins(40),
            packages: Duration::from_mins(2),
            lock: Duration::from_secs(10),
            largest_answer: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Tools {
    pub(super) git: PathBuf,
    pub(super) apt_get: PathBuf,
    pub(super) package_kit: PackageKit,
    pub(super) home: PathBuf,
    pub(super) bounds: ToolBounds,
}

impl Tools {
    pub fn none() -> Self {
        Self {
            git: PathBuf::from(NOWHERE),
            apt_get: PathBuf::from(NOWHERE),
            package_kit: PackageKit::Nowhere,
            home: PathBuf::from(NOWHERE),
            bounds: ToolBounds::default(),
        }
    }

    pub fn of_this_computer(home: Option<PathBuf>) -> Self {
        Self {
            git: PathBuf::from(GIT),
            apt_get: PathBuf::from(APT_GET),
            package_kit: PackageKit::OnTheSystemBus,
            home: home.unwrap_or_else(|| PathBuf::from("/")),
            bounds: ToolBounds::default(),
        }
    }

    #[must_use]
    pub fn with_git(self, git: impl Into<PathBuf>, home: impl Into<PathBuf>) -> Self {
        Self {
            git: git.into(),
            home: home.into(),
            ..self
        }
    }

    #[must_use]
    pub fn with_apt_get(self, apt_get: impl Into<PathBuf>) -> Self {
        Self {
            apt_get: apt_get.into(),
            ..self
        }
    }

    #[must_use]
    pub fn with_package_kit(self, package_kit: PackageKit) -> Self {
        Self {
            package_kit,
            ..self
        }
    }

    #[must_use]
    pub fn with_bounds(self, bounds: ToolBounds) -> Self {
        Self { bounds, ..self }
    }

    pub(super) fn home(&self) -> &Path {
        if self.home.is_dir() {
            &self.home
        } else {
            Path::new("/")
        }
    }
}
