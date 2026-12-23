use std::{
    collections::BTreeMap,
    ops::Bound,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
    sync::Arc,
};

use rustix::io::write;

use crate::{ItemInfo, handle::Identity};

const MOST_RENAMES_REMEMBERED: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub identity: Identity,
    pub is_folder: bool,
    pub is_link: bool,
    pub info: ItemInfo,
}

impl Item {
    pub fn is_a_folder_itself(&self) -> bool {
        self.is_folder && !self.is_link
    }

    pub fn is_unchanged_since(&self, before: &Self) -> bool {
        self.identity == before.identity
            && self.is_folder == before.is_folder
            && (self.is_folder || self.holds_what(before))
    }

    pub fn holds_what(&self, other: &Self) -> bool {
        self.info.size == other.info.size
            && self.info.modified.to_bits() == other.info.modified.to_bits()
    }
}

#[derive(Debug)]
pub struct Known {
    items: BTreeMap<PathBuf, Item>,
    renamed: Vec<(PathBuf, PathBuf)>,
    opened: Vec<PathBuf>,
    bell: Arc<OwnedFd>,
}

impl Known {
    pub fn nothing_yet(bell: Arc<OwnedFd>) -> Self {
        Self {
            items: BTreeMap::new(),
            renamed: Vec::new(),
            opened: Vec::new(),
            bell,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn get(&self, path: &Path) -> Option<&Item> {
        self.items.get(path)
    }

    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.items.keys()
    }

    pub fn paths_at_or_below<'a>(&'a self, top: &'a Path) -> impl Iterator<Item = &'a PathBuf> {
        paths_at_or_below(&self.items, top)
    }

    pub fn extend(&mut self, items: impl IntoIterator<Item = (PathBuf, Item)>) {
        self.items.extend(items);
    }

    pub fn remove(&mut self, path: &Path) {
        take_at_or_below(&mut self.items, path);
    }

    pub fn rename(&mut self, from: &Path, to: &Path) {
        self.remove(to);
        rename(&mut self.items, from, to);
    }

    pub fn rename_for_us(&mut self, from: PathBuf, to: PathBuf) {
        self.rename(&from, &to);

        if self.renamed.len() < MOST_RENAMES_REMEMBERED {
            self.renamed.push((from, to));
        }
    }

    pub fn take_renamed(&mut self) -> Vec<(PathBuf, PathBuf)> {
        std::mem::take(&mut self.renamed)
    }

    pub fn open(&mut self, folder: PathBuf) {
        if !self.opened.contains(&folder) {
            self.opened.push(folder);
        }

        let _ = write(&*self.bell, &1_u64.to_ne_bytes());
    }

    pub fn take_opened(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.opened)
    }
}

pub fn rename_below<T>(paths: &mut BTreeMap<PathBuf, T>, from: &Path, to: &Path) {
    let itself = paths.remove(from);

    rename(paths, from, to);
    paths.extend(itself.map(|value| (from.to_owned(), value)));
}

fn rename<T>(paths: &mut BTreeMap<PathBuf, T>, from: &Path, to: &Path) {
    let moved = take_at_or_below(paths, from);

    paths.extend(
        moved
            .into_iter()
            .map(|(path, value)| (moved_along(&path, from, to), value)),
    );
}

pub fn moved_along(path: &Path, from: &Path, to: &Path) -> PathBuf {
    match path.strip_prefix(from) {
        Ok(below) if below.as_os_str().is_empty() => to.to_owned(),
        Ok(below) => to.join(below),
        Err(_) => path.to_owned(),
    }
}

fn paths_at_or_below<'a, T>(
    paths: &'a BTreeMap<PathBuf, T>,
    top: &'a Path,
) -> impl Iterator<Item = &'a PathBuf> {
    paths
        .range::<Path, _>((Bound::Included(top), Bound::Unbounded))
        .map(|(path, _)| path)
        .take_while(move |path| path.starts_with(top))
}

fn take_at_or_below<T>(paths: &mut BTreeMap<PathBuf, T>, top: &Path) -> Vec<(PathBuf, T)> {
    let there = paths_at_or_below(paths, top).cloned().collect::<Vec<_>>();

    there
        .iter()
        .filter_map(|path| paths.remove_entry(path))
        .collect()
}
