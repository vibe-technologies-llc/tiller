use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use tiller_protocol::calls::{
    files::{
        ChangedItem, Directory, FileAction, FileChange, FileEntry, FileRoot, GcodeDetails,
        GcodeMetadata, Permissions,
    },
    history::HistoryJob,
};

use super::FilePath;
use crate::{material, natural, picture, reply::Reply};

const MOST_DETAILS_ONE_BY_ONE: usize = 12;
const DEEPEST_LOOK: usize = 16;
const MOST_FOLDERS_READ: usize = 1000;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FileKind {
    Folder,
    Gcode,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileItem {
    pub path: FilePath,
    pub kind: FileKind,
    pub modified: Option<Duration>,
    pub size: Option<u64>,
    pub is_read_only: bool,
    pub details: Option<Arc<GcodeDetails>>,
    pub(super) searched: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Depth {
    #[default]
    Here,
    Below,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Roots,
    Folder(FilePath),
    Details(FilePath),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Unread,
    Read,
    Stale,
    Absent,
    Failed(String),
}

#[derive(Clone, Debug, Default)]
struct Folder {
    stage: Stage,
    items: BTreeMap<String, Arc<FileItem>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Look {
    folder: FilePath,
    depth: Depth,
}

#[derive(Clone, Debug)]
struct Awaited {
    reading: Reading,
    is_outdated: bool,
}

#[derive(Debug, Default)]
pub struct Files {
    wish: Option<Look>,
    also: Vec<Look>,
    stage: Stage,
    roots: Vec<FileRoot>,
    folders: BTreeMap<FilePath, Folder>,
    free: Option<u64>,
    details_wanted: BTreeSet<FilePath>,
    awaited: Option<Awaited>,
    revision: u64,
}

impl FileItem {
    pub fn name(&self) -> &str {
        self.path.name()
    }

    pub fn is_folder(&self) -> bool {
        self.kind == FileKind::Folder
    }

    pub fn picture(&self, pixels: u32) -> Option<String> {
        let details = self.details.as_deref()?;
        let folder = self.path.parent()?;

        picture::choose(
            &details.thumbnails,
            self.modified.map(|modified| modified.as_secs_f64()),
            folder.in_its_root(),
            pixels,
        )
    }

    pub fn estimated(&self) -> Option<Duration> {
        let seconds = self.details.as_ref()?.estimated_time?;

        Duration::try_from_secs_f64(seconds)
            .ok()
            .filter(|time| !time.is_zero())
    }

    pub fn last_printed(&self) -> Option<Duration> {
        moment(self.details.as_ref()?.print_start_time?)
    }

    pub fn material(&self) -> Option<String> {
        material::kinds(self.details.as_ref()?)
    }

    fn new(path: FilePath, kind: FileKind, modified: f64, permissions: Permissions) -> Self {
        Self {
            searched: path.name().to_lowercase(),
            is_read_only: permissions != Permissions::ReadWrite,
            modified: moment(modified),
            size: None,
            details: None,
            path,
            kind,
        }
    }

    fn file(
        path: FilePath,
        modified: f64,
        size: u64,
        permissions: Permissions,
        details: Option<GcodeDetails>,
    ) -> Self {
        let kind = if path.is_a_gcode() {
            FileKind::Gcode
        } else {
            FileKind::Other
        };

        Self {
            size: Some(size),
            details: details.map(Arc::new),
            ..Self::new(path, kind, modified, permissions)
        }
    }

    fn folder(path: FilePath, modified: f64, permissions: Permissions) -> Self {
        Self::new(path, FileKind::Folder, modified, permissions)
    }

    fn of_an_entry(folder: &FilePath, entry: FileEntry) -> Option<Self> {
        Some(Self::file(
            folder.join(&entry.filename)?,
            entry.modified,
            entry.size,
            entry.permissions,
            entry.gcode.map(|details| *details),
        ))
    }
}

impl Folder {
    fn read(path: &FilePath, directory: Directory) -> Self {
        let folders = directory.dirs.into_iter().filter_map(|entry| {
            Some(FileItem::folder(
                path.join(&entry.dirname)?,
                entry.modified,
                entry.permissions,
            ))
        });
        let files = directory
            .files
            .into_iter()
            .filter_map(|entry| FileItem::of_an_entry(path, entry));

        Self {
            stage: Stage::Read,
            items: folders
                .chain(files)
                .map(|item| (item.name().to_owned(), Arc::new(item)))
                .collect(),
        }
    }

    fn is_known(&self) -> bool {
        matches!(self.stage, Stage::Read | Stage::Stale)
    }

    fn folders(&self) -> impl Iterator<Item = &Arc<FileItem>> {
        self.items.values().filter(|item| item.is_folder())
    }
}

impl Files {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn is_used(&self) -> bool {
        self.wish.is_some() || !self.also.is_empty()
    }

    pub fn is_absent(&self) -> bool {
        self.stage == Stage::Absent
    }

    pub fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub fn problem_in(&self, folder: &FilePath) -> Option<&str> {
        match &self.folders.get(folder)?.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub fn roots(&self) -> impl Iterator<Item = &str> {
        self.roots.iter().map(|root| root.name.as_str())
    }

    pub fn may_be_changed(&self, path: &FilePath) -> bool {
        self.roots
            .iter()
            .find(|root| root.name == path.root())
            .is_none_or(|root| root.permissions == Permissions::ReadWrite)
    }

    pub fn free_space(&self) -> Option<u64> {
        self.free
    }

    pub fn is_known(&self, folder: &FilePath) -> bool {
        self.folders.get(folder).is_some_and(Folder::is_known)
    }

    pub fn is_up_to_date(&self, folder: &FilePath) -> bool {
        self.folders
            .get(folder)
            .is_some_and(|folder| folder.stage == Stage::Read)
    }

    pub fn item(&self, path: &FilePath) -> Option<&Arc<FileItem>> {
        self.folders.get(&path.parent()?)?.items.get(path.name())
    }

    pub fn folders_in(&self, folder: &FilePath, shows_hidden: bool) -> Vec<Arc<FileItem>> {
        let mut folders: Vec<_> = self
            .items_in(folder)
            .filter(|item| item.is_folder() && (shows_hidden || !item.path.is_hidden()))
            .cloned()
            .collect();

        folders.sort_by(|one, other| natural::by_name(one.name(), other.name()));
        folders
    }

    pub(crate) fn items_in(&self, folder: &FilePath) -> impl Iterator<Item = &Arc<FileItem>> {
        self.folders
            .get(folder)
            .into_iter()
            .flat_map(|folder| folder.items.values())
    }

    pub(super) fn items_below(&self, folder: &FilePath) -> impl Iterator<Item = &Arc<FileItem>> {
        self.folders
            .range(folder..)
            .take_while(|(path, _)| path.as_str().starts_with(folder.as_str()))
            .filter(|(path, _)| folder.covers(path) && !lies_among_pictures(path))
            .flat_map(|(_, folder)| folder.items.values())
    }

    pub fn is_read_below(&self, folder: &FilePath) -> bool {
        self.next_below(folder).is_none()
    }

    pub fn is_whole_below(&self, folder: &FilePath) -> bool {
        self.is_read_below(folder)
            && self.unread_below(folder, usize::MAX).is_none()
            && self
                .folders
                .iter()
                .filter(|(path, _)| folder.covers(path))
                .all(|(_, folder)| folder.is_known())
    }

    fn next_below(&self, base: &FilePath) -> Option<FilePath> {
        let read = self
            .folders
            .iter()
            .filter(|(path, folder)| base.covers(path) && folder.is_known())
            .count();

        if read >= MOST_FOLDERS_READ {
            return None;
        }

        self.unread_below(base, DEEPEST_LOOK)
    }

    fn unread_below(&self, base: &FilePath, deepest: usize) -> Option<FilePath> {
        let depth_of = |path: &FilePath| path.way_here().len();
        let from = depth_of(base);
        let mut left = vec![base.clone()];

        while let Some(path) = left.pop() {
            match self.folders.get(&path) {
                None => return Some(path),

                Some(folder) if matches!(folder.stage, Stage::Unread | Stage::Stale) => {
                    return Some(path);
                }

                Some(folder) if depth_of(&path) - from < deepest => left.extend(
                    folder
                        .folders()
                        .filter(|item| !item.path.holds_pictures())
                        .map(|item| item.path.clone()),
                ),

                Some(_) => {}
            }
        }

        None
    }

    pub(crate) fn want(&mut self, folder: &FilePath, depth: Depth) {
        let wish = Look {
            folder: folder.clone(),
            depth,
        };

        if self
            .wish
            .as_ref()
            .is_none_or(|known| known.folder != *folder)
        {
            self.also.clear();
        }

        self.wish = Some(wish);
    }

    pub(crate) fn want_also(&mut self, folder: &FilePath, depth: Depth) {
        let look = Look {
            folder: folder.clone(),
            depth,
        };

        if !self.also.contains(&look) {
            self.also.push(look);
        }
    }

    pub(crate) fn look_again_into(&mut self, folder: &FilePath) {
        self.are_stale(|known| known == folder);
    }

    pub(crate) fn try_again(&mut self) {
        if matches!(self.stage, Stage::Failed(_) | Stage::Absent) {
            self.stage = Stage::Unread;
            self.changed();
        }

        let failed: Vec<_> = self
            .folders
            .iter()
            .filter(|(_, folder)| matches!(folder.stage, Stage::Failed(_)))
            .map(|(path, _)| path.clone())
            .collect();

        for path in failed {
            self.folders.remove(&path);
            self.changed();
        }
    }

    pub(crate) fn lost(&mut self) {
        self.awaited = None;
        self.details_wanted.clear();

        if self.stage != Stage::Unread {
            self.stage = Stage::Stale;
        }

        self.folders
            .retain(|_, folder| !matches!(folder.stage, Stage::Failed(_)));
        self.are_stale(|_| true);
        self.changed();
    }

    pub(crate) fn next_reading(&mut self) -> Option<Reading> {
        if self.awaited.is_some() || !self.is_used() {
            return None;
        }

        let reading = self.what_is_missing()?;

        if let Reading::Details(path) = &reading {
            self.details_wanted.remove(path);
        }

        self.awaited = Some(Awaited {
            reading: reading.clone(),
            is_outdated: false,
        });

        Some(reading)
    }

    fn what_is_missing(&self) -> Option<Reading> {
        match self.stage {
            Stage::Unread | Stage::Stale => return Some(Reading::Roots),
            Stage::Absent | Stage::Failed(_) => return None,
            Stage::Read => {}
        }

        let looks = || self.wish.iter().chain(&self.also);

        let unread = looks().map(|look| &look.folder).find(|path| {
            self.folders
                .get(*path)
                .is_none_or(|folder| matches!(folder.stage, Stage::Unread | Stage::Stale))
        });

        if let Some(path) = unread {
            return Some(Reading::Folder(path.clone()));
        }

        if let Some(path) = self.details_wanted.first() {
            return Some(Reading::Details(path.clone()));
        }

        looks()
            .filter(|look| look.depth == Depth::Below)
            .find_map(|look| self.next_below(&look.folder))
            .map(Reading::Folder)
    }

    pub(crate) fn took_the_roots(&mut self, reply: Reply<Vec<FileRoot>>) {
        if !self.was_awaited() {
            return;
        }

        self.stage = match reply {
            Reply::Told(mut roots) => {
                roots.retain(|root| FilePath::parse(&root.name).is_some_and(|path| path.is_root()));
                roots.sort_by(|one, other| {
                    FilePath::rank_of_a_root(&one.name).cmp(&FilePath::rank_of_a_root(&other.name))
                });

                self.roots = roots;
                Stage::Read
            }

            Reply::NotServed => Stage::Absent,
            Reply::Failed(words) => Stage::Failed(words),
        };
        self.changed();
    }

    pub(crate) fn took_a_folder(&mut self, path: &FilePath, reply: Reply<Directory>) {
        let Some(awaited) = self.awaited.take() else {
            return;
        };

        let folder = match reply {
            Reply::Told(directory) => {
                self.free = Some(directory.disk_usage.free);
                Folder::read(path, directory)
            }

            Reply::NotServed => {
                self.stage = Stage::Absent;
                Folder::default()
            }

            Reply::Failed(words) => Folder {
                stage: Stage::Failed(words),
                items: BTreeMap::new(),
            },
        };
        let is_there = |known: &FilePath| {
            !path.covers(known)
                || known == path
                || known
                    .beneath(path)
                    .and_then(|rest| rest.split('/').next())
                    .and_then(|name| folder.items.get(name))
                    .is_some_and(|item| item.is_folder())
        };

        self.folders.retain(|known, _| is_there(known));
        self.details_wanted
            .retain(|wanted| wanted.parent().as_ref() != Some(path));
        self.folders.insert(path.clone(), folder);

        if awaited.is_outdated {
            self.are_stale(|known| known == path);
        }

        self.changed();
    }

    pub(crate) fn took_the_details(&mut self, path: &FilePath, reply: Reply<GcodeMetadata>) {
        let Some(awaited) = self.awaited.take() else {
            return;
        };

        if awaited.is_outdated {
            return;
        }

        if let Reply::Told(metadata) = reply {
            self.revise(path, |item| {
                item.size = Some(metadata.size);
                item.modified = moment(metadata.modified);
                item.details = Some(Arc::new(metadata.details));
            });
        }
    }

    fn was_awaited(&mut self) -> bool {
        self.awaited.take().is_some()
    }

    fn revise(&mut self, path: &FilePath, change: impl FnOnce(&mut FileItem)) {
        let item = path
            .parent()
            .and_then(|parent| self.folders.get_mut(&parent))
            .and_then(|folder| folder.items.get_mut(path.name()));

        if let Some(item) = item {
            change(Arc::make_mut(item));
            self.changed();
        }
    }

    pub(crate) fn heard_of_a_print(&mut self, job: &HistoryJob) {
        let Some(path) = FilePath::of_a_gcode(&job.filename) else {
            return;
        };

        self.revise(&path, |item| {
            if let Some(details) = &mut item.details {
                let details = Arc::make_mut(details);

                details.job_id = Some(job.job_id.clone());
                details.print_start_time = Some(job.start_time);
            }
        });
    }

    pub(crate) fn follow(&mut self, change: &FileChange) {
        if !self.is_used() {
            return;
        }

        let Some(path) = FilePath::in_root(&change.item.root, &change.item.path) else {
            return;
        };

        let source = change
            .source_item
            .as_ref()
            .and_then(|source| FilePath::in_root(&source.root, &source.path));

        self.outdate_what_is_on_its_way(&path);

        if let Some(source) = &source {
            self.outdate_what_is_on_its_way(source);
        }

        match change.action {
            FileAction::CreateFile | FileAction::ModifyFile | FileAction::ZipFiles => {
                self.put_a_file(path, &change.item, None);
            }

            FileAction::MoveFile => {
                let details = source
                    .and_then(|source| self.remove(&source))
                    .and_then(|item| item.details.clone());

                self.put_a_file(path, &change.item, details);
            }

            FileAction::CreateDir | FileAction::MoveDir => {
                if let Some(source) = source {
                    self.remove(&source);
                }

                self.folders.retain(|known, _| !path.covers(known));
                self.put(FileItem::folder(
                    path,
                    change.item.modified,
                    change.item.permissions,
                ));
            }

            FileAction::DeleteFile | FileAction::DeleteDir => {
                self.remove(&path);
            }

            FileAction::RootUpdate => {
                self.are_stale(|known| known.root() == path.root());
            }
        }

        self.changed();
    }

    fn outdate_what_is_on_its_way(&mut self, changed: &FilePath) {
        if let Some(awaited) = &mut self.awaited {
            awaited.is_outdated |= match &awaited.reading {
                Reading::Roots => false,

                Reading::Folder(folder) => {
                    changed.covers(folder) || changed.parent().as_ref() == Some(folder)
                }

                Reading::Details(file) => changed.covers(file),
            };
        }
    }

    fn put_a_file(
        &mut self,
        path: FilePath,
        item: &ChangedItem,
        details: Option<Arc<GcodeDetails>>,
    ) {
        let is_a_gcode = path.is_a_gcode();
        let mut file = FileItem::file(
            path.clone(),
            item.modified,
            item.size,
            item.permissions,
            None,
        );

        file.details = details;
        self.put(file);

        if is_a_gcode {
            self.want_the_details_of(path);
        }
    }

    fn want_the_details_of(&mut self, path: FilePath) {
        let Some(parent) = path.parent().filter(|parent| self.is_known(parent)) else {
            return;
        };
        let is_looked_at = |look: &Look| {
            look.folder == parent || look.depth == Depth::Below && look.folder.covers(&parent)
        };

        if !self.wish.iter().chain(&self.also).any(is_looked_at) {
            self.are_stale(|known| *known == parent);
            return;
        }

        self.details_wanted.insert(path);

        if self.details_wanted.len() > MOST_DETAILS_ONE_BY_ONE {
            let folders: BTreeSet<_> = std::mem::take(&mut self.details_wanted)
                .iter()
                .filter_map(FilePath::parent)
                .collect();

            self.are_stale(|known| folders.contains(known));
        }
    }

    fn put(&mut self, item: FileItem) {
        let parent = item
            .path
            .parent()
            .and_then(|parent| self.folders.get_mut(&parent))
            .filter(|parent| parent.is_known());

        if let Some(parent) = parent {
            parent.items.insert(item.name().to_owned(), Arc::new(item));
        }
    }

    fn remove(&mut self, path: &FilePath) -> Option<Arc<FileItem>> {
        self.folders.retain(|known, _| !path.covers(known));
        self.details_wanted.retain(|wanted| !path.covers(wanted));

        self.folders
            .get_mut(&path.parent()?)?
            .items
            .remove(path.name())
    }

    fn are_stale(&mut self, which: impl Fn(&FilePath) -> bool) {
        for (path, folder) in &mut self.folders {
            if folder.stage == Stage::Read && which(path) {
                folder.stage = Stage::Stale;
            }
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}

fn lies_among_pictures(path: &FilePath) -> bool {
    path.way_here().iter().any(FilePath::holds_pictures)
}

fn moment(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds)
        .ok()
        .filter(|moment| !moment.is_zero())
}
