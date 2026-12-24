use tiller_client::{Action, FilePath, FileWork, Session};

use crate::MobileError;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterFileWork {
    Delete { items: Vec<String> },
    Move { items: Vec<String>, to: String },
    Rename { item: String, name: String },
    NewFolder { folder: String, name: String },
    Enqueue { files: Vec<String> },
}

pub(crate) fn file_path(text: &str) -> Result<FilePath, MobileError> {
    FilePath::parse(text).ok_or(MobileError::NotAPath)
}

fn file_paths(texts: &[String]) -> Result<Vec<FilePath>, MobileError> {
    texts.iter().map(|text| file_path(text)).collect()
}

fn written(paths: Vec<FilePath>) -> Vec<String> {
    paths.iter().map(ToString::to_string).collect()
}

impl PrinterFileWork {
    pub(super) fn action(&self, session: &Session) -> Result<Action, MobileError> {
        Ok(match self {
            Self::Delete { items } => FileWork::delete(session, file_paths(items)?),
            Self::Move { items, to } => FileWork::move_to(file_paths(items)?, file_path(to)?),
            Self::Rename { item, name } => FileWork::rename(file_path(item)?, name),
            Self::NewFolder { folder, name } => FileWork::new_folder(file_path(folder)?, name),
            Self::Enqueue { files } => FileWork::enqueue(file_paths(files)?),
        })
    }
}

impl From<FileWork> for PrinterFileWork {
    fn from(work: FileWork) -> Self {
        match work {
            FileWork::Delete { items, .. } => Self::Delete {
                items: written(items),
            },

            FileWork::Move { items, to } => Self::Move {
                items: written(items),
                to: to.to_string(),
            },

            FileWork::Rename { item, name } => Self::Rename {
                item: item.to_string(),
                name,
            },

            FileWork::NewFolder { folder, name } => Self::NewFolder {
                folder: folder.to_string(),
                name,
            },

            FileWork::Enqueue { files } => Self::Enqueue {
                files: written(files),
            },
        }
    }
}
