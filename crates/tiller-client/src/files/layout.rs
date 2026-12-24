use std::{cmp::Ordering, collections::BTreeSet, time::Duration};

use serde::{Deserialize, Serialize};

use super::{FileItem, FilePath};
use crate::natural;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileColumn {
    Modified,
    Size,
    Time,
    Weight,
    Filament,
    LayerHeight,
    LastPrinted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileOrder {
    pub by: Option<FileColumn>,
    pub is_descending: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "KeptLayout", into = "KeptLayout")]
pub struct FileLayout {
    pub columns: BTreeSet<FileColumn>,
    pub gcodes: FileOrder,
    pub others: FileOrder,
    pub shows_hidden: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
struct KeptLayout {
    columns: Vec<String>,
    gcodes_by: String,
    gcodes_descending: bool,
    others_by: String,
    others_descending: bool,
    shows_hidden: bool,
}

const NAME: &str = "name";

impl FileColumn {
    pub const ALL: [Self; 7] = [
        Self::Modified,
        Self::Size,
        Self::Time,
        Self::Weight,
        Self::Filament,
        Self::LayerHeight,
        Self::LastPrinted,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Modified => "Modified",
            Self::Size => "Size",
            Self::Time => "Print time",
            Self::Weight => "Weight",
            Self::Filament => "Filament",
            Self::LayerHeight => "Layer height",
            Self::LastPrinted => "Last printed",
        }
    }

    pub fn is_only_of_gcodes(self) -> bool {
        !matches!(self, Self::Modified | Self::Size)
    }

    fn slug(self) -> &'static str {
        match self {
            Self::Modified => "modified",
            Self::Size => "size",
            Self::Time => "time",
            Self::Weight => "weight",
            Self::Filament => "filament",
            Self::LayerHeight => "layer-height",
            Self::LastPrinted => "last-printed",
        }
    }

    fn of_a_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|column| column.slug() == slug)
    }

    fn value(self, item: &FileItem) -> Option<f64> {
        let details = item.details.as_deref();
        let seconds = |moment: Option<Duration>| moment.map(|moment| moment.as_secs_f64());

        match self {
            Self::Modified => seconds(item.modified),
            Self::Size => item.size.map(|size| {
                #[allow(clippy::cast_precision_loss)]
                let size = size as f64;

                size
            }),
            Self::Time => seconds(item.estimated()),
            Self::Weight => details?.filament_weight_total,
            Self::Filament => details?.filament_total,
            Self::LayerHeight => details?.layer_height,
            Self::LastPrinted => seconds(item.last_printed()),
        }
    }
}

impl FileOrder {
    pub const BY_NAME: Self = Self {
        by: None,
        is_descending: false,
    };

    pub fn label(by: Option<FileColumn>) -> &'static str {
        by.map_or("Name", FileColumn::label)
    }

    pub fn way_label(self) -> &'static str {
        match (self.by, self.is_descending) {
            (None, false) => "A to Z",
            (None, true) => "Z to A",
            (Some(FileColumn::Modified | FileColumn::LastPrinted), false) => "Oldest first",
            (Some(FileColumn::Modified | FileColumn::LastPrinted), true) => "Newest first",
            (Some(_), false) => "Smallest first",
            (Some(_), true) => "Largest first",
        }
    }

    pub(super) fn compare(self, one: &FileItem, other: &FileItem) -> Ordering {
        let by_name = || natural::by_name(one.name(), other.name());
        let turned = |order: Ordering| {
            if self.is_descending {
                order.reverse()
            } else {
                order
            }
        };

        let order = match self.by {
            None => turned(by_name()),

            Some(column) => match (column.value(one), column.value(other)) {
                (Some(one), Some(other)) => turned(one.total_cmp(&other)),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
        };

        other
            .is_folder()
            .cmp(&one.is_folder())
            .then(order)
            .then_with(by_name)
            .then_with(|| one.path.cmp(&other.path))
    }
}

impl Default for FileLayout {
    fn default() -> Self {
        Self {
            columns: [
                FileColumn::Modified,
                FileColumn::Size,
                FileColumn::Time,
                FileColumn::Weight,
                FileColumn::LastPrinted,
            ]
            .into(),
            gcodes: FileOrder {
                by: Some(FileColumn::Modified),
                is_descending: true,
            },
            others: FileOrder::BY_NAME,
            shows_hidden: false,
        }
    }
}

impl FileLayout {
    pub fn read(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn written(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn columns_in(&self, folder: &FilePath) -> Vec<FileColumn> {
        self.columns
            .iter()
            .copied()
            .filter(|column| folder.is_among_gcodes() || !column.is_only_of_gcodes())
            .collect()
    }

    pub fn choosable_in(folder: &FilePath) -> Vec<FileColumn> {
        FileColumn::ALL
            .into_iter()
            .filter(|column| folder.is_among_gcodes() || !column.is_only_of_gcodes())
            .collect()
    }

    pub fn order_in(&self, folder: &FilePath) -> FileOrder {
        if folder.is_among_gcodes() {
            self.gcodes
        } else {
            self.others
        }
    }

    pub fn show(&mut self, column: FileColumn, is_shown: bool) {
        if is_shown {
            self.columns.insert(column);
        } else {
            self.columns.remove(&column);
        }
    }

    pub fn sort_by(&mut self, folder: &FilePath, by: Option<FileColumn>) {
        let order = self.order_mut(folder);

        *order = if order.by == by {
            FileOrder {
                by,
                is_descending: !order.is_descending,
            }
        } else {
            FileOrder {
                by,
                is_descending: by.is_some(),
            }
        };
    }

    fn order_mut(&mut self, folder: &FilePath) -> &mut FileOrder {
        if folder.is_among_gcodes() {
            &mut self.gcodes
        } else {
            &mut self.others
        }
    }
}

impl Default for KeptLayout {
    fn default() -> Self {
        FileLayout::default().into()
    }
}

impl From<FileLayout> for KeptLayout {
    fn from(layout: FileLayout) -> Self {
        let slug = |order: FileOrder| order.by.map_or(NAME, FileColumn::slug).to_owned();

        Self {
            columns: layout
                .columns
                .iter()
                .map(|column| column.slug().to_owned())
                .collect(),
            gcodes_by: slug(layout.gcodes),
            gcodes_descending: layout.gcodes.is_descending,
            others_by: slug(layout.others),
            others_descending: layout.others.is_descending,
            shows_hidden: layout.shows_hidden,
        }
    }
}

impl From<KeptLayout> for FileLayout {
    fn from(kept: KeptLayout) -> Self {
        let order = |by: &str, is_descending| FileOrder {
            by: FileColumn::of_a_slug(by),
            is_descending,
        };

        Self {
            columns: kept
                .columns
                .iter()
                .filter_map(|slug| FileColumn::of_a_slug(slug))
                .collect(),
            gcodes: order(&kept.gcodes_by, kept.gcodes_descending),
            others: order(&kept.others_by, kept.others_descending),
            shows_hidden: kept.shows_hidden,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_kept_by_another_version_is_read_as_far_as_it_is_known() {
        let kept = r#"{"columns": ["size", "a-later-one"], "gcodes_by": "a-later-one"}"#;
        let layout = FileLayout::read(kept);

        assert_eq!(layout.columns, [FileColumn::Size].into());
        assert_eq!(layout.gcodes.by, None);
        assert_eq!(layout.others, FileOrder::BY_NAME);
        assert!(!layout.shows_hidden);

        let mut changed = FileLayout::default();

        changed.show(FileColumn::Time, false);
        changed.sort_by(&FilePath::gcodes(), Some(FileColumn::LayerHeight));
        changed.shows_hidden = true;

        assert_eq!(FileLayout::read(&changed.written()), changed);
        assert_eq!(FileLayout::read("no layout"), FileLayout::default());
    }

    #[test]
    fn a_heading_pressed_again_turns_the_order_around() {
        let mut layout = FileLayout::default();
        let gcodes = FilePath::gcodes();
        let config = FilePath::parse("config").unwrap();

        layout.sort_by(&gcodes, Some(FileColumn::Size));

        assert_eq!(layout.gcodes.way_label(), "Largest first");

        layout.sort_by(&gcodes, Some(FileColumn::Size));

        assert_eq!(layout.gcodes.way_label(), "Smallest first");
        assert_eq!(layout.order_in(&config), FileOrder::BY_NAME);

        layout.sort_by(&gcodes, None);

        assert_eq!(layout.gcodes.way_label(), "A to Z");
        assert_eq!(
            layout.columns_in(&config),
            [FileColumn::Modified, FileColumn::Size]
        );
    }
}
