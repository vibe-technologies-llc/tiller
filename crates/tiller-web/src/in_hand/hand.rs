use std::time::Duration;

use tiller_client::{DropWords, FilePath, Icon, Page, Session};

pub const OPENS_AFTER: Duration = Duration::from_millis(800);

#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    Items { items: Vec<FilePath>, icon: Icon },
    Arrivals,
    Queued { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Folder(FilePath),
    Page(FilePath),
    Link(Page),
    Row,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Open,
    Takes,
    Refuses,
}

impl Mark {
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Takes => "takes",
            Self::Refuses => "refuses",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Move {
        items: Vec<FilePath>,
        into: FilePath,
    },
    Queue(Vec<FilePath>),
    Upload(FilePath),
}

#[derive(Clone, Debug, PartialEq)]
struct Dwell {
    on: Target,
    opens_at: Option<Duration>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hand {
    held: Option<Held>,
    aim: Option<(Target, DropWords)>,
    dwell: Option<Dwell>,
}

fn opens_by_holding(target: &Target) -> bool {
    matches!(target, Target::Folder(_) | Target::Link(Page::Files))
}

impl Hand {
    pub fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    pub fn says(&self) -> Option<&DropWords> {
        self.aim.as_ref().map(|(_, says)| says)
    }

    pub fn is_about_to_open(&self) -> bool {
        self.dwell
            .as_ref()
            .is_some_and(|dwell| dwell.opens_at.is_some())
    }

    pub fn take(&mut self, held: Held) {
        *self = Self {
            held: Some(held),
            ..Self::default()
        };
    }

    pub fn let_go(&mut self) {
        *self = Self::default();
    }

    pub fn judge(&self, session: &Session, target: &Target) -> Option<DropWords> {
        match (self.held.as_ref()?, target) {
            (Held::Items { items, .. }, Target::Folder(folder)) => {
                (!items.contains(folder)).then(|| DropWords::moving(session, items, folder))
            }

            (Held::Items { items, .. }, Target::Link(Page::Queue)) => {
                Some(DropWords::queueing(session, items))
            }

            (Held::Arrivals, Target::Folder(folder) | Target::Page(folder)) => {
                Some(DropWords::uploading(session, None, folder))
            }

            (Held::Arrivals, Target::Link(Page::Files)) => {
                Some(DropWords::uploading(session, None, &FilePath::gcodes()))
            }

            _ => None,
        }
    }

    pub fn aim(&mut self, session: &Session, target: &Target, now: Duration) {
        let Some(says) = self.judge(session, target) else {
            self.aim_at_nothing();
            return;
        };

        let may_open = opens_by_holding(target) && !says.is_refused;

        if self.dwell.as_ref().is_none_or(|dwell| dwell.on != *target) {
            self.dwell = Some(Dwell {
                on: target.clone(),
                opens_at: may_open.then(|| now + OPENS_AFTER),
            });
        } else if !may_open && let Some(dwell) = &mut self.dwell {
            dwell.opens_at = None;
        }

        self.aim = Some((target.clone(), says));
    }

    pub fn aim_at_nothing(&mut self) {
        self.aim = None;
        self.dwell = None;
    }

    pub fn tell(&mut self, says: DropWords) {
        self.aim = Some((Target::Row, says));
    }

    pub fn open_what_was_held_over(&mut self, now: Duration) -> Option<Target> {
        let dwell = self.dwell.as_mut()?;

        dwell.opens_at.take_if(|at| *at <= now)?;

        Some(dwell.on.clone())
    }

    pub fn mark(&self, session: &Session, target: &Target) -> Option<Mark> {
        match &self.aim {
            Some((aimed, says)) if aimed == target => Some(if says.is_refused {
                Mark::Refuses
            } else {
                Mark::Takes
            }),

            _ => self
                .judge(session, target)
                .filter(|says| !says.is_refused)
                .map(|_| Mark::Open),
        }
    }

    pub fn mark_of_the_page(&self) -> Option<bool> {
        match &self.aim {
            Some((Target::Page(_), says)) => Some(!says.is_refused),
            _ => None,
        }
    }

    pub fn let_fall(&mut self, session: &Session, target: &Target) -> Option<Deed> {
        let says = self.judge(session, target);
        let held = self.held.take();

        self.let_go();

        if says?.is_refused {
            return None;
        }

        Some(match (held?, target) {
            (Held::Items { items, .. }, Target::Folder(folder)) => Deed::Move {
                items,
                into: folder.clone(),
            },

            (Held::Items { items, .. }, _) => Deed::Queue(items),

            (Held::Arrivals, Target::Folder(folder) | Target::Page(folder)) => {
                Deed::Upload(folder.clone())
            }

            (Held::Arrivals, _) => Deed::Upload(FilePath::gcodes()),

            (Held::Queued { .. }, _) => return None,
        })
    }
}
