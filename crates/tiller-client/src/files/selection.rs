use std::{collections::BTreeSet, sync::Arc};

use super::{FileItem, FilePath};
use crate::format;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    chosen: BTreeSet<FilePath>,
    lead: Option<FilePath>,
    anchor: Option<FilePath>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jump {
    Up,
    Down,
    PageUp(usize),
    PageDown(usize),
    First,
    Last,
}

impl Jump {
    pub fn from(self, index: Option<usize>, last: usize) -> usize {
        let Some(index) = index else {
            return match self {
                Self::Last | Self::Up | Self::PageUp(_) => last,
                Self::First | Self::Down | Self::PageDown(_) => 0,
            };
        };

        match self {
            Self::Up => index.saturating_sub(1),
            Self::Down => index + 1,
            Self::PageUp(rows) => index.saturating_sub(rows),
            Self::PageDown(rows) => index + rows,
            Self::First => 0,
            Self::Last => last,
        }
        .min(last)
    }
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.chosen.is_empty()
    }

    pub fn count(&self) -> usize {
        self.chosen.len()
    }

    pub fn has(&self, path: &FilePath) -> bool {
        self.chosen.contains(path)
    }

    pub fn lead(&self) -> Option<&FilePath> {
        self.lead.as_ref()
    }

    pub fn place_of_the_lead(&self, items: &[Arc<FileItem>]) -> Option<usize> {
        place_of(items, self.lead.as_ref()?)
    }

    pub fn targets(&self) -> Vec<FilePath> {
        if self.chosen.is_empty() {
            self.lead.iter().cloned().collect()
        } else {
            self.chosen.iter().cloned().collect()
        }
    }

    pub fn targets_with(&self, path: &FilePath) -> Vec<FilePath> {
        if self.has(path) {
            self.targets()
        } else {
            vec![path.clone()]
        }
    }

    pub fn clear(&mut self) {
        self.chosen.clear();
        self.anchor.clone_from(&self.lead);
    }

    pub fn lead_to(&mut self, path: &FilePath) {
        self.lead = Some(path.clone());
        self.anchor = Some(path.clone());
    }

    pub fn toggle(&mut self, path: &FilePath) {
        if !self.chosen.remove(path) {
            self.chosen.insert(path.clone());
        }

        self.lead_to(path);
    }

    pub fn choose_all(&mut self, items: &[Arc<FileItem>]) {
        self.chosen = items.iter().map(|item| item.path.clone()).collect();
    }

    pub fn has_all(&self, items: &[Arc<FileItem>]) -> bool {
        !items.is_empty() && self.chosen.len() == items.len()
    }

    pub fn extend_to(&mut self, items: &[Arc<FileItem>], path: &FilePath) {
        let from = self
            .anchor
            .as_ref()
            .or(self.lead.as_ref())
            .and_then(|anchor| place_of(items, anchor));

        if let (Some(from), Some(to)) = (from, place_of(items, path)) {
            self.chosen = items[from.min(to)..=from.max(to)]
                .iter()
                .map(|item| item.path.clone())
                .collect();
            self.anchor = Some(items[from].path.clone());
            self.lead = Some(path.clone());
        } else {
            self.chosen = [path.clone()].into();
            self.lead_to(path);
        }
    }

    pub fn go(&mut self, items: &[Arc<FileItem>], jump: Jump, extends: bool) -> Option<usize> {
        let last = items.len().checked_sub(1)?;
        let index = jump.from(self.place_of_the_lead(items), last);
        let path = &items[index].path;

        if extends {
            self.extend_to(items, path);
        } else {
            self.lead_to(path);
        }

        Some(index)
    }

    pub fn keep(&mut self, items: &[Arc<FileItem>]) {
        let is_there = |path: &FilePath| items.iter().any(|item| item.path == *path);

        if !self.chosen.is_empty() {
            let shown: BTreeSet<_> = items.iter().map(|item| &item.path).collect();

            self.chosen.retain(|path| shown.contains(path));
        }

        self.lead.take_if(|lead| !is_there(lead));
        self.anchor.take_if(|anchor| !is_there(anchor));
    }

    pub fn words(&self) -> String {
        format!("{} selected", format::counted(self.count(), "item"))
    }
}

fn place_of(items: &[Arc<FileItem>], path: &FilePath) -> Option<usize> {
    items.iter().position(|item| item.path == *path)
}
