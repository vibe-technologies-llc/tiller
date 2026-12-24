use std::collections::BTreeMap;

use tiller_protocol::calls::files::{Directory, GetDirectory, Permissions, Uploaded};

use crate::{CallError, FilePath, Session, Ticket, format};

const SAME_MOMENT: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Version {
    modified: f64,
    pub size: u64,
    pub is_read_only: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum There {
    NotToldYet,
    Nothing,
    File(Version),
}

#[derive(Debug, Default)]
pub struct Listings {
    asked: Option<(FilePath, Ticket<Directory>)>,
    known: BTreeMap<FilePath, BTreeMap<String, Option<Version>>>,
}

impl Version {
    pub fn of_an_upload(uploaded: &Uploaded) -> Self {
        Self {
            modified: uploaded.item.modified,
            size: uploaded.item.size,
            is_read_only: false,
        }
    }

    pub fn is_same_as(self, other: Self) -> bool {
        self.size == other.size && (self.modified - other.modified).abs() < SAME_MOMENT
    }
}

impl Listings {
    pub fn is_missing(&self, folder: &FilePath, name: &str) -> bool {
        self.known
            .get(folder)
            .is_some_and(|known| !known.contains_key(name))
    }

    pub fn look(
        &mut self,
        session: &mut Session,
        folder: &FilePath,
    ) -> Result<Option<&BTreeMap<String, Option<Version>>>, String> {
        if self.known.contains_key(folder) {
            return Ok(self.known.get(folder));
        }

        let ticket = match &self.asked {
            Some((asked, ticket)) if asked == folder => ticket,

            _ => {
                let call = GetDirectory {
                    path: Some(folder.to_string()),
                    extended: false,
                };
                let ticket = session
                    .call(&call)
                    .map_err(|problem| format::sentence(&problem.to_string()))?;

                &self.asked.insert((folder.clone(), ticket)).1
            }
        };

        let listed = match ticket.outcome() {
            None => return Ok(None),
            Some(Ok(directory)) => names_in(directory),
            Some(Err(CallError::Refused(_))) => BTreeMap::new(),

            Some(Err(problem)) => {
                let words = format::sentence(&problem.to_string());

                self.asked = None;
                return Err(words);
            }
        };

        self.asked = None;
        Ok(Some(self.known.entry(folder.clone()).or_insert(listed)))
    }

    pub fn version_of(&mut self, session: &mut Session, path: &FilePath) -> Result<There, String> {
        let Some(folder) = path.parent() else {
            return Ok(There::Nothing);
        };

        Ok(match self.look(session, &folder)? {
            None => There::NotToldYet,

            Some(listed) => listed
                .get(path.name())
                .copied()
                .flatten()
                .map_or(There::Nothing, There::File),
        })
    }
}

fn names_in(directory: &Directory) -> BTreeMap<String, Option<Version>> {
    let folders = directory
        .dirs
        .iter()
        .map(|folder| (folder.dirname.clone(), None));
    let files = directory.files.iter().map(|file| {
        let version = Version {
            modified: file.modified,
            size: file.size,
            is_read_only: file.permissions != Permissions::ReadWrite
                || directory.root_info.permissions != Permissions::ReadWrite,
        };

        (file.filename.clone(), Some(version))
    });

    folders.chain(files).collect()
}
