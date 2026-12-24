use std::{mem, time::Duration};

use super::{
    listings::{Listings, There, Version},
    macro_hunt::{MacroHunt, Need},
    room::EditorRoom,
    subject::Subject,
    text::Text,
};
use crate::{Download, FilePath, Session, ShownTransfer, ViewerError, format};

const LARGEST_CONFIGURATION: u64 = 8 * 1024 * 1024;
const CONFIG: &str = "config";
const MAIN_FILE: &str = "printer.cfg";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct FetchId(pub(super) u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch {
    pub id: FetchId,
    pub path: FilePath,
}

#[derive(Clone, Debug)]
pub struct Origin {
    pub path: FilePath,
    pub version: Option<Version>,
    pub around: Option<Around>,
}

#[derive(Clone, Debug)]
pub struct Around {
    pub before: Text,
    pub after: Text,
}

#[derive(Debug)]
enum Goal {
    File(FilePath),
    Macro { hunt: MacroHunt, name: String },
}

#[derive(Debug)]
struct Fetching {
    fetch: Fetch,
    version: Version,
    download: Download,
    came: u64,
    was_handed_out: bool,
    is_over: bool,
    contains_nul: bool,
}

#[derive(Debug)]
pub struct Reading {
    goal: Goal,
    pub(super) listings: Listings,
    fetching: Option<Fetching>,
    bytes: Vec<u8>,
    room: EditorRoom,
}

#[derive(Debug)]
pub enum Progress {
    Waits,
    IsThere(Origin, Option<Text>),
    Failed(String),
}

impl Reading {
    pub fn of(subject: &Subject, room: EditorRoom, session: &Session) -> Self {
        let goal = match subject {
            Subject::Gcode(path) | Subject::Configuration(path) => Goal::File(path.clone()),

            Subject::Macro { name } => Goal::Macro {
                hunt: MacroHunt::new(main_file(session), name),
                name: name.clone(),
            },
        };

        Self {
            goal,
            listings: Listings::default(),
            fetching: None,
            bytes: Vec::new(),
            room,
        }
    }

    pub fn due(&mut self) -> Option<Fetch> {
        let fetching = self
            .fetching
            .as_mut()
            .filter(|fetching| !fetching.was_handed_out)?;

        fetching.was_handed_out = true;
        Some(fetching.fetch.clone())
    }

    pub fn is_waiting_for(&self, id: FetchId) -> bool {
        self.fetching
            .as_ref()
            .is_some_and(|fetching| fetching.fetch.id == id && !fetching.is_over)
    }

    pub fn arrived<'b>(&mut self, bytes: &'b [u8]) -> Option<&'b [u8]> {
        if let Some(fetching) = &mut self.fetching {
            fetching.contains_nul |= bytes.contains(&0);
            fetching.came += bytes.len() as u64;
            fetching.download.has_moved(fetching.came);
        }

        match self.goal {
            Goal::File(_) => Some(bytes),

            Goal::Macro { .. } => {
                self.bytes.extend_from_slice(bytes);
                None
            }
        }
    }

    pub fn ended(&mut self, outcome: Result<(), ViewerError>) -> Result<(), String> {
        let Some(fetching) = &mut self.fetching else {
            return Ok(());
        };

        fetching.is_over = true;

        if outcome.is_ok() && fetching.came != fetching.version.size {
            return Err(format!(
                "{} was changed while it was read. Open it again.",
                fetching.fetch.path.name()
            ));
        }

        match (&mut self.goal, outcome) {
            (Goal::Macro { hunt, .. }, Ok(())) => {
                hunt.has_the_file(
                    fetching.fetch.path.clone(),
                    Some(mem::take(&mut self.bytes)),
                );
                self.fetching = None;
            }

            (Goal::Macro { hunt, .. }, Err(ViewerError::Gone)) => {
                hunt.has_the_file(fetching.fetch.path.clone(), None);
                self.bytes.clear();
                self.fetching = None;
            }

            (Goal::File(path), Ok(())) if path.root() == CONFIG && fetching.contains_nul => {
                return Err(format!(
                    "{} contains zero bytes. Only text files can be edited.",
                    path.name()
                ));
            }

            (Goal::File(_), Ok(())) => {}
            (_, Err(problem)) => return Err(problem.sentence()),
        }

        Ok(())
    }

    pub fn shown(&self, now: Duration) -> Option<ShownTransfer> {
        self.fetching
            .as_ref()
            .map(|fetching| fetching.download.shown(now))
    }

    pub fn go_on(&mut self, session: &mut Session, next_id: &mut u64, now: Duration) -> Progress {
        self.step(session, next_id, now)
            .unwrap_or_else(Progress::Failed)
    }

    fn step(
        &mut self,
        session: &mut Session,
        next_id: &mut u64,
        now: Duration,
    ) -> Result<Progress, String> {
        loop {
            if let Some(fetching) = &self.fetching {
                return Ok(if fetching.is_over {
                    Progress::IsThere(
                        Origin {
                            path: fetching.fetch.path.clone(),
                            version: Some(fetching.version),
                            around: None,
                        },
                        None,
                    )
                } else {
                    Progress::Waits
                });
            }

            let (wanted, largest) = match &mut self.goal {
                Goal::File(path) => (path.clone(), self.room.for_a_text() as u64),

                Goal::Macro { hunt, name } => match hunt.goes_on_with() {
                    Need::NotFound => {
                        return Err(format!(
                            "Klipper's configuration has no macro {name} with a text of its own."
                        ));
                    }

                    Need::Found(place) => {
                        let bytes = hunt.file(&place.file).unwrap_or_default();

                        return Ok(Progress::IsThere(
                            Origin {
                                version: None,
                                around: Some(Around {
                                    before: Text::from(&bytes[..place.value.start]),
                                    after: Text::from(&bytes[place.value.end..]),
                                }),
                                path: place.file,
                            },
                            Some(Text::from(&bytes[place.value])),
                        ));
                    }

                    Need::Folder(folder) => {
                        let Some(listed) = self.listings.look(session, &folder)? else {
                            return Ok(Progress::Waits);
                        };

                        hunt.has_the_folder(folder, listed.keys().cloned().collect());
                        continue;
                    }

                    Need::File(path) => (path, LARGEST_CONFIGURATION),
                },
            };

            match (self.listings.version_of(session, &wanted)?, &mut self.goal) {
                (There::NotToldYet, _) => return Ok(Progress::Waits),

                (There::File(version), Goal::File(path))
                    if path.root() == CONFIG && version.is_read_only =>
                {
                    return Err(format!(
                        "{} is read only. Download it to read it.",
                        path.name()
                    ));
                }

                (There::File(version), _) if version.size > largest => {
                    return Err(self.too_large(&wanted, version.size));
                }

                (There::File(version), _) => {
                    *next_id += 1;

                    self.fetching = Some(Fetching {
                        fetch: Fetch {
                            id: FetchId(*next_id),
                            path: wanted.clone(),
                        },
                        version,
                        came: 0,
                        download: Download::new(wanted.name(), version.size, now),
                        was_handed_out: false,
                        is_over: false,
                        contains_nul: false,
                    });
                }

                (There::Nothing, Goal::Macro { hunt, .. }) => hunt.has_the_file(wanted, None),

                (There::Nothing, Goal::File(_)) => {
                    return Err(format!("{} is not there anymore.", wanted.name()));
                }
            }
        }
    }

    fn too_large(&self, path: &FilePath, size: u64) -> String {
        let size = format::size(size);

        match self.goal {
            Goal::File(_) => format!("{} has {size}. {}.", path.name(), self.room.takes()),

            Goal::Macro { .. } => format!(
                "{} has {size}, which is no configuration this app reads.",
                path.name()
            ),
        }
    }
}

pub(super) fn main_file(session: &Session) -> FilePath {
    let told = session
        .host()
        .and_then(|host| host.config_file.rsplit(['/', '\\']).next())
        .filter(|name| !name.is_empty())
        .unwrap_or(MAIN_FILE);

    FilePath::in_root(CONFIG, told)
        .or_else(|| FilePath::in_root(CONFIG, MAIN_FILE))
        .unwrap_or_default()
}
