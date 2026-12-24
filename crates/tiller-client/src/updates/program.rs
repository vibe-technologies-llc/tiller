use tiller_protocol::calls::updates::{
    GitRepository, NewCommit, ReleasedProgram, UpdateStatus, Updater,
};

use super::{TILLER, UpdateReason};

pub const KLIPPER: &str = "klipper";
pub const MOONRAKER: &str = "moonraker";
pub const SYSTEM: &str = "system";
const UNKNOWN: &str = "?";
const START_OF_A_VERSION: char = 'v';

#[derive(Clone, Copy, Debug)]
pub struct Program<'a> {
    pub name: &'a str,
    pub updater: &'a Updater,
    pub is_beside_tillerd: bool,
}

pub fn known(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !text.is_empty() && *text != UNKNOWN)
}

pub fn is_the_system(name: &str) -> bool {
    name == SYSTEM
}

pub fn called(name: &str) -> &str {
    if is_the_system(name) {
        "the packages of the system"
    } else {
        name
    }
}

impl<'a> Program<'a> {
    pub fn all(status: &'a UpdateStatus, is_beside_tillerd: bool) -> Vec<Self> {
        let mut programs: Vec<_> = status
            .version_info
            .iter()
            .map(|(name, updater)| Self {
                name,
                updater,
                is_beside_tillerd,
            })
            .collect();

        programs.sort_by(|one, other| {
            one.place()
                .cmp(&other.place())
                .then_with(|| crate::natural::by_name(one.name, other.name))
        });
        programs
    }

    fn place(self) -> u8 {
        match self.name {
            KLIPPER => 0,
            MOONRAKER | TILLER => 2,
            SYSTEM => 3,
            _ => 1,
        }
    }

    pub fn is_tiller_itself(self) -> bool {
        self.is_beside_tillerd && self.name == TILLER
    }

    pub fn repository(self) -> Option<&'a GitRepository> {
        match self.updater {
            Updater::GitRepo(repository) => Some(repository),
            _ => None,
        }
    }

    pub fn release(self) -> Option<&'a ReleasedProgram> {
        match self.updater {
            Updater::Zip(program) | Updater::Web(program) | Updater::Other(program) => {
                Some(program)
            }

            Updater::GitRepo(_) | Updater::System(_) => None,
        }
    }

    pub fn packages(self) -> &'a [String] {
        match self.updater {
            Updater::System(system) => &system.package_list,
            _ => &[],
        }
    }

    pub fn commits(self) -> &'a [NewCommit] {
        self.repository()
            .map_or(&[], |repository| &repository.commits_behind)
    }

    pub fn commits_behind(self) -> u64 {
        self.repository().map_or(0, |repository| {
            let listed = u64::try_from(repository.commits_behind.len()).unwrap_or_default();

            repository.commits_behind_count.max(listed)
        })
    }

    pub fn version(self) -> Option<&'a str> {
        self.repository()
            .map(|repository| repository.version.as_str())
            .or_else(|| self.release().map(|program| program.version.as_str()))
            .and_then(known)
    }

    pub fn newest(self) -> Option<&'a str> {
        self.repository()
            .map(|repository| repository.remote_version.as_str())
            .or_else(|| {
                self.release()
                    .map(|program| program.remote_version.as_str())
            })
            .and_then(known)
    }

    pub fn newer(self) -> Option<&'a str> {
        let newest = self.newest()?;

        let is_newer = if self.repository().is_some() {
            self.commits_behind() > 0
        } else {
            self.version()
                .is_none_or(|version| without_its_start(version) != without_its_start(newest))
        };

        is_newer.then_some(newest)
    }

    pub fn has_news(self) -> bool {
        match self.updater {
            Updater::System(system) => system.package_count > 0,
            _ => self.newer().is_some(),
        }
    }

    pub fn way_back(self) -> Option<&'a str> {
        self.repository()
            .map(|repository| repository.rollback_version.as_str())
            .or_else(|| {
                self.release()
                    .map(|program| program.rollback_version.as_str())
            })
            .and_then(known)
            .filter(|before| Some(*before) != self.version())
    }

    pub fn warnings(self) -> &'a [String] {
        self.repository()
            .map(|repository| &repository.warnings)
            .or_else(|| self.release().map(|program| &program.warnings))
            .map_or(&[], Vec::as_slice)
    }

    pub fn anomalies(self) -> &'a [String] {
        self.repository()
            .map(|repository| &repository.anomalies)
            .or_else(|| self.release().map(|program| &program.anomalies))
            .map_or(&[], Vec::as_slice)
    }

    fn is_warned_of(self, start: &str) -> bool {
        self.warnings()
            .iter()
            .any(|warning| warning.starts_with(start))
    }

    pub fn was_cut_short(self) -> bool {
        self.is_warned_of(GitRepository::CUT_SHORT)
    }

    pub fn was_recovered_in_part(self) -> bool {
        self.is_warned_of(GitRepository::RECOVERED_IN_PART)
    }

    pub fn is_damaged(self) -> bool {
        self.repository()
            .is_some_and(|repository| repository.corrupt)
    }

    pub fn is_changed(self) -> bool {
        self.repository()
            .is_some_and(|repository| repository.is_dirty)
    }

    pub fn is_detached(self) -> bool {
        self.repository()
            .is_some_and(|repository| repository.detached)
    }

    pub fn has_diverged(self) -> bool {
        self.anomalies()
            .iter()
            .chain(self.warnings())
            .any(|told| told.starts_with(GitRepository::DIVERGED))
    }

    pub fn stands_still_because(self) -> Option<UpdateReason> {
        if self.is_tiller_itself() {
            return Some(UpdateReason::ComesAsAPackage);
        }

        match self.updater {
            Updater::System(_) if self.is_beside_tillerd => {
                Some(UpdateReason::PackagesNotPermitted)
            }

            Updater::System(_) => None,

            Updater::GitRepo(repository) => {
                if self.is_damaged() {
                    Some(UpdateReason::Damaged)
                } else if self.was_cut_short() {
                    Some(UpdateReason::NotUndoneYet)
                } else if self.version().is_none() {
                    Some(UpdateReason::NotLookedAt)
                } else if self.is_detached() {
                    Some(UpdateReason::Detached)
                } else if self.is_changed() {
                    Some(UpdateReason::Changed)
                } else if self.is_beside_tillerd && self.has_diverged() {
                    Some(UpdateReason::Diverged)
                } else {
                    (!repository.is_valid).then_some(UpdateReason::Unfit)
                }
            }

            Updater::Zip(program) | Updater::Web(program) | Updater::Other(program) => {
                (!program.is_valid && !program.warnings.is_empty()).then_some(UpdateReason::Unfit)
            }
        }
    }

    pub fn may_go_forward(self) -> Result<(), UpdateReason> {
        match self.stands_still_because() {
            Some(reason) => Err(reason),
            None if self.has_news() => Ok(()),
            None => Err(UpdateReason::NothingNew),
        }
    }

    pub fn may_go_back(self) -> Result<(), UpdateReason> {
        if self.way_back().is_none() {
            Err(UpdateReason::NoWayBack)
        } else if self.was_cut_short() {
            Err(UpdateReason::NotUndoneYet)
        } else if self.is_beside_tillerd && self.is_changed() {
            Err(UpdateReason::Changed)
        } else {
            Ok(())
        }
    }
}

fn without_its_start(version: &str) -> &str {
    version.strip_prefix(START_OF_A_VERSION).unwrap_or(version)
}
