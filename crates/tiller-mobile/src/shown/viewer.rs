use tiller_client::{ShownViewer as Seen, Viewer, ViewerBlank, ViewerOffer};

use crate::{ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownViewerPage {
    pub path: Option<String>,
    pub fetch: Option<String>,
    pub layer_number: u32,
    pub layers: u32,
    pub blank: Option<ShownViewerBlank>,
    pub open: Option<ShownOpenFile>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownViewerBlank {
    pub title: String,
    pub words: String,
    pub load: Option<ShownViewerOffer>,
    pub reading: Option<ShownReading>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownViewerOffer {
    pub path: String,
    pub label: String,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownReading {
    pub words: String,
    pub fraction: Option<f64>,
    pub tone: ShownTone,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOpenFile {
    pub name: String,
    pub folder: String,
    pub layer: String,
    pub printed: Option<String>,
    pub can_follow: bool,
    pub follows: bool,
    pub legend: Vec<ShownLegendEntry>,
    pub notes: Vec<String>,
    pub offers: Vec<ShownViewerOffer>,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLegendEntry {
    pub name: String,
    pub share: String,
    pub is_shown: bool,
}

impl ShownViewerPage {
    pub(crate) fn of(view: &View, viewer: &Viewer) -> Self {
        let session = view.session;
        let file = viewer.file();

        Self {
            path: viewer.named().map(ToString::to_string),
            fetch: viewer.named().map(tiller_client::FilePath::served_at),
            layer_number: file.map_or(0, |_| as_number(viewer.layer())),
            layers: file.map_or(0, |_| as_number(viewer.layers())),
            blank: ViewerBlank::of(session, viewer, view.now).map(|blank| ShownViewerBlank {
                title: blank.title,
                words: blank.words,
                load: blank.offer.map(Into::into),
                reading: blank.transfer.map(|transfer| ShownReading {
                    words: transfer.words,
                    fraction: transfer.fraction,
                    tone: transfer.tone.into(),
                }),
            }),
            open: Seen::of(session, viewer).map(Into::into),
        }
    }
}

fn as_number(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

impl From<ViewerOffer> for ShownViewerOffer {
    fn from(offer: ViewerOffer) -> Self {
        Self {
            path: offer.path.to_string(),
            label: offer.label,
            refused: offer.refused,
        }
    }
}

impl From<Seen> for ShownOpenFile {
    fn from(seen: Seen) -> Self {
        Self {
            name: seen.name,
            folder: seen.folder,
            layer: seen.layer,
            printed: seen.printed,
            can_follow: seen.can_follow,
            follows: seen.follows,
            legend: seen
                .legend
                .entries
                .into_iter()
                .map(|entry| ShownLegendEntry {
                    name: entry.name,
                    share: entry.share,
                    is_shown: entry.is_shown,
                })
                .collect(),
            notes: seen.notes,
            offers: seen.offers.into_iter().map(Into::into).collect(),
            spoken: seen.in_words,
        }
    }
}
