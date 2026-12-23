use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use tiller_files::{ListedFile, RelativePath};
use tokio::time::Instant;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Package {
    pub path: RelativePath,
    size: u64,
    modified: u64,
}

impl Package {
    pub fn of(file: ListedFile) -> Self {
        Self {
            path: file.path,
            size: file.info.size,
            modified: file.info.modified.to_bits(),
        }
    }
}

#[derive(Debug)]
struct Wait {
    rest: Duration,
    not_before: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct ShortOfRoom(HashMap<Package, Wait>);

impl ShortOfRoom {
    pub fn add(&mut self, package: Package, shortest_rest: Duration, now: Instant) {
        let rest = self
            .0
            .get(&package)
            .map_or(shortest_rest, |wait| wait.rest.saturating_mul(2));

        self.0.insert(
            package,
            Wait {
                rest,
                not_before: Some(now + rest),
            },
        );
    }

    pub fn holds_back(&self, package: &Package) -> bool {
        self.0
            .get(package)
            .is_some_and(|wait| wait.not_before.is_some())
    }

    pub fn holds_any_back(&self) -> bool {
        self.0.values().any(|wait| wait.not_before.is_some())
    }

    pub fn rested(&self, now: Instant) -> Vec<Package> {
        self.0
            .iter()
            .filter(|(_, wait)| wait.not_before.is_some_and(|moment| moment <= now))
            .map(|(package, _)| package.clone())
            .collect()
    }

    pub fn let_go(&mut self, package: &Package) {
        if let Some(wait) = self.0.get_mut(package) {
            wait.not_before = None;
        }
    }

    pub fn forget_all_but(&mut self, present: &HashSet<Package>) {
        self.0.retain(|package, _| present.contains(package));
    }
}

#[cfg(test)]
mod tests {
    use tiller_files::ItemInfo;

    use super::*;

    const REST: Duration = Duration::from_secs(10);

    fn package(name: &str, size: u64) -> Package {
        Package::of(ListedFile {
            path: RelativePath::parse(name).unwrap(),
            info: ItemInfo {
                size,
                ..ItemInfo::default()
            },
        })
    }

    #[test]
    fn a_package_that_seemed_to_fit_and_did_not_rests_twice_as_long_each_time() {
        let now = Instant::now();
        let cube = package("cube.ufp", 1);
        let mut short_of_room = ShortOfRoom::default();

        short_of_room.add(cube.clone(), REST, now);

        assert!(short_of_room.holds_back(&cube));
        assert_eq!(short_of_room.rested(now), []);
        assert_eq!(short_of_room.rested(now + REST).len(), 1);

        short_of_room.let_go(&cube);

        assert!(!short_of_room.holds_back(&cube));
        assert!(!short_of_room.holds_any_back());
        assert_eq!(short_of_room.rested(now + REST), []);

        short_of_room.add(cube.clone(), REST, now);

        assert_eq!(short_of_room.rested(now + REST), []);
        assert_eq!(short_of_room.rested(now + REST * 2), [cube]);
    }

    #[test]
    fn one_that_changed_or_is_gone_is_not_held_back() {
        let now = Instant::now();
        let changed = package("cube.ufp", 2);
        let mut short_of_room = ShortOfRoom::default();

        short_of_room.add(package("cube.ufp", 1), REST, now);
        short_of_room.add(package("gone.ufp", 1), REST, now);

        assert!(!short_of_room.holds_back(&changed));

        short_of_room.forget_all_but(&HashSet::from([changed]));

        assert!(!short_of_room.holds_any_back());
    }
}
