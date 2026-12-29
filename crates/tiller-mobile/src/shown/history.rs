use tiller_client::{AboutPrint, HistoryBlank, PrintImport, PrintRow, PrintSearch};

use super::common::{ShownBlank, counted, piece};
use crate::{ShownButton, ShownTone, connection::View};

const PICTURE_PIXELS: u32 = 96;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownHistory {
    pub words: String,
    pub is_whole: bool,
    pub total: u32,
    pub rows: Vec<ShownPastPrint>,
    pub blank: Option<ShownBlank>,
    pub import_label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPastPrint {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub outcome: String,
    pub tone: ShownTone,
    pub when: String,
    pub how_long: String,
    pub length: String,
    pub weight: String,
    pub spoken: String,
    pub picture: Option<String>,
    pub is_under_way: bool,
    pub again: Option<ShownButton>,
    pub not_again: Option<String>,
    pub delete: Option<ShownButton>,
}

impl ShownHistory {
    pub(crate) fn of(view: &View, first: u32, count: u32) -> Self {
        let session = view.session;
        let search = PrintSearch::default();

        let found = search.find(session.prints(), view.now, view.seconds_east());
        let total = found.prints.len();

        let rows = found.prints[piece(total, first, count)]
            .iter()
            .map(|print| {
                let row = PrintRow::of(
                    session,
                    print,
                    PICTURE_PIXELS,
                    view.now,
                    view.seconds_east(),
                );
                let about = AboutPrint::of(
                    session,
                    print,
                    PICTURE_PIXELS,
                    view.now,
                    view.seconds_east(),
                );

                ShownPastPrint {
                    id: row.id,
                    name: row.name,
                    folder: row.folder,
                    outcome: row.outcome.to_owned(),
                    tone: row.tone.into(),
                    when: row.when,
                    how_long: row.how_long,
                    length: row.length,
                    weight: row.weight,
                    spoken: row.in_words,
                    picture: row.picture,
                    is_under_way: row.is_under_way,
                    again: about.again.map(|action| view.button(action)),
                    not_again: about.not_again.map(str::to_owned),
                    delete: about.deletion.map(|action| view.button(action)),
                }
            })
            .collect();

        Self {
            words: found.words,
            is_whole: session.prints().is_whole(),
            total: counted(total),
            rows,
            blank: HistoryBlank::of(session, &search, total)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            import_label: PrintImport::is_offered(session).then(|| PrintImport::OPEN.to_owned()),
        }
    }
}
