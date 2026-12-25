use tiller_client::{Arranging, CardRow, ColumnWidth, DashboardColumn};

use super::PrinterCard;
use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownArranging {
    pub open_label: String,
    pub title: String,
    pub about: String,
    pub done_label: String,
    pub refused: Option<String>,
    pub first: ShownArrangedColumn,
    pub second: ShownArrangedColumn,
    pub width_label: String,
    pub widths: Vec<ShownColumnWidth>,
    pub as_usual: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownArrangedColumn {
    pub title: String,
    pub empty_words: String,
    pub rows: Vec<ShownArrangedCard>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownArrangedCard {
    pub card: PrinterCard,
    pub title: String,
    pub note: Option<String>,
    pub is_hidden: bool,
    pub spoken: String,
    pub up: ShownButton,
    pub down: ShownButton,
    pub across: ShownButton,
    pub show_or_hide: ShownButton,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownColumnWidth {
    pub label: String,
    pub is_on: bool,
    pub choose: ShownButton,
}

impl ShownArranging {
    pub(crate) fn of(view: &View) -> Self {
        let arranging = Arranging::of(view.session);
        let column = |column: DashboardColumn| ShownArrangedColumn {
            title: column.title().to_owned(),
            empty_words: Arranging::EMPTY.to_owned(),
            rows: arranging
                .column(column)
                .iter()
                .map(|row| ShownArrangedCard::of(view, row))
                .collect(),
        };

        Self {
            open_label: Arranging::OPEN.to_owned(),
            title: Arranging::TITLE.to_owned(),
            about: Arranging::ABOUT_BY_BUTTONS.to_owned(),
            done_label: Arranging::DONE.to_owned(),
            refused: arranging.refused.clone(),
            first: column(DashboardColumn::First),
            second: column(DashboardColumn::Second),
            width_label: Arranging::WIDTH.to_owned(),
            widths: ColumnWidth::ALL
                .into_iter()
                .map(|width| ShownColumnWidth {
                    label: width.label().to_owned(),
                    is_on: width == arranging.width,
                    choose: view.labelled(width.label(), Arranging::widen(width)),
                })
                .collect(),
            as_usual: view.labelled(Arranging::AS_USUAL, Arranging::as_usual()),
        }
    }
}

impl ShownArrangedCard {
    fn of(view: &View, row: &CardRow) -> Self {
        let [up, down, across, show_or_hide] = row
            .deeds
            .each_ref()
            .map(|deed| view.labelled(&deed.label, deed.action.clone()));

        Self {
            card: row.card.into(),
            title: row.card.title().to_owned(),
            note: row.note.map(str::to_owned),
            is_hidden: row.is_hidden,
            spoken: row.in_words.clone(),
            up,
            down,
            across,
            show_or_hide,
        }
    }
}
