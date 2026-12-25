use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ffi::{CStr, OsStr, OsString},
    fs, io,
    mem::MaybeUninit,
    os::{
        fd::OwnedFd,
        unix::{ffi::OsStrExt as _, fs::MetadataExt as _},
    },
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use rustix::{
    event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll},
    fs::{
        FileType,
        inotify::{self, CreateFlags, ReadFlags, WatchFlags},
    },
    io::{Errno, read, write},
};

use crate::{
    Access, Change, Files, FilesError,
    handle::{Handle, kind},
    known::{Item, Known, moved_along},
    ours::open_exactly,
    scratch::is_scratch,
    settling::{Difference, Settling},
    unsettled::{Touch, USUAL_QUIET, Unsettled},
};

const BUFFER: usize = 64 * 1024;
const MOST_HEARD_AT_ONCE: usize = 4096;

const EVENTS: WatchFlags = WatchFlags::CREATE
    .union(WatchFlags::DELETE)
    .union(WatchFlags::MODIFY)
    .union(WatchFlags::CLOSE_WRITE)
    .union(WatchFlags::MOVED_FROM)
    .union(WatchFlags::MOVED_TO)
    .union(WatchFlags::ONLYDIR)
    .union(WatchFlags::EXCL_UNLINK);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchLimits {
    pub folders: usize,
    pub items: usize,
    pub unsettled: usize,
    pub quiet: Duration,
}

impl WatchLimits {
    pub const USUAL_QUIET: Duration = USUAL_QUIET;
}

#[derive(Debug)]
pub enum Noticed {
    Changed(Change),
    WentBlind(FilesError),
}

#[derive(Debug)]
#[must_use = "watching ends when it is dropped"]
pub struct Watching {
    stop: Arc<OwnedFd>,
    files: Arc<Files>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        *self.files.known.lock() = None;

        let _ = write(&*self.stop, &1_u64.to_ne_bytes());
    }
}

struct Event {
    watch: i32,
    kinds: ReadFlags,
    cookie: u32,
    name: Option<OsString>,
}

struct Leaving {
    cookie: u32,
    was_being_written: bool,
}

struct Watcher<T> {
    files: Arc<Files>,
    limits: WatchLimits,
    inotify: OwnedFd,
    bell: Arc<OwnedFd>,
    folders: HashMap<i32, PathBuf>,
    had_folders: HashSet<PathBuf>,
    unsettled: Unsettled,
    leaving: Option<Leaving>,
    has_lost_track: bool,
    is_blind: bool,
    tell: T,
}

impl Files {
    pub fn watch(
        self: &Arc<Self>,
        limits: WatchLimits,
        tell: impl FnMut(Noticed) + Send + 'static,
    ) -> Result<Watching, FilesError> {
        let unwatchable = |error: Errno| FilesError::Unwatchable(error.into());

        let inotify =
            inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC).map_err(unwatchable)?;
        let stop = Arc::new(eventfd(0, EventfdFlags::CLOEXEC).map_err(unwatchable)?);
        let bell =
            eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK).map_err(unwatchable)?;

        let mut watcher = Watcher {
            files: self.clone(),
            limits,
            inotify,
            bell: Arc::new(bell),
            folders: HashMap::new(),
            had_folders: HashSet::new(),
            unsettled: Unsettled::default(),
            leaving: None,
            has_lost_track: false,
            is_blind: false,
            tell,
        };
        let stopped = stop.clone();

        watcher.look_around();

        let watching = Watching {
            stop,
            files: self.clone(),
        };

        thread::Builder::new()
            .name("files-watch".to_owned())
            .spawn(move || watcher.run(&stopped))
            .map_err(FilesError::Unwatchable)?;

        Ok(watching)
    }
}

impl<T: FnMut(Noticed)> Watcher<T> {
    fn look_around(&mut self) {
        let files = self.files.clone();

        *files.known.lock() = Some(Known::nothing_yet(self.bell.clone()));

        self.watch_every_root();

        let _nothing_of_ours_happens = files.telling.write();

        for root in writable_roots(&files) {
            let below = files.everything_in(&root, self.limits.items);

            self.learn(&files, below);
        }
    }

    fn run(mut self, stop: &OwnedFd) {
        loop {
            match self.wait(stop) {
                Ok(true) => return,
                Ok(false) => {}

                Err(error) => {
                    (self.tell)(Noticed::WentBlind(FilesError::Unwatchable(error)));

                    return;
                }
            }

            self.take_up_what_was_opened(Instant::now());

            for event in self.heard() {
                self.hear(event, Instant::now());
            }

            let now = Instant::now();

            if self
                .unsettled
                .due(self.limits.quiet)
                .is_some_and(|due| due <= now)
            {
                for change in self.settle(now) {
                    (self.tell)(Noticed::Changed(change));
                }
            }
        }
    }

    fn wait(&self, stop: &OwnedFd) -> io::Result<bool> {
        let patience = self
            .unsettled
            .due(self.limits.quiet)
            .map(|due| due.saturating_duration_since(Instant::now()))
            .and_then(|left| Timespec::try_from(left).ok());
        let mut awaited = [
            PollFd::new(&self.inotify, PollFlags::IN),
            PollFd::new(stop, PollFlags::IN),
            PollFd::new(&self.bell, PollFlags::IN),
        ];

        match poll(&mut awaited, patience.as_ref()) {
            Ok(_) => {
                let _silenced = read(&self.bell, &mut [0; size_of::<u64>()]);

                Ok(!awaited[1].revents().is_empty())
            }

            Err(Errno::INTR) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn take_up_what_was_opened(&mut self, now: Instant) {
        let opened = self
            .files
            .known
            .lock()
            .as_mut()
            .map_or_default(Known::take_opened);

        for folder in opened {
            if !self.files.is_watched(&folder) {
                continue;
            }

            self.watch_at_and_below(folder.clone());

            for path in self.known_or_there_at(&folder) {
                self.unsettled.look_at(path, now);
            }
        }

        if self.unsettled.len() > self.limits.unsettled {
            self.lose_track(now);
        }
    }

    fn known_or_there_at(&self, folder: &Path) -> Vec<PathBuf> {
        let known = self
            .files
            .known
            .lock()
            .iter()
            .flat_map(|known| known.paths_at_or_below(folder))
            .cloned()
            .collect::<Vec<_>>();
        let there = self.files.everything_in(folder, self.limits.items);

        known
            .into_iter()
            .chain(there.into_iter().map(|(path, _)| path))
            .chain([folder.to_owned()])
            .collect()
    }

    fn heard(&self) -> Vec<Event> {
        let mut buffer = vec![MaybeUninit::uninit(); BUFFER];

        let mut reader = inotify::Reader::new(&self.inotify, &mut buffer);
        let mut events = Vec::new();

        while events.len() < MOST_HEARD_AT_ONCE || !reader.is_buffer_empty() {
            let Ok(event) = reader.next() else {
                break;
            };

            events.push(Event {
                watch: event.wd(),
                kinds: event.events(),
                cookie: event.cookie(),
                name: event
                    .file_name()
                    .map(CStr::to_bytes)
                    .map(|name| OsStr::from_bytes(name).to_owned()),
            });
        }

        events
    }

    fn hear(&mut self, event: Event, now: Instant) {
        let Event {
            watch,
            kinds,
            cookie,
            name,
        } = event;

        if kinds.contains(ReadFlags::QUEUE_OVERFLOW) {
            self.lose_track(now);

            return;
        }

        if kinds.contains(ReadFlags::IGNORED) {
            if let Some(folder) = self.folders.remove(&watch)
                && writable_roots(&self.files).contains(&folder)
            {
                self.go_blind(FilesError::FolderMissing(folder.display().to_string()));
            }

            return;
        }

        let Some((folder, name)) = self.folders.get(&watch).zip(name) else {
            return;
        };

        let path = folder.join(&name);

        if !self.files.is_watched(&path) {
            return;
        }

        if kinds.contains(ReadFlags::ISDIR) {
            self.had_folders.insert(path.clone());
        }

        if kinds.contains(ReadFlags::MOVED_FROM) {
            self.leaving = Some(Leaving {
                cookie,
                was_being_written: self.unsettled.leave(path, now),
            });
        } else if kinds.contains(ReadFlags::MOVED_TO) {
            let is_being_written = self
                .leaving
                .take_if(|leaving| leaving.cookie == cookie)
                .is_some_and(|leaving| leaving.was_being_written);

            self.watch_below_if(kinds, &path);
            self.unsettled.arrive(path, is_being_written, now);
        } else if kinds.contains(ReadFlags::CREATE) {
            self.watch_below_if(kinds, &path);

            if !kinds.contains(ReadFlags::ISDIR) && is_being_made(&path) {
                self.unsettled.write(path, now);
            } else {
                self.unsettled.touch(path, now);
            }
        } else if kinds.contains(ReadFlags::MODIFY) {
            self.unsettled.write(path, now);
        } else if kinds.intersects(ReadFlags::DELETE | ReadFlags::CLOSE_WRITE) {
            self.unsettled.touch(path, now);
        }

        if self.unsettled.len() > self.limits.unsettled {
            self.lose_track(now);
        }
    }

    fn lose_track(&mut self, now: Instant) {
        self.has_lost_track = true;
        self.had_folders.clear();
        self.unsettled.clear();
        self.unsettled.wait_for_quiet(now);
    }

    fn watch_every_root(&mut self) {
        for root in writable_roots(&self.files) {
            self.watch_at_and_below(root);
        }
    }

    fn watch_below_if(&mut self, kinds: ReadFlags, path: &Path) {
        if kinds.contains(ReadFlags::ISDIR) {
            self.watch_at_and_below(path.to_owned());
        }
    }

    fn watch_at_and_below(&mut self, top: PathBuf) {
        let mut waiting = vec![top];

        while let Some(folder) = waiting.pop() {
            let Some(handle) = open_exactly(&folder) else {
                continue;
            };

            match self.watch_one(&handle) {
                Ok(watch) => {
                    self.folders.insert(watch, folder.clone());
                }

                Err(error) => {
                    self.go_blind(error);

                    return;
                }
            }

            waiting.extend(
                handle
                    .names()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|name| {
                        !is_scratch(name)
                            && matches!(
                                handle.stat_of(name),
                                Ok(Some(stat)) if kind(&stat) == FileType::Directory
                            )
                    })
                    .map(|name| folder.join(name))
                    .filter(|folder| self.files.is_watched(folder)),
            );
        }
    }

    fn watch_one(&self, folder: &Handle) -> Result<i32, FilesError> {
        if self.folders.len() >= self.limits.folders {
            return Err(FilesError::OutOfWatches {
                watched: self.folders.len(),
            });
        }

        inotify::add_watch(&self.inotify, folder.path_of(""), EVENTS).map_err(|error| match error {
            Errno::NOSPC | Errno::NOMEM => FilesError::OutOfWatches {
                watched: self.folders.len(),
            },
            error => FilesError::Unwatchable(error.into()),
        })
    }

    fn forget_folders(&mut self, path: &Path) {
        let inotify = &self.inotify;

        if !self.had_folders.remove(path) {
            return;
        }

        self.folders.retain(|watch, folder| {
            let is_gone = folder.starts_with(path);

            if is_gone {
                let _ = inotify::remove_watch(inotify, *watch);
            }

            !is_gone
        });
    }

    fn go_blind(&mut self, error: FilesError) {
        if !self.is_blind {
            self.is_blind = true;

            (self.tell)(Noticed::WentBlind(error));
        }
    }

    fn learn(&mut self, files: &Files, found: Vec<(PathBuf, Item)>) {
        let is_too_much = {
            let mut known = files.known.lock();

            known.as_mut().is_some_and(|known| {
                let room = self.limits.items.saturating_sub(known.len());
                let is_too_much = found.len() > room;

                known.extend(found.into_iter().take(room));

                is_too_much
            })
        };

        if is_too_much {
            self.go_blind(FilesError::TooMuchToWatch {
                limit: self.limits.items,
            });
        }
    }

    fn settle(&mut self, now: Instant) -> Vec<Change> {
        let files = self.files.clone();
        let _nothing_of_ours_happens = files.telling.write();

        let Some(renamed) = files.known.lock().as_mut().map(Known::take_renamed) else {
            return Vec::new();
        };

        for (from, to) in renamed {
            self.follow_rename(&from, &to);
        }

        let mut touched = self.unsettled.take_settled(now);

        if std::mem::take(&mut self.has_lost_track) {
            self.watch_every_root();

            touched.extend(self.everything_known_or_there(&files));
        }

        let mut settling = Settling::new(&files, touched);

        while let Some((from, to)) = settling.move_one_folder() {
            self.follow_rename(&from, &to);
        }

        settling.look_into_new_folders(self.limits.items);
        settling.move_files();

        for folder in settling.take_new_folders() {
            self.learn(&files, files.everything_in(&folder, self.limits.items));
        }

        for path in settling.paths() {
            match settling.compare(&path) {
                Difference::Nothing => {}
                Difference::Vanished => self.forget_folders(&path),

                Difference::NewFolder => {
                    self.learn(&files, files.everything_in(&path, self.limits.items));
                }
            }
        }

        settling.into_changes()
    }

    fn follow_rename(&mut self, from: &Path, to: &Path) {
        self.unsettled.rename_below(from, to);

        for folder in self.folders.values_mut() {
            if folder.starts_with(from) {
                *folder = moved_along(folder, from, to);
            }
        }
    }

    fn everything_known_or_there(&self, files: &Files) -> BTreeMap<PathBuf, Touch> {
        let known = files
            .known
            .lock()
            .iter()
            .flat_map(Known::paths)
            .cloned()
            .collect::<Vec<_>>();
        let there = writable_roots(files)
            .iter()
            .flat_map(|root| files.everything_in(root, self.limits.items))
            .map(|(path, _)| path)
            .collect::<Vec<_>>();

        known
            .into_iter()
            .chain(there)
            .map(|path| (path, Touch::default()))
            .collect()
    }
}

fn writable_roots(files: &Files) -> Vec<PathBuf> {
    files
        .roots()
        .iter()
        .filter(|root| root.access() == Access::ReadWrite)
        .map(|root| root.folder().to_owned())
        .collect()
}

fn is_being_made(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| found.is_file() && found.nlink() == 1)
}
