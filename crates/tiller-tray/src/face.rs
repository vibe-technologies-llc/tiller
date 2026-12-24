use crate::{Badge, TrayError};

pub type OnEvent = Box<dyn Fn(TrayEvent) + Send + Sync>;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct EntryId(pub u16);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoticeId(pub u64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Bus {
    #[default]
    OfTheSession,
    At(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub badge: Badge,
    pub headline: String,
    pub words: String,
    pub beside: String,
    pub menu: Vec<MenuLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuLine {
    Entry {
        id: EntryId,
        label: String,
        is_enabled: bool,
    },
    Separator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: NoticeId,
    pub title: String,
    pub words: String,
    pub is_urgent: bool,
}

#[derive(Debug)]
pub enum TrayEvent {
    Appeared,
    Disappeared,
    Activated,
    Chosen(EntryId),
    NoticePressed(NoticeId),
    Trouble(TrayError),
}
