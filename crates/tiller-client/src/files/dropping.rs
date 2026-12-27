use super::{FilePath, FileWork, Uploads, work::may_go};
use crate::{Action, Reason, Session, format};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DropWords {
    pub words: String,
    pub is_refused: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrivals {
    pub files: usize,
    pub folders: usize,
    pub size: u64,
}

impl DropWords {
    pub const ITEMS_HINT: &str = "Drop on a folder or on the queue";
    pub const HOLD_TO_OPEN: &str = "hold to open";

    pub fn moving(session: &Session, items: &[FilePath], folder: &FilePath) -> Self {
        let action = FileWork::move_to(items.to_vec(), folder.clone());
        let refused_wherever_it_goes = items.iter().find_map(|item| {
            if item.covers(folder) {
                return Some(Reason::IntoItself(item.name().to_owned()));
            }

            if item.parent().as_ref() == Some(folder) {
                return Some(Reason::AlreadyThere(item.name().to_owned()));
            }

            may_go(session, item).err()
        });

        if let Some(reason) = refused_wherever_it_goes {
            return Self::refuses(reason.to_string());
        }

        match session.offer(&action).reason() {
            None | Some(Reason::FolderNotRead(_)) => {
                Self::takes(format!("Move to {}", folder.title()))
            }

            Some(reason) => Self::refuses(reason.to_string()),
        }
    }

    pub fn queueing(session: &Session, items: &[FilePath]) -> Self {
        match session.offer(&Self::queue(items)).reason() {
            None => Self::takes(match items {
                [_] => "Add to the queue".to_owned(),
                several => format!("Add {} files to the queue", several.len()),
            }),

            Some(reason) => Self::refuses(reason.to_string()),
        }
    }

    pub fn queue(items: &[FilePath]) -> Action {
        FileWork::enqueue(items.to_vec())
    }

    pub fn uploading(session: &Session, arrivals: Option<Arrivals>, folder: &FilePath) -> Self {
        if let Some(reason) = session.refuses_files_in(folder) {
            return Self::refuses(reason.to_string());
        }

        match arrivals {
            Some(Arrivals {
                files: 0, folders, ..
            }) if folders > 0 => Self::refuses(Uploads::NO_FOLDERS.to_owned()),

            Some(Arrivals { folders, .. }) if folders > 0 => Self::takes(format!(
                "Upload to {}, without {}",
                folder.title(),
                if folders == 1 {
                    "the folder"
                } else {
                    "the folders"
                }
            )),

            _ => Self::takes(format!("Upload to {}", folder.title())),
        }
    }

    pub fn place_in_the_queue(place: usize, count: usize) -> Self {
        Self::takes(format!("Place {} of {count}", place + 1))
    }

    fn takes(words: String) -> Self {
        Self {
            words,
            is_refused: false,
        }
    }

    fn refuses(words: String) -> Self {
        Self {
            words,
            is_refused: true,
        }
    }
}

impl Arrivals {
    pub fn in_words(self) -> String {
        let counted = super::search::many(self.files, self.folders);

        if self.files == 0 {
            counted
        } else {
            format!("{counted} · {}", format::size(self.size))
        }
    }
}
