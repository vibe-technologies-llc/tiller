use tiller_client::{
    AboutPrint, BarSeries, Figure, FileDeed, HistoryBlank, LookedUp, PriceForm, PrintSearch,
    Ranked, Span, Statistics,
};

use super::{ShownEntry, ShownMark, common::ShownBlank};
use crate::{ShownButton, ShownSection, ShownTone, connection::View};

const PICTURE_PIXELS: u32 = 240;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterSpan {
    Week,
    Month,
    Year,
    All,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownStatistics {
    pub blank: Option<ShownBlank>,
    pub spans: Vec<String>,
    pub when: String,
    pub is_whole: bool,
    pub figures_title: String,
    pub figures: Vec<ShownFigure>,
    pub none_ended: Option<String>,
    pub filament: ShownChartBars,
    pub hours: ShownChartBars,
    pub rankings: Vec<ShownRanking>,
    pub notes: Vec<String>,
    pub all_time_title: String,
    pub all_time: Vec<ShownFigure>,
    pub about_all_time: String,
    pub prices: ShownEntry,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownFigure {
    pub label: String,
    pub value: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownRanking {
    pub title: String,
    pub rows: Vec<ShownRanked>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownRanked {
    pub name: String,
    pub value: String,
    pub note: String,
    pub share: f64,
    pub tone: Option<ShownTone>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownChartBars {
    pub title: String,
    pub grain: String,
    pub bars: Vec<ShownBar>,
    pub levels: Vec<ShownMark>,
    pub names: Vec<ShownMark>,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownBar {
    pub left: f64,
    pub width: f64,
    pub top: f64,
    pub height: f64,
    pub middle: f64,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPrintDetails {
    pub blank: Option<ShownBlank>,
    pub print: Option<ShownAboutPrint>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownAboutPrint {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub headline: String,
    pub tone: ShownTone,
    pub why: String,
    pub picture: Option<String>,
    pub sections: Vec<ShownSection>,
    pub again: Option<ShownButton>,
    pub not_again: Option<String>,
    pub viewing: Option<String>,
    pub view_label: String,
    pub delete: Option<ShownButton>,
}

impl From<PrinterSpan> for Span {
    fn from(span: PrinterSpan) -> Self {
        match span {
            PrinterSpan::Week => Self::Week,
            PrinterSpan::Month => Self::Month,
            PrinterSpan::Year => Self::Year,
            PrinterSpan::All => Self::All,
        }
    }
}

impl ShownStatistics {
    pub(crate) fn of(view: &View, span: Span, width: f64, height: f64) -> Self {
        let session = view.session;
        let history = session.prints();
        let statistics = Statistics::of(session, span, view.now, view.seconds_east());

        let blank = HistoryBlank::of(session, &PrintSearch::default(), history.prints().len())
            .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again));
        let rankings = [
            (Statistics::ENDINGS, &statistics.endings),
            (Statistics::MATERIALS, &statistics.materials),
            (Statistics::FILES, &statistics.files),
        ]
        .into_iter()
        .map(|(title, rows)| ShownRanking {
            title: title.to_owned(),
            rows: rows.iter().map(ShownRanked::from).collect(),
        })
        .collect();

        Self {
            blank,
            spans: Span::ALL.map(|span| span.label().to_owned()).to_vec(),
            when: statistics
                .reading(history)
                .unwrap_or_else(|| statistics.when.clone()),
            is_whole: statistics.is_whole,
            figures_title: Statistics::AT_A_GLANCE.to_owned(),
            figures: statistics.figures.iter().map(ShownFigure::from).collect(),
            none_ended: statistics
                .is_empty
                .then(|| Statistics::NONE_ENDED.to_owned()),
            filament: ShownChartBars::of(Statistics::FILAMENT, &statistics.filament, width, height),
            hours: ShownChartBars::of(Statistics::HOURS, &statistics.hours, width, height),
            rankings,
            notes: statistics.notes.clone(),
            all_time_title: Statistics::ALL_TIME.to_owned(),
            all_time: statistics.all_time.iter().map(ShownFigure::from).collect(),
            about_all_time: Statistics::ABOUT_ALL_TIME.to_owned(),
            prices: ShownEntry {
                label: PriceForm::OPEN.to_owned(),
                refused: PriceForm::why_not(session),
            },
        }
    }
}

impl From<&Figure> for ShownFigure {
    fn from(figure: &Figure) -> Self {
        Self {
            label: figure.label.to_owned(),
            value: figure.value.clone(),
            note: figure.note.clone(),
        }
    }
}

impl From<&Ranked> for ShownRanked {
    fn from(ranked: &Ranked) -> Self {
        Self {
            name: ranked.name.clone(),
            value: ranked.value.clone(),
            note: ranked.note.clone(),
            share: ranked.share,
            tone: ranked.tone.map(Into::into),
        }
    }
}

impl ShownChartBars {
    fn of(title: &str, series: &BarSeries, width: f64, height: f64) -> Self {
        let drawn = series.draw(width, height);
        let marks = |marks: Vec<tiller_client::Mark>| {
            marks
                .into_iter()
                .map(|mark| ShownMark {
                    at: mark.at,
                    label: mark.label,
                })
                .collect()
        };

        Self {
            title: title.to_owned(),
            grain: series.grain.to_owned(),
            bars: drawn
                .bars
                .iter()
                .zip(&series.columns)
                .map(|(bar, column)| ShownBar {
                    left: bar.left,
                    width: bar.width,
                    top: bar.top,
                    height: bar.height,
                    middle: bar.middle,
                    spoken: column.in_words(),
                })
                .collect(),
            levels: marks(drawn.levels),
            names: marks(drawn.names),
            spoken: series.in_words(),
        }
    }
}

impl ShownPrintDetails {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let id = view.wishes.print.as_ref()?;
        let session = view.session;

        Some(match session.prints().print(id) {
            LookedUp::Found(print) => {
                let about = AboutPrint::of(
                    session,
                    &print,
                    PICTURE_PIXELS,
                    view.now,
                    view.seconds_east(),
                );

                Self {
                    blank: None,
                    print: Some(ShownAboutPrint::of(view, about)),
                }
            }

            LookedUp::Reading | LookedUp::Missing => Self {
                blank: HistoryBlank::of_one(session, id)
                    .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
                print: None,
            },
        })
    }
}

impl ShownAboutPrint {
    fn of(view: &View, about: AboutPrint) -> Self {
        Self {
            id: about.id,
            name: about.name,
            folder: about.folder,
            headline: about.headline.to_owned(),
            tone: about.tone.into(),
            why: about.why.to_owned(),
            picture: about.picture,
            sections: about.sections.into_iter().map(Into::into).collect(),
            again: about
                .again
                .map(|action| view.labelled(AboutPrint::PRINT_AGAIN, action)),
            not_again: about.not_again.map(str::to_owned),
            viewing: about.viewing.map(|path| path.to_string()),
            view_label: FileDeed::View.label().to_owned(),
            delete: about.deletion.map(|action| view.button(action)),
        }
    }
}
