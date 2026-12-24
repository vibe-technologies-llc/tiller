use tiller_client::{FileBlank, FileDeed, FileKind, FileLayout, FilePath, FileRow, OfferedDeed};

use super::common::{ShownBlank, counted, piece};
use crate::{PrinterAction, connection::View};

const PICTURE_PIXELS: u32 = 96;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFiles {
    pub folder: String,
    pub title: String,
    pub way: Vec<ShownFolder>,
    pub words: String,
    pub total: u32,
    pub rows: Vec<ShownFile>,
    pub blank: Option<ShownBlank>,
    pub free_bytes: Option<u64>,
    pub can_be_changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownFolder {
    pub path: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFile {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub is_folder: bool,
    pub is_being_printed: bool,
    pub facts: String,
    pub spoken: String,
    pub picture: Option<String>,
    pub fetch: Option<String>,
    pub deeds: Vec<ShownFileDeed>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFileDeed {
    pub deed: PrinterFileDeed,
    pub label: String,
    pub refused: Option<String>,
    pub action: Option<PrinterAction>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterFileDeed {
    Print,
    Enqueue,
    View,
    Edit,
    Download,
    Rename,
    Move,
    Delete,
    Select,
}

impl From<FileDeed> for PrinterFileDeed {
    fn from(deed: FileDeed) -> Self {
        match deed {
            FileDeed::Print => Self::Print,
            FileDeed::Enqueue => Self::Enqueue,
            FileDeed::View => Self::View,
            FileDeed::Edit => Self::Edit,
            FileDeed::Download => Self::Download,
            FileDeed::Rename => Self::Rename,
            FileDeed::Move => Self::Move,
            FileDeed::Delete => Self::Delete,
            FileDeed::Select => Self::Select,
        }
    }
}

impl ShownFiles {
    pub(crate) fn of(view: &View, first: u32, count: u32) -> Option<Self> {
        let wish = view.wishes.files.as_ref()?;
        let session = view.session;
        let files = session.files();
        let layout = FileLayout::default();

        let found = wish.search.find(files, &wish.folder, &layout);
        let columns = layout.columns_in(&wish.folder);
        let total = found.items.len();

        let rows = found.items[piece(total, first, count)]
            .iter()
            .map(|item| {
                let row = FileRow::of(
                    session,
                    item,
                    &wish.folder,
                    &columns,
                    PICTURE_PIXELS,
                    view.now,
                    view.seconds_east(),
                );

                ShownFile::of(view, row)
            })
            .collect();

        Some(Self {
            folder: wish.folder.to_string(),
            title: wish.folder.title(),
            way: wish.folder.way_here().into_iter().map(Into::into).collect(),
            words: found.words,
            total: counted(total),
            rows,
            blank: FileBlank::of(session, &wish.folder, &wish.search, total)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            free_bytes: files.free_space(),
            can_be_changed: files.may_be_changed(&wish.folder),
        })
    }
}

impl ShownFile {
    fn of(view: &View, row: FileRow) -> Self {
        let is_folder = row.kind == FileKind::Folder;
        let deeds = FileDeed::with_one(view.session, &row.path)
            .into_iter()
            .map(|offered| ShownFileDeed::of(view, offered, &row.path))
            .collect();

        Self {
            path: row.path.to_string(),
            fetch: (!is_folder).then(|| row.path.served_at()),
            name: row.name,
            folder: row.folder,
            is_folder,
            is_being_printed: row.is_being_printed,
            facts: row.in_short,
            spoken: row.in_words,
            picture: row.picture,
            deeds,
        }
    }
}

impl ShownFileDeed {
    fn of(view: &View, offered: OfferedDeed, path: &FilePath) -> Self {
        let action = offered
            .deed
            .action(view.session, std::slice::from_ref(path))
            .map(Into::into);

        Self {
            deed: offered.deed.into(),
            label: offered.deed.label().to_owned(),
            refused: offered.refused,
            action,
        }
    }
}

impl From<FilePath> for ShownFolder {
    fn from(path: FilePath) -> Self {
        Self {
            name: path.title(),
            path: path.to_string(),
        }
    }
}
