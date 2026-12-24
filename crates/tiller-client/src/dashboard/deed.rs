use serde_json::json;

use super::{
    Arranging, ColumnWidth, DashboardCard, DashboardColumn, DashboardLayout,
    layout::{COLUMNS, HIDDEN, WIDTH},
};
use crate::{
    Reason, SettingsReason,
    kept::{Drawer, Write},
};

pub(crate) const DASHBOARD: &str = "dashboard";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DashboardDeed {
    Move {
        card: DashboardCard,
        column: DashboardColumn,
        before: Option<DashboardCard>,
    },
    Hide(DashboardCard),
    Show(DashboardCard),
    Widen(ColumnWidth),
    AsUsual,
}

impl DashboardDeed {
    pub(crate) fn label(self) -> String {
        match self {
            Self::Move { card, column, .. } => {
                format!("Put {} into {}", card.title(), column.in_words())
            }

            Self::Hide(card) => format!("Hide {}", card.title()),
            Self::Show(card) => format!("Show {}", card.title()),
            Self::Widen(_) => Arranging::WIDTH.to_owned(),
            Self::AsUsual => Arranging::AS_USUAL.to_owned(),
        }
    }

    pub(crate) fn write(self, layout: &DashboardLayout) -> Result<Write, Reason> {
        let drawer = Drawer::Settings;
        let changes = |is_a_change: bool, write: Write| {
            if is_a_change {
                Ok(write)
            } else {
                Err(SettingsReason::AlreadySo.into())
            }
        };

        match self {
            Self::Move {
                card,
                column,
                before,
            } => {
                let moved = layout.moved(card, column, before);
                let place = [DASHBOARD, COLUMNS];

                let write = if moved.has_the_usual_columns() {
                    drawer.clear(&place)
                } else {
                    drawer.put(&place, json!(moved.written_columns()))
                };

                changes(moved != *layout, write)
            }

            Self::Hide(card) if !card.may_be_hidden() => Err(SettingsReason::DrivesThePrint.into()),

            Self::Hide(card) => changes(
                !layout.is_hidden(card),
                drawer.put(&[DASHBOARD, HIDDEN, card.name()], json!(true)),
            ),

            Self::Show(card) => changes(
                layout.is_hidden(card),
                drawer.clear(&[DASHBOARD, HIDDEN, card.name()]),
            ),

            Self::Widen(width) => {
                let place = [DASHBOARD, WIDTH];
                let write = if width == ColumnWidth::default() {
                    drawer.clear(&place)
                } else {
                    drawer.put(&place, json!(width.name()))
                };

                changes(width != layout.width(), write)
            }

            Self::AsUsual => changes(
                *layout != DashboardLayout::default(),
                drawer.clear(&[DASHBOARD]),
            ),
        }
    }
}
