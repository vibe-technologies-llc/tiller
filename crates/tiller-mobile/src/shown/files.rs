use tiller_client::{
    Action, ArchiveWords, DownloadWay, FileBlank, FileDeed, FileKind, FileLayout, FilePath,
    FileRow, FileWork, OfferedDeed, Selection,
};

use super::common::{ShownBlank, counted, piece};
use crate::{PrinterAction, ShownButton, connection::View};

const PICTURE_PIXELS: u32 = 96;
const MOVE_HERE: &str = "Move here";
const READING: &str = "Reading the folder";
const NO_FOLDERS_HERE: &str = "No folders in here";
const SENT_BY_THE_SLICER: &str = "Send one from the slicer.";
const SENT_OR_CHOSEN: &str = "Send one from the slicer or choose one to upload.";
const CHOSEN: &str = "Choose one to upload.";
const CAN_CHOOSE_A_FILE: bool = !cfg!(target_os = "ios");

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

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownChosen {
    pub items: Vec<String>,
    pub folders: Vec<String>,
    pub words: String,
    pub deeds: Vec<ShownFileDeed>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFolderChoice {
    pub title: String,
    pub words: String,
    pub above: Option<ShownFolder>,
    pub folders: Vec<ShownFolder>,
    pub go: ShownButton,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterDownloadWay {
    Direct {
        file: String,
        name: String,
    },
    Pack {
        items: Vec<String>,
        suggested_name: String,
    },
}

impl PrinterDownloadWay {
    pub(crate) fn of(view: &View, items: &[String]) -> Option<Self> {
        let files = view.session.files();
        let paths: Vec<FilePath> = items
            .iter()
            .filter_map(|item| FilePath::parse(item))
            .filter(|path| files.item(path).is_some())
            .collect();

        match FileDeed::download_way(view.session, &paths)? {
            DownloadWay::Direct(path) => Some(Self::Direct {
                name: path.name().to_owned(),
                file: path.to_string(),
            }),

            DownloadWay::Pack(call) => Some(Self::Pack {
                items: call.items,
                suggested_name: ArchiveWords::suggested_name(view.now, view.seconds_east()),
            }),
        }
    }
}

impl ShownChosen {
    pub(crate) fn of(view: &View, items: &[String]) -> Self {
        let files = view.session.files();
        let there: Vec<FilePath> = items
            .iter()
            .filter_map(|item| FilePath::parse(item))
            .filter(|path| files.item(path).is_some())
            .collect();

        let mut selection = Selection::default();

        for path in &there {
            selection.toggle(path);
        }

        let deeds = FileDeed::with_several(view.session, &there)
            .into_iter()
            .map(|offered| ShownFileDeed::of(view, offered, &there))
            .collect();
        let folders = there
            .iter()
            .filter(|path| files.item(path).is_some_and(|item| item.is_folder()))
            .map(ToString::to_string)
            .collect();

        Self {
            items: there.iter().map(ToString::to_string).collect(),
            folders,
            words: selection.words(),
            deeds,
        }
    }
}

impl ShownFolderChoice {
    pub(crate) fn of(view: &View, folder: &FilePath, items: &[String]) -> Self {
        let files = view.session.files();
        let items: Vec<FilePath> = items
            .iter()
            .filter_map(|item| FilePath::parse(item))
            .collect();

        let folders: Vec<ShownFolder> = files
            .folders_in(folder, FileLayout::default().shows_hidden)
            .iter()
            .filter(|item| !items.contains(&item.path))
            .map(|item| item.path.clone().into())
            .collect();
        let words = match (files.is_known(folder), folders.is_empty()) {
            (false, _) => READING,
            (true, true) => NO_FOLDERS_HERE,
            (true, false) => "",
        };
        let action: Action = FileWork::move_to(items, folder.clone());

        Self {
            title: format!("Into {}", folder.title()),
            words: words.to_owned(),
            above: folder.parent().map(Into::into),
            folders,
            go: view.labelled(MOVE_HERE, action),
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
                .map(|blank| blank_on_a_phone(blank, &wish.folder, CAN_CHOOSE_A_FILE)),
            free_bytes: files.free_space(),
            can_be_changed: files.may_be_changed(&wish.folder),
        })
    }
}

fn blank_on_a_phone(blank: FileBlank, folder: &FilePath, can_choose_a_file: bool) -> ShownBlank {
    let words = match (
        blank.can_upload,
        folder.is_among_gcodes(),
        can_choose_a_file,
    ) {
        (false, _, _) => blank.words,
        (true, true, true) => SENT_OR_CHOSEN.to_owned(),
        (true, true, false) => SENT_BY_THE_SLICER.to_owned(),
        (true, false, true) => CHOSEN.to_owned(),
        (true, false, false) => String::new(),
    };

    ShownBlank::new(blank.title, words, blank.can_try_again)
}

impl ShownFile {
    fn of(view: &View, row: FileRow) -> Self {
        let is_folder = row.kind == FileKind::Folder;
        let deeds = FileDeed::with_one(view.session, &row.path)
            .into_iter()
            .map(|offered| ShownFileDeed::of(view, offered, std::slice::from_ref(&row.path)))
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
    fn of(view: &View, offered: OfferedDeed, paths: &[FilePath]) -> Self {
        let action = offered.deed.action(view.session, paths).map(Into::into);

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

#[cfg(test)]
mod tests {
    use tiller_client::{FileBlank, FilePath};

    use super::blank_on_a_phone;

    fn words(folder: &str, can_choose_a_file: bool) -> String {
        let folder = FilePath::parse(folder).unwrap();
        let blank = FileBlank {
            title: "Nothing here",
            words: "Drop one onto the page.".to_owned(),
            can_upload: true,
            can_try_again: false,
        };

        blank_on_a_phone(blank, &folder, can_choose_a_file).words
    }

    #[test]
    fn a_phone_without_uploads_is_not_invited_to_choose_a_file() {
        assert_eq!(words("gcodes", false), "Send one from the slicer.");
        assert_eq!(words("config", false), "");
        assert!(words("gcodes", true).contains("upload"));
        assert!(words("config", true).contains("upload"));
    }
}
