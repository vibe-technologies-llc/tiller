use super::{
    ColumnWidth, DashboardCard, DashboardColumn, DashboardDeed, DashboardLayout, DropPlace,
};
use crate::{Action, Icon, Phase, Session, SettingsDeed, SettingsReason};

const HIDDEN: &str = "Hidden";
const NONE_HERE: &str = "This printer has none";

#[derive(Clone, Debug, PartialEq)]
pub struct Arranging {
    pub first: Vec<CardRow>,
    pub second: Vec<CardRow>,
    pub width: ColumnWidth,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardRow {
    pub card: DashboardCard,
    pub note: Option<&'static str>,
    pub is_hidden: bool,
    pub in_words: String,
    pub deeds: [OfferedCardDeed; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfferedCardDeed {
    pub label: String,
    pub icon: Icon,
    pub action: Action,
    pub refused: Option<String>,
}

impl CardRow {
    pub fn examples() -> [Self; 3] {
        let row = |card: DashboardCard, note, refused: Option<&str>| {
            let is_hidden = note == Some(HIDDEN);
            let deeds = deeds_of(
                card,
                DashboardColumn::First,
                is_hidden,
                [DashboardDeed::AsUsual; 3],
            );

            Self {
                card,
                note,
                is_hidden,
                in_words: card.title().to_owned(),
                deeds: deeds.map(|(label, icon, deed)| OfferedCardDeed {
                    label,
                    icon,
                    action: arrange(deed),
                    refused: refused.map(ToOwned::to_owned),
                }),
            }
        };
        let refused = SettingsReason::AlreadySo.to_string();

        [
            row(DashboardCard::Print, None, None),
            row(DashboardCard::ExtrudeAndTune, Some(HIDDEN), None),
            row(DashboardCard::Lights, Some(NONE_HERE), Some(&refused)),
        ]
    }
}

impl Arranging {
    pub const OPEN: &str = "Arrange";
    pub const TITLE: &str = "Arrange the dashboard";
    pub const ABOUT: &str = "Kept with the printer, for every app. Drag a card by its grip, or use \
                             its buttons. On a narrow screen the second column follows the first.";
    pub const ABOUT_BY_BUTTONS: &str = "Kept with the printer, for every app. Use the buttons \
                                        of a card. On a narrow screen the second column \
                                        follows the first.";
    pub const WIDTH: &str = "Width of the first column";
    pub const AS_USUAL: &str = "Back to the usual";
    pub const DONE: &str = "Done";
    pub const EMPTY: &str = "No card in it. The other column takes the whole width.";

    pub fn of(session: &Session) -> Self {
        let layout = session.settings().dashboard();
        let rows = |column| rows(session, &layout, column);

        Self {
            first: rows(DashboardColumn::First),
            second: rows(DashboardColumn::Second),
            width: layout.width(),
            refused: session
                .refuses_new_settings()
                .map(|reason| reason.to_string()),
        }
    }

    pub fn as_usual() -> Action {
        arrange(DashboardDeed::AsUsual)
    }

    pub fn widen(width: ColumnWidth) -> Action {
        arrange(DashboardDeed::Widen(width))
    }

    pub fn column(&self, column: DashboardColumn) -> &[CardRow] {
        match column {
            DashboardColumn::First => &self.first,
            DashboardColumn::Second => &self.second,
        }
    }

    pub fn dropped(&self, card: DashboardCard, place: DropPlace) -> Option<Action> {
        let DropPlace { column, gap } = place;
        let cards: Vec<_> = self.column(column).iter().map(|row| row.card).collect();
        let from = cards.iter().position(|other| *other == card);
        let stays = from.is_some_and(|from| (from..=from + 1).contains(&gap));

        (!stays).then(|| arrange(into_gap(&cards, card, column, gap)))
    }

    pub fn row(&self, card: DashboardCard) -> Option<&CardRow> {
        self.first
            .iter()
            .chain(&self.second)
            .find(|row| row.card == card)
    }
}

fn rows(session: &Session, layout: &DashboardLayout, column: DashboardColumn) -> Vec<CardRow> {
    let listed = |column| {
        layout
            .cards(column)
            .filter(|card| card.is_known_here(session))
            .collect::<Vec<_>>()
    };
    let cards = listed(column);
    let across = listed(column.other());

    cards
        .iter()
        .enumerate()
        .map(|(row, &card)| {
            let title = card.title();
            let is_hidden = layout.is_hidden(card);
            let place = format!("{title}, {} of {}", row + 1, cards.len());
            let place = format!("{place} in {}", column.in_words());

            let other = column.other();
            let moves = [
                into_gap(&cards, card, column, row.saturating_sub(1)),
                into_gap(&cards, card, column, row + 2),
                into_gap(&across, card, other, row),
            ];
            let offered = |(label, icon, deed)| {
                let action = arrange(deed);

                OfferedCardDeed {
                    refused: session.offer(&action).reason().map(ToString::to_string),
                    label,
                    icon,
                    action,
                }
            };

            CardRow {
                card,
                note: note(session, card, is_hidden),
                is_hidden,
                in_words: if is_hidden {
                    format!("{place}, hidden")
                } else {
                    place
                },
                deeds: deeds_of(card, column, is_hidden, moves).map(offered),
            }
        })
        .collect()
}

fn deeds_of(
    card: DashboardCard,
    column: DashboardColumn,
    is_hidden: bool,
    [up, down, across]: [DashboardDeed; 3],
) -> [(String, Icon, DashboardDeed); 4] {
    let title = card.title();

    [
        (format!("{title}: one up"), Icon::Up, up),
        (format!("{title}: one down"), Icon::Down, down),
        (
            format!("{title}: into {}", column.other().in_words()),
            Icon::Across,
            across,
        ),
        if is_hidden {
            (
                format!("{title}: show"),
                Icon::Hidden,
                DashboardDeed::Show(card),
            )
        } else {
            (
                format!("{title}: hide"),
                Icon::Seen,
                DashboardDeed::Hide(card),
            )
        },
    ]
}

fn note(session: &Session, card: DashboardCard, is_hidden: bool) -> Option<&'static str> {
    if is_hidden {
        Some(HIDDEN)
    } else if session.phase() == Phase::Live && !card.has_something_in_it(session) {
        Some(NONE_HERE)
    } else {
        None
    }
}

fn into_gap(
    cards: &[DashboardCard],
    card: DashboardCard,
    column: DashboardColumn,
    gap: usize,
) -> DashboardDeed {
    DashboardDeed::Move {
        card,
        column,
        before: cards
            .iter()
            .skip(gap)
            .find(|other| **other != card)
            .copied(),
    }
}

fn arrange(deed: DashboardDeed) -> Action {
    SettingsDeed::Arrange(deed).action()
}
