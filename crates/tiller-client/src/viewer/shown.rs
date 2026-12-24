use tiller_gcode::PathLayer;

use super::{Legend, Viewer, ViewerFace, ViewerOffer, desk::Stage, simplified};
use crate::{Session, format};

#[derive(Clone, Debug, PartialEq)]
pub struct ShownViewer {
    pub name: String,
    pub folder: String,
    pub layer: String,
    pub printed: Option<String>,
    pub can_follow: bool,
    pub follows: bool,
    pub legend: Legend,
    pub shows_all: bool,
    pub notes: Vec<String>,
    pub offers: Vec<ViewerOffer>,
    pub in_words: String,
    pub keys: &'static str,
}

impl ShownViewer {
    pub fn of(session: &Session, viewer: &Viewer) -> Option<Self> {
        let Stage::Open { asked, file } = &viewer.stage else {
            return None;
        };
        let is_named = viewer.named().is_none_or(|named| *named == asked.path);

        if !is_named || file.layers() == 0 {
            return None;
        }

        let look = &viewer.look;
        let layer = in_words(look.layer, file.paths.layers());
        let printed = printed(viewer);
        let legend = Legend::of(&file.paths, look.colouring, file.speeds, look.alone);

        let has_changed = viewer.has_changed_since(session);
        let simpler = simplified::in_words(file.paths.simplified(), file.room);
        let changed = has_changed.then(|| {
            "The file on the printer has changed since. This is how it was before.".to_owned()
        });

        let again = has_changed
            .then(|| ViewerOffer::called(session, asked.path.clone(), "Load it again".to_owned()));
        let another = session
            .file_in_print()
            .filter(|path| *path != asked.path)
            .map(|path| {
                let label = format!("View {}, which is on the printer", path.name());

                ViewerOffer::called(session, path, label)
            });

        let in_words = [
            Some(layer.clone()),
            printed.clone(),
            Some(view_in_words(viewer)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(". ");

        Some(Self {
            name: asked.path.name().to_owned(),
            folder: asked
                .path
                .parent()
                .filter(|folder| !folder.is_root())
                .map_or_default(|folder| folder.in_its_root().to_owned()),
            layer,
            printed,
            can_follow: viewer.place.is_some(),
            follows: viewer.follows(),
            legend,
            shows_all: look.alone.is_none(),
            notes: changed.into_iter().chain(simpler).collect(),
            offers: again.into_iter().chain(another).collect(),
            in_words,
            keys: match look.camera.face {
                ViewerFace::FromAbove => {
                    "The arrow keys move it, plus and minus bring it closer, page up and page \
                     down change the layer."
                }

                ViewerFace::InSpace => {
                    "The arrow keys turn it, plus and minus bring it closer, page up and page \
                     down change the layer."
                }
            },
        })
    }
}

fn in_words(layer: usize, layers: &[PathLayer]) -> String {
    let height = layers.get(layer).map_or(0.0, |layer| layer.height);

    format!(
        "Layer {} of {}, {} mm up",
        layer + 1,
        layers.len(),
        format::position(height)
    )
}

fn printed(viewer: &Viewer) -> Option<String> {
    let place = viewer.place?;
    let layer = viewer.look.layer;

    if place.layer > layer {
        return Some("Printed".to_owned());
    }

    if place.layer < layer {
        return Some("Still to come".to_owned());
    }

    let layer = viewer.file()?.paths.layers().get(layer)?;
    let done = place.printed_to.saturating_sub(layer.begins_at);
    let whole = layer.ends_at - layer.begins_at;

    #[allow(clippy::cast_precision_loss)]
    let share = done as f64 / whole.max(1) as f64;

    Some(format!(
        "{} of this layer printed",
        format::whole_progress(share)
    ))
}

fn view_in_words(viewer: &Viewer) -> String {
    match viewer.look.camera.face {
        ViewerFace::FromAbove => "Seen from above".to_owned(),
        ViewerFace::InSpace => viewer.look.camera.turn().in_words(),
    }
}
