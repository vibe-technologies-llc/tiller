use std::sync::Arc;

use super::{Depth, FileItem, FileLayout, FilePath, Files};
use crate::format;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileSearch {
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct FoundFiles {
    pub items: Arc<Vec<Arc<FileItem>>>,
    pub words: String,
}

impl PartialEq for FoundFiles {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.items, &other.items) && self.words == other.words
    }
}

impl FileSearch {
    pub fn is_narrowed(&self) -> bool {
        !self.text.trim().is_empty()
    }

    pub fn depth(&self) -> Depth {
        if self.is_narrowed() {
            Depth::Below
        } else {
            Depth::Here
        }
    }

    pub fn find(&self, files: &Files, folder: &FilePath, layout: &FileLayout) -> FoundFiles {
        let text = self.text.to_lowercase();
        let wanted: Vec<_> = text.split_whitespace().collect();
        let is_shown = |item: &&Arc<FileItem>| {
            let is_hidden = || {
                item.path
                    .beneath(folder)
                    .is_some_and(|rest| rest.split('/').any(|segment| segment.starts_with('.')))
            };

            wanted.iter().all(|word| item.searched.contains(word))
                && (layout.shows_hidden || !is_hidden())
        };

        let mut items: Vec<_> = if wanted.is_empty() {
            files.items_in(folder).filter(is_shown).cloned().collect()
        } else {
            files
                .items_below(folder)
                .filter(is_shown)
                .cloned()
                .collect()
        };
        let order = layout.order_in(folder);

        items.sort_unstable_by(|one, other| order.compare(one, other));

        FoundFiles {
            words: self.words(files, folder, &items),
            items: Arc::new(items),
        }
    }

    fn words(&self, files: &Files, folder: &FilePath, items: &[Arc<FileItem>]) -> String {
        let folders = items.iter().filter(|item| item.is_folder()).count();
        let shown = many(items.len() - folders, folders);

        if !self.is_narrowed() {
            return if files.is_known(folder) {
                shown
            } else {
                String::new()
            };
        }

        if !files.is_read_below(folder) {
            format!("{shown} so far, still looking")
        } else if files.is_whole_below(folder) {
            format!("{shown} found")
        } else {
            format!("{shown} found, but not every folder could be looked through")
        }
    }
}

pub(super) fn many(files: usize, folders: usize) -> String {
    match (files, folders) {
        (_, 0) => format::counted(files, "file"),
        (0, _) => format::counted(folders, "folder"),
        _ => format!(
            "{} and {}",
            format::counted(folders, "folder"),
            format::counted(files, "file")
        ),
    }
}
