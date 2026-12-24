use super::{FilePath, FileSearch, Files};
use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
    pub can_upload: bool,
}

impl FileBlank {
    pub fn of(
        session: &Session,
        folder: &FilePath,
        search: &FileSearch,
        found: usize,
    ) -> Option<Self> {
        let files = session.files();

        if found > 0 {
            return None;
        }

        if let Some(blank) = Self::without_the_files(session, files, folder) {
            return Some(blank);
        }

        if !files.is_known(folder) {
            return Some(Self::not_read_yet(session, "Reading the folder"));
        }

        if search.is_narrowed() {
            return Some(if files.is_read_below(folder) {
                Self::saying(
                    "No file like that",
                    "Try fewer words, or look from a folder further up.",
                )
            } else {
                Self::saying("Looking through the folders", "Nothing was found so far.")
            });
        }

        let can_upload = files.may_be_changed(folder);

        Some(Self {
            can_upload,
            ..if !can_upload {
                Self::saying("Nothing in this folder", "")
            } else if folder.is_among_gcodes() {
                Self::saying(
                    "No files here yet",
                    "Send one from the slicer, drop one onto this page or choose one to upload.",
                )
            } else {
                Self::saying(
                    "No files here yet",
                    "Drop one onto this page or choose one to upload.",
                )
            }
        })
    }

    pub fn of_one(session: &Session, path: &FilePath) -> Option<Self> {
        let files = session.files();

        if files.item(path).is_some() {
            return None;
        }

        let folder = path.parent().unwrap_or_else(|| path.clone());

        Some(
            if let Some(blank) = Self::without_the_files(session, files, &folder) {
                blank
            } else if files.is_known(&folder) {
                Self::saying(
                    "This file is not there",
                    "It was deleted or moved, or the link is mistyped.",
                )
            } else {
                Self::not_read_yet(session, "Reading the file")
            },
        )
    }

    fn without_the_files(session: &Session, files: &Files, folder: &FilePath) -> Option<Self> {
        if files.is_absent() {
            return Some(Self::saying("No files here", "This server shows none."));
        }

        let is_there = files.roots().any(|root| root == folder.root());

        if let Some(problem) = files.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("The files could not be read", problem)
            });
        }

        if let Some(problem) = files.problem_in(folder) {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("This folder could not be read", problem)
            });
        }

        let has_answered = files.roots().next().is_some() && session.phase() == Phase::Live;

        (has_answered && !is_there).then(|| {
            Self::saying(
                "This folder is not there",
                "The server knows no such place for files.",
            )
        })
    }

    fn not_read_yet(session: &Session, reading: &'static str) -> Self {
        match session.phase() {
            Phase::Offline | Phase::Refused => Self::saying(
                "No files to show",
                "They appear here once the printer answers.",
            ),

            Phase::Opening | Phase::Waiting | Phase::Live => Self::saying(reading, ""),
        }
    }

    fn saying(title: &'static str, words: &str) -> Self {
        Self {
            title,
            words: words.to_owned(),
            can_try_again: false,
            can_upload: false,
        }
    }
}
