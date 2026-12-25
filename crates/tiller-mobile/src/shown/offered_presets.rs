use tiller_client::OfferedPreset;

use crate::{ShownButton, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOfferedPresets {
    pub title: String,
    pub take_all: Option<ShownButton>,
    pub rows: Vec<ShownOfferedPreset>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOfferedPreset {
    pub from: String,
    pub name: String,
    pub words: String,
    pub note: Option<String>,
    pub take: ShownButton,
}

impl ShownOfferedPresets {
    pub(crate) fn of(view: &View) -> Self {
        let offered = OfferedPreset::all(view.session);

        let take_all = OfferedPreset::take_all(&offered)
            .map(|action| view.labelled(OfferedPreset::TAKE_ALL, action));

        Self {
            title: OfferedPreset::TITLE.to_owned(),
            take_all,
            rows: offered
                .into_iter()
                .map(|one| ShownOfferedPreset {
                    from: one.from.to_owned(),
                    name: one.name,
                    words: one.words,
                    note: one.note,
                    take: view.labelled(OfferedPreset::TAKE, one.press),
                })
                .collect(),
        }
    }
}
