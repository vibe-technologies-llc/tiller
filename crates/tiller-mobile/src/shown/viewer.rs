use tiller_client::{
    Colouring, Legend, Nudge, ShownViewer as Seen, Viewer, ViewerBlank, ViewerCamera, ViewerFace,
    ViewerOffer, ViewerStep,
};

use crate::{ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownViewerPage {
    pub path: Option<String>,
    pub fetch: Option<String>,
    pub layer_number: u32,
    pub layers: u32,
    pub is_old: bool,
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
    pub stop_label: String,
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
    pub follow_label: String,
    pub face: ShownViewerChoice,
    pub colouring: ShownViewerChoice,
    pub moves_label: String,
    pub shows_moves: bool,
    pub show_alone_hint: String,
    pub steps: Vec<ShownViewerStep>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownViewerChoice {
    pub label: String,
    pub options: Vec<String>,
    pub chosen: u32,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterViewerStep {
    Left,
    Right,
    Higher,
    Lower,
    Closer,
    Farther,
    Whole,
    LayerUp,
    LayerDown,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownViewerStep {
    pub step: PrinterViewerStep,
    pub label: String,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLegendEntry {
    pub name: String,
    pub share: String,
    pub colour: String,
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
            is_old: view.is_old(),
            blank: ViewerBlank::of(session, viewer, view.now).map(|blank| ShownViewerBlank {
                title: blank.title,
                words: blank.words,
                load: blank.offer.map(Into::into),
                reading: blank.transfer.map(|transfer| ShownReading {
                    words: transfer.words,
                    fraction: transfer.fraction,
                    stop_label: ViewerBlank::STOP_READING.to_owned(),
                    tone: transfer.tone.into(),
                }),
            }),
            open: Seen::of(session, viewer).map(|seen| ShownOpenFile::of(seen, viewer)),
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

impl ShownOpenFile {
    fn of(seen: Seen, viewer: &Viewer) -> Self {
        let face = ViewerFace::ALL
            .iter()
            .position(|face| *face == viewer.camera().face)
            .unwrap_or_default();
        let colouring = Colouring::ALL
            .iter()
            .position(|colouring| *colouring == viewer.colouring())
            .unwrap_or_default();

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
                    colour: entry.hue.css(),
                    is_shown: entry.is_shown,
                })
                .collect(),
            notes: seen.notes,
            offers: seen.offers.into_iter().map(Into::into).collect(),
            spoken: seen.in_words,
            follow_label: Viewer::FOLLOW.to_owned(),
            face: ShownViewerChoice::new(ViewerFace::LABEL, ViewerFace::NAMES, face),
            colouring: ShownViewerChoice::new(Colouring::LABEL, Colouring::NAMES, colouring),
            moves_label: Viewer::MOVES.to_owned(),
            shows_moves: viewer.shows_moves(),
            show_alone_hint: Legend::SHOW_ALONE.to_owned(),
            steps: ShownViewerStep::all(viewer),
        }
    }
}

impl ShownViewerChoice {
    fn new<const OPTIONS: usize>(label: &str, names: [&str; OPTIONS], chosen: usize) -> Self {
        Self {
            label: label.to_owned(),
            options: names.map(str::to_owned).to_vec(),
            chosen: as_number(chosen),
        }
    }
}

impl ShownViewerStep {
    fn all(viewer: &Viewer) -> Vec<Self> {
        let at_the_top = viewer.layer() + 1 >= viewer.layers();
        let at_the_bottom = viewer.layer() == 0;
        let step = |step, label: &str, refused: Option<&str>| Self {
            step,
            label: label.to_owned(),
            refused: refused.map(str::to_owned),
        };

        let camera = viewer.camera();
        let nudge = |one, nudge| step(one, camera.label_of(nudge), None);

        vec![
            nudge(PrinterViewerStep::Left, Nudge::Left),
            nudge(PrinterViewerStep::Right, Nudge::Right),
            nudge(PrinterViewerStep::Higher, Nudge::Higher),
            nudge(PrinterViewerStep::Lower, Nudge::Lower),
            step(
                PrinterViewerStep::LayerUp,
                Viewer::LAYER_UP,
                at_the_top.then_some(Viewer::AT_THE_TOP),
            ),
            step(
                PrinterViewerStep::LayerDown,
                Viewer::LAYER_DOWN,
                at_the_bottom.then_some(Viewer::AT_THE_BOTTOM),
            ),
            step(PrinterViewerStep::Closer, ViewerCamera::CLOSER, None),
            step(PrinterViewerStep::Farther, ViewerCamera::FARTHER, None),
            step(PrinterViewerStep::Whole, ViewerCamera::WHOLE, None),
        ]
    }
}

impl From<PrinterViewerStep> for ViewerStep {
    fn from(step: PrinterViewerStep) -> Self {
        match step {
            PrinterViewerStep::Left => Self::Aside(Nudge::Left),
            PrinterViewerStep::Right => Self::Aside(Nudge::Right),
            PrinterViewerStep::Higher => Self::Aside(Nudge::Higher),
            PrinterViewerStep::Lower => Self::Aside(Nudge::Lower),
            PrinterViewerStep::Closer => Self::Closer,
            PrinterViewerStep::Farther => Self::Farther,
            PrinterViewerStep::Whole => Self::Whole,
            PrinterViewerStep::LayerUp => Self::LayerUp,
            PrinterViewerStep::LayerDown => Self::LayerDown,
        }
    }
}
