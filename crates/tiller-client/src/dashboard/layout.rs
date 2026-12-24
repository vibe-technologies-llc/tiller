use std::collections::BTreeSet;

use serde_json::Value;

use super::DashboardCard;

pub(super) const COLUMNS: &str = "columns";
pub(super) const HIDDEN: &str = "hidden";
pub(super) const WIDTH: &str = "width";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum DashboardColumn {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum ColumnWidth {
    Narrow,
    #[default]
    Usual,
    Half,
    Wide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    Known(DashboardCard),
    OfANewerApp(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DashboardLayout {
    first: Vec<Slot>,
    second: Vec<Slot>,
    hidden: BTreeSet<DashboardCard>,
    width: ColumnWidth,
}

impl DashboardColumn {
    pub const ALL: [Self; 2] = [Self::First, Self::Second];

    pub fn title(self) -> &'static str {
        match self {
            Self::First => "First column",
            Self::Second => "Second column",
        }
    }

    #[must_use]
    pub fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    pub(super) fn in_words(self) -> &'static str {
        match self {
            Self::First => "the first column",
            Self::Second => "the second column",
        }
    }
}

impl ColumnWidth {
    pub const ALL: [Self; 4] = [Self::Narrow, Self::Usual, Self::Half, Self::Wide];
    pub const WHOLE: u8 = 12;

    pub fn label(self) -> &'static str {
        match self {
            Self::Narrow => "Narrow",
            Self::Usual => "Usual",
            Self::Half => "Half",
            Self::Wide => "Wide",
        }
    }

    pub fn twelfths(self) -> u8 {
        match self {
            Self::Narrow => 4,
            Self::Usual => 5,
            Self::Half => 6,
            Self::Wide => 7,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Narrow => "narrow",
            Self::Usual => "usual",
            Self::Half => "half",
            Self::Wide => "wide",
        }
    }
}

impl Slot {
    fn read(name: &str) -> Self {
        DashboardCard::named(name).map_or_else(|| Self::OfANewerApp(name.to_owned()), Self::Known)
    }

    fn name(&self) -> &str {
        match self {
            Self::Known(card) => card.name(),
            Self::OfANewerApp(name) => name,
        }
    }

    fn card(&self) -> Option<DashboardCard> {
        match self {
            Self::Known(card) => Some(*card),
            Self::OfANewerApp(_) => None,
        }
    }
}

impl Default for DashboardLayout {
    fn default() -> Self {
        Self::read(&Value::Null)
    }
}

impl DashboardLayout {
    pub fn read(kept: &Value) -> Self {
        let mut columns = kept[COLUMNS].as_array().into_iter().flatten();
        let mut read = BTreeSet::new();

        let mut slots = |names: &Value| -> Vec<Slot> {
            names
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|name| read.insert((*name).to_owned()))
                .map(Slot::read)
                .collect()
        };

        let mut layout = Self {
            first: columns.next().map_or_default(&mut slots),
            second: columns.flat_map(&mut slots).collect(),
            hidden: DashboardCard::ALL
                .into_iter()
                .filter(|card| card.may_be_hidden() && kept[HIDDEN][card.name()] == true)
                .collect(),
            width: ColumnWidth::ALL
                .into_iter()
                .find(|width| kept[WIDTH] == width.name())
                .unwrap_or_default(),
        };

        for card in DashboardCard::ALL {
            if layout.column_of(card).is_none() {
                layout.put_at_its_usual_place(card);
            }
        }

        layout
    }

    pub fn width(&self) -> ColumnWidth {
        self.width
    }

    pub fn is_hidden(&self, card: DashboardCard) -> bool {
        self.hidden.contains(&card)
    }

    pub fn cards(&self, column: DashboardColumn) -> impl Iterator<Item = DashboardCard> {
        self.slots(column).iter().filter_map(Slot::card)
    }

    pub fn column_of(&self, card: DashboardCard) -> Option<DashboardColumn> {
        DashboardColumn::ALL
            .into_iter()
            .find(|column| self.cards(*column).any(|other| other == card))
    }

    pub fn has_the_usual_columns(&self) -> bool {
        let usual = Self::default();

        (&self.first, &self.second) == (&usual.first, &usual.second)
    }

    pub fn moved(
        &self,
        card: DashboardCard,
        column: DashboardColumn,
        before: Option<DashboardCard>,
    ) -> Self {
        let mut moved = self.clone();

        for slots in [&mut moved.first, &mut moved.second] {
            slots.retain(|slot| slot.card() != Some(card));
        }

        let slots = moved.slots_mut(column);
        let place = before
            .and_then(|before| slots.iter().position(|slot| slot.card() == Some(before)))
            .unwrap_or(slots.len());

        slots.insert(place, Slot::Known(card));
        moved
    }

    pub fn written_columns(&self) -> [Vec<&str>; 2] {
        DashboardColumn::ALL.map(|column| self.slots(column).iter().map(Slot::name).collect())
    }

    fn put_at_its_usual_place(&mut self, card: DashboardCard) {
        let slots = self.slots_mut(card.usual_column());
        let after_what_usually_comes_before = DashboardCard::ALL
            .into_iter()
            .rev()
            .skip_while(|other| *other != card)
            .skip(1)
            .find_map(|other| slots.iter().position(|slot| slot.card() == Some(other)))
            .map_or(0, |place| place + 1);

        slots.insert(after_what_usually_comes_before, Slot::Known(card));
    }

    fn slots(&self, column: DashboardColumn) -> &Vec<Slot> {
        match column {
            DashboardColumn::First => &self.first,
            DashboardColumn::Second => &self.second,
        }
    }

    fn slots_mut(&mut self, column: DashboardColumn) -> &mut Vec<Slot> {
        match column {
            DashboardColumn::First => &mut self.first,
            DashboardColumn::Second => &mut self.second,
        }
    }
}
