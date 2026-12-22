use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::{
    Action, Change, Files, ItemInfo,
    handle::Identity,
    known::{Item, rename_below},
    unsettled::Touch,
};

pub enum Difference {
    Nothing,
    Vanished,
    NewFolder,
}

struct Move {
    from: PathBuf,
    to: PathBuf,
    item: Item,
}

pub struct Settling<'a> {
    files: &'a Files,
    touched: BTreeMap<PathBuf, Touch>,
    seen: HashMap<PathBuf, Option<Item>>,
    new_folders: Vec<PathBuf>,
    changes: Vec<Change>,
}

impl<'a> Settling<'a> {
    pub fn new(files: &'a Files, touched: BTreeMap<PathBuf, Touch>) -> Self {
        Self {
            files,
            touched,
            seen: HashMap::new(),
            new_folders: Vec::new(),
            changes: Vec::new(),
        }
    }

    pub fn into_changes(self) -> Vec<Change> {
        self.changes
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.touched.keys().cloned().collect()
    }

    pub fn take_new_folders(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.new_folders)
    }

    pub fn move_one_folder(&mut self) -> Option<(PathBuf, PathBuf)> {
        let moves = self.moves(true);
        let sources = sources_of(&moves);

        let next = moves
            .iter()
            .find(|next| !sources.contains(next.to.as_path()))?;

        self.apply(next);
        self.seen.clear();

        rename_below(&mut self.touched, &next.from, &next.to);

        Some((next.from.clone(), next.to.clone()))
    }

    pub fn look_into_new_folders(&mut self, most: usize) {
        for path in self.paths() {
            let is_new = self.known(&path).is_none()
                && self
                    .look(&path)
                    .is_some_and(|item| item.is_a_folder_itself());

            if !is_new {
                continue;
            }

            for (inside, _) in self.files.everything_in(&path, most) {
                self.touched.entry(inside).or_default();
            }
        }
    }

    pub fn move_files(&mut self) {
        let mut moves = self.moves(false);

        loop {
            let sources = sources_of(&moves)
                .into_iter()
                .map(Path::to_owned)
                .collect::<HashSet<_>>();

            let (blocked, free) = moves
                .into_iter()
                .partition::<Vec<_>, _>(|next| sources.contains(&next.to));

            if free.is_empty() {
                return;
            }

            for next in &free {
                self.apply(next);
            }

            moves = blocked;
        }
    }

    pub fn compare(&mut self, path: &Path) -> Difference {
        let before = self.known(path);
        let now = self.look(path);

        match (before, now) {
            (None, None) => Difference::Vanished,
            (Some(before), Some(now)) if now.is_unchanged_since(&before) => Difference::Nothing,

            (Some(before), None) => {
                self.remove(path, &before);

                Difference::Vanished
            }

            (Some(before), Some(now)) if !before.is_folder && !now.is_folder => {
                self.put(path, now);
                self.tell(Action::ModifyFile, path, now.info, None);

                Difference::Nothing
            }

            (before, Some(now)) => {
                if let Some(before) = before {
                    self.remove(path, &before);
                }

                self.put(path, now);

                if now.is_folder {
                    self.tell(Action::CreateFolder, path, now.info, None);

                    Difference::NewFolder
                } else {
                    self.tell(Action::CreateFile, path, now.info, None);

                    Difference::Nothing
                }
            }
        }
    }

    fn moves(&mut self, of_folders: bool) -> Vec<Move> {
        let paths = self.paths();
        let mut left = HashMap::<Identity, (PathBuf, Item)>::new();
        let mut moves = Vec::new();

        for path in &paths {
            let Some(before) = self.known(path) else {
                continue;
            };

            if !is_still(self.look(path), &before) {
                left.insert(before.identity, (path.clone(), before));
            }
        }

        for path in paths {
            let Some(item) = self.look(&path).filter(|item| item.is_folder == of_folders) else {
                continue;
            };

            if self
                .known(&path)
                .is_some_and(|before| is_still(Some(item), &before))
            {
                continue;
            }

            let has_arrived = self.touched[&path].has_arrived;

            let source = left.remove(&item.identity).filter(|(_, before)| {
                before.is_folder == of_folders
                    && (has_arrived || (!of_folders && item.holds_what(before)))
            });

            if let Some((from, _)) = source {
                moves.push(Move {
                    from,
                    to: path,
                    item,
                });
            }
        }

        moves
    }

    fn apply(&mut self, Move { from, to, item }: &Move) {
        self.introduce_the_folder_of(to);

        if let Some(replaced) = self.known(to).filter(|replaced| replaced.is_folder) {
            self.remove(to, &replaced);
        }

        if let Some(known) = self.files.known.lock().as_mut() {
            known.rename(from, to);
        }

        let action = if item.is_folder {
            Action::MoveFolder
        } else {
            Action::MoveFile
        };

        self.put(to, *item);
        self.tell(action, to, item.info, Some(from));
    }

    fn introduce_the_folder_of(&mut self, path: &Path) {
        if self
            .new_folders
            .iter()
            .any(|folder| path.starts_with(folder))
        {
            return;
        }

        let new = path
            .ancestors()
            .skip(1)
            .filter(|folder| self.touched.contains_key(*folder) && self.known(folder).is_none())
            .last();

        let Some((folder, item)) = new.and_then(|folder| Some((folder, self.look(folder)?))) else {
            return;
        };

        self.put(folder, item);
        self.tell(Action::CreateFolder, folder, item.info, None);
        self.new_folders.push(folder.to_owned());
    }

    fn known(&self, path: &Path) -> Option<Item> {
        self.files.known.lock().as_ref()?.get(path).copied()
    }

    fn look(&mut self, path: &Path) -> Option<Item> {
        if let Some(seen) = self.seen.get(path) {
            return *seen;
        }

        let seen = self.files.look(path);

        self.seen.insert(path.to_owned(), seen);

        seen
    }

    fn put(&self, path: &Path, item: Item) {
        if let Some(known) = self.files.known.lock().as_mut() {
            known.extend([(path.to_owned(), item)]);
        }
    }

    fn remove(&mut self, path: &Path, before: &Item) {
        if let Some(known) = self.files.known.lock().as_mut() {
            known.remove(path);
        }

        let action = if before.is_folder {
            Action::DeleteFolder
        } else {
            Action::DeleteFile
        };

        self.tell(action, path, ItemInfo::default(), None);
    }

    fn tell(&mut self, action: Action, path: &Path, info: ItemInfo, source: Option<&Path>) {
        let change = self.files.address_of(path).map(|address| Change {
            action,
            address,
            info,
            source: source.and_then(|source| self.files.address_of(source)),
        });

        self.changes.extend(change);
    }
}

fn sources_of(moves: &[Move]) -> HashSet<&Path> {
    moves.iter().map(|next| next.from.as_path()).collect()
}

fn is_still(now: Option<Item>, before: &Item) -> bool {
    now.is_some_and(|now| now.identity == before.identity)
}
