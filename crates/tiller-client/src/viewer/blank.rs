use super::{
    ViewerRoom,
    desk::{Stage, Viewer, size_of},
};
use crate::{FilePath, Phase, Reason, Session, ShownTransfer, action::server_listens, format};

const FROM_A_MENU: &str =
    "The menu of a file on the files page has \u{201c}View toolpaths\u{201d}.";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewerBlank {
    pub title: String,
    pub words: String,
    pub offer: Option<ViewerOffer>,
    pub transfer: Option<ShownTransfer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerOffer {
    pub path: FilePath,
    pub label: String,
    pub refused: Option<String>,
}

impl ViewerOffer {
    pub(super) fn to_load(session: &Session, path: &FilePath) -> Self {
        let verb = size_of(session, path).map_or_else(
            || "Load it".to_owned(),
            |size| format!("Load {}", format::size(size)),
        );

        Self {
            label: verb,
            refused: refuses_to_load(session),
            path: path.clone(),
        }
    }

    pub(super) fn called(session: &Session, path: FilePath, label: String) -> Self {
        Self {
            label,
            refused: refuses_to_load(session),
            path,
        }
    }
}

impl ViewerBlank {
    pub const READING: &str = "Reading";
    pub const STOP_READING: &str = "Stop reading";

    pub fn of(session: &Session, viewer: &Viewer, now: std::time::Duration) -> Option<Self> {
        let named = viewer.named();

        match &viewer.stage {
            Stage::Loading { asked, download } => Some(Self {
                title: format!("Reading {}", asked.path.name()),
                words: "The toolpaths appear once the whole file is read.".to_owned(),
                offer: None,
                transfer: Some(download.shown(now)),
            }),

            Stage::Failed { path, words } if named.is_none_or(|named| named == path) => {
                Some(Self {
                    title: format!("{} was not read", path.name()),
                    words: words.clone(),
                    offer: Some(ViewerOffer::called(
                        session,
                        path.clone(),
                        "Try again".to_owned(),
                    )),
                    transfer: None,
                })
            }

            Stage::Open { asked, file } if named.is_none_or(|named| *named == asked.path) => {
                (file.layers() == 0).then(|| {
                    Self::saying(
                        format!("Nothing to draw in {}", asked.path.name()),
                        "The file has no move that prints.",
                    )
                })
            }

            _ => Some(named.map_or_else(
                || Self::without_a_file(session),
                |path| Self::before_loading(session, viewer.room(), path),
            )),
        }
    }

    fn without_a_file(session: &Session) -> Self {
        if let Some(path) = session.file_in_print() {
            return Self {
                offer: Some(ViewerOffer::to_load(session, &path)),
                ..Self::saying(
                    format!("{} is on the printer", path.name()),
                    "Its toolpaths can be seen here layer by layer, and followed as they are \
                     printed.",
                )
            };
        }

        match session.phase() {
            Phase::Live | Phase::Waiting => Self::saying("No file is open".to_owned(), FROM_A_MENU),

            Phase::Opening | Phase::Offline | Phase::Refused => Self::saying(
                "No file is open".to_owned(),
                "A file can be opened once the printer answers.",
            ),
        }
    }

    fn before_loading(session: &Session, room: ViewerRoom, path: &FilePath) -> Self {
        let words = match room {
            ViewerRoom::Phone => {
                "The whole file is fetched from the printer. A phone or tablet draws a large one simpler \
                 than a computer does."
            }

            ViewerRoom::Computer | ViewerRoom::Browser => {
                "The whole file is fetched from the printer."
            }
        };

        Self {
            offer: Some(ViewerOffer::to_load(session, path)),
            ..Self::saying(path.name().to_owned(), words)
        }
    }

    fn saying(title: String, words: &str) -> Self {
        Self {
            title,
            words: words.to_owned(),
            offer: None,
            transfer: None,
        }
    }
}

fn refuses_to_load(session: &Session) -> Option<String> {
    server_listens(session.phase())
        .err()
        .map(|reason: Reason| reason.to_string())
}
