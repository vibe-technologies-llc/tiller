use super::{PrintQueue, QueueWork};
use crate::{Action, Icon, Session};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum QueueDeed {
    ToFront,
    Up,
    Down,
    ToEnd,
    OneMore,
    OneLess,
    Remove,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedQueueDeed {
    pub deed: QueueDeed,
    pub refused: Option<String>,
}

impl QueueDeed {
    pub const ALL: [Self; 7] = [
        Self::ToFront,
        Self::Up,
        Self::Down,
        Self::ToEnd,
        Self::OneMore,
        Self::OneLess,
        Self::Remove,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ToFront => "To the front",
            Self::Up => "Move up",
            Self::Down => "Move down",
            Self::ToEnd => "To the end",
            Self::OneMore => "One more",
            Self::OneLess => "One less",
            Self::Remove => "Take out",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::ToFront => Icon::ToFront,
            Self::Up => Icon::Up,
            Self::Down => Icon::Down,
            Self::ToEnd => Icon::ToEnd,
            Self::OneMore => Icon::Plus,
            Self::OneLess => Icon::Minus,
            Self::Remove => Icon::Bin,
        }
    }

    pub fn moves(self) -> bool {
        matches!(self, Self::ToFront | Self::Up | Self::Down | Self::ToEnd)
    }

    pub fn with_one(session: &Session, id: &str) -> Vec<OfferedQueueDeed> {
        Self::ALL
            .into_iter()
            .filter_map(|deed| deed.offered(session, id))
            .collect()
    }

    pub fn offered(self, session: &Session, id: &str) -> Option<OfferedQueueDeed> {
        let action = self.action(session.queue(), id)?;

        Some(OfferedQueueDeed {
            deed: self,
            refused: session.offer(&action).reason().map(ToString::to_string),
        })
    }

    pub fn action(self, queue: &PrintQueue, id: &str) -> Option<Action> {
        let row = queue.row_of(id)?;
        let first_free = queue.first_free_place();
        let before = |row| QueueWork::before(queue, id, queue.id_of_row(row));

        match self {
            Self::ToFront => before(first_free.min(row)),
            Self::Up => before(row.saturating_sub(1).max(first_free.min(row))),
            Self::Down => before(row + 2),
            Self::ToEnd => QueueWork::before(queue, id, None),
            Self::OneMore => QueueWork::one_more(queue, id),
            Self::OneLess => QueueWork::one_less(queue, id),
            Self::Remove => QueueWork::remove(queue, id),
        }
    }
}
