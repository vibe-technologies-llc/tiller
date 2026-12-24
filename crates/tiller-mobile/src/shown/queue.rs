use tiller_client::{QueueBlank, QueueDeed, QueueHead, QueueRow};

use super::common::{ShownBlank, ShownFact, counted, piece};
use crate::{ShownButton, ShownTone, connection::View};

const PICTURE_PIXELS: u32 = 96;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQueue {
    pub head: Option<ShownQueueHead>,
    pub total: u32,
    pub rows: Vec<ShownQueued>,
    pub blank: Option<ShownBlank>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQueueHead {
    pub headline: String,
    pub tone: ShownTone,
    pub why: Option<String>,
    pub words: String,
    pub facts: Vec<ShownFact>,
    pub button: ShownButton,
    pub clearing: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQueued {
    pub id: String,
    pub file: String,
    pub name: String,
    pub place: String,
    pub facts: String,
    pub spoken: String,
    pub picture: Option<String>,
    pub deeds: Vec<ShownQueueDeed>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownQueueDeed {
    pub label: String,
    pub button: Option<ShownButton>,
    pub refused: Option<String>,
}

impl ShownQueue {
    pub(crate) fn of(view: &View, first: u32, count: u32) -> Self {
        let session = view.session;
        let total = QueueRow::how_many(session);

        let runs = QueueRow::of_those(
            session,
            piece(total, first, count),
            PICTURE_PIXELS,
            view.now,
            view.seconds_east(),
        );

        Self {
            head: QueueHead::of(session, view.now, view.seconds_east()).map(|head| {
                ShownQueueHead {
                    headline: head.headline,
                    tone: head.tone.into(),
                    why: head.why,
                    words: head.words,
                    facts: head
                        .facts
                        .iter()
                        .map(|fact| ShownFact::new(fact.label, fact.value.clone()))
                        .collect(),
                    button: view.deed(&head.deed),
                    clearing: view.deed(&head.clearing),
                }
            }),
            total: counted(total),
            rows: runs
                .into_iter()
                .map(|row| ShownQueued::of(view, row))
                .collect(),
            blank: QueueBlank::of(session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
        }
    }
}

impl ShownQueued {
    fn of(view: &View, row: QueueRow) -> Self {
        let deeds = QueueDeed::with_one(view.session, &row.id)
            .into_iter()
            .map(|offered| {
                let button = offered
                    .deed
                    .action(view.session.queue(), &row.id)
                    .map(|action| view.labelled(offered.deed.label(), action));

                ShownQueueDeed {
                    label: offered.deed.label().to_owned(),
                    button,
                    refused: offered.refused,
                }
            })
            .collect();

        Self {
            place: row.place(),
            id: row.id,
            file: row.file,
            name: row.name,
            facts: row.in_short,
            spoken: row.in_words,
            picture: row.picture,
            deeds,
        }
    }
}
