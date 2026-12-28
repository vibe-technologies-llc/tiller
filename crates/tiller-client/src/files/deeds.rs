use super::{
    DownloadWay, FilePath, FileWork,
    pack::{download_way, is_packed, refuses_packing},
    work::may_go,
};
use crate::{Action, Icon, Reason, Session, Subject};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FileDeed {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedDeed {
    pub deed: FileDeed,
    pub refused: Option<String>,
}

impl FileDeed {
    pub fn label(self) -> &'static str {
        match self {
            Self::Print => "Print",
            Self::Enqueue => "Add to queue",
            Self::View => "View toolpaths",
            Self::Edit => "Edit",
            Self::Download => "Download",
            Self::Rename => "Rename",
            Self::Move => "Move",
            Self::Delete => "Delete",
            Self::Select => "Select",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Print => Icon::Printer,
            Self::Enqueue => Icon::Queue,
            Self::View => Icon::Viewer,
            Self::Edit => Icon::Code,
            Self::Download => Icon::Download,
            Self::Rename => Icon::Pencil,
            Self::Move => Icon::MoveTo,
            Self::Delete => Icon::Bin,
            Self::Select => Icon::Check,
        }
    }

    pub fn with_one(session: &Session, path: &FilePath) -> Vec<OfferedDeed> {
        let is_a_folder = session
            .files()
            .item(path)
            .is_some_and(|item| item.is_folder());

        [
            Self::Print,
            Self::Enqueue,
            Self::View,
            Self::Edit,
            Self::Download,
            Self::Rename,
            Self::Move,
            Self::Delete,
        ]
        .into_iter()
        .filter(|deed| match deed {
            Self::Print | Self::Enqueue => path.is_a_gcode() && !is_a_folder,
            Self::View => path.has_toolpaths() && !is_a_folder,

            Self::Edit => {
                (Subject::of_a_file(path).is_some() || path.root() == "config") && !is_a_folder
            }

            _ => true,
        })
        .map(|deed| deed.offered(session, std::slice::from_ref(path)))
        .collect()
    }

    pub fn with_several(session: &Session, paths: &[FilePath]) -> Vec<OfferedDeed> {
        [Self::Enqueue, Self::Download, Self::Move, Self::Delete]
            .into_iter()
            .filter(|deed| *deed != Self::Enqueue || paths.iter().all(FilePath::is_among_gcodes))
            .map(|deed| deed.offered(session, paths))
            .collect()
    }

    pub fn download_way(session: &Session, paths: &[FilePath]) -> Option<DownloadWay> {
        download_way(session, paths)
    }

    pub fn action(self, session: &Session, paths: &[FilePath]) -> Option<Action> {
        match self {
            Self::Print => paths.first().map(|path| Action::Start {
                file: path.in_its_root().to_owned(),
            }),
            Self::Enqueue => Some(FileWork::enqueue(paths.iter().cloned())),
            Self::Delete => Some(FileWork::delete(session, paths.iter().cloned())),

            Self::View | Self::Edit | Self::Download | Self::Rename | Self::Move | Self::Select => {
                None
            }
        }
    }

    fn offered(self, session: &Session, paths: &[FilePath]) -> OfferedDeed {
        if let [path] = paths
            && self == Self::Edit
            && path.root() == "config"
        {
            let refused = if Subject::of_a_file(path).is_none() {
                Some("Only .cfg, .conf, .ini, .toml and .txt files can be edited here".to_owned())
            } else if session
                .files()
                .item(path)
                .is_some_and(|item| item.is_read_only)
            {
                Some("This file is read only".to_owned())
            } else if !session.files().may_be_changed(path)
                || path.parent().is_some_and(|folder| {
                    session
                        .files()
                        .item(&folder)
                        .is_some_and(|item| item.is_read_only)
                })
            {
                Some(Reason::ReadOnly.to_string())
            } else {
                None
            };

            return OfferedDeed {
                deed: self,
                refused,
            };
        }

        let refused = match self.action(session, paths) {
            Some(action) => session.offer(&action).reason().cloned(),
            None if matches!(self, Self::Rename | Self::Move) => refuses_to_go(session, paths),

            None if self == Self::Download && is_packed(session, paths) => {
                refuses_packing(session, paths)
            }

            None => None,
        };

        OfferedDeed {
            deed: self,
            refused: refused.map(|reason| reason.to_string()),
        }
    }
}

fn refuses_to_go(session: &Session, paths: &[FilePath]) -> Option<Reason> {
    paths.iter().find_map(|path| may_go(session, path).err())
}
