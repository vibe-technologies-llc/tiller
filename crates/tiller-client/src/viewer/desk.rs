use std::{sync::Arc, time::Duration};

use tiller_gcode::PathPlace;
use tiller_protocol::objects::{BED_MESH, BedMeshSettings, VIRTUAL_SDCARD, VirtualSdcard};

use super::{
    Colouring, DecodedFile, LegendKey, PaintedArea, Printed, ViewerCamera, ViewerError, ViewerFace,
    ViewerInks, ViewerRoom, ViewerScene,
};
use crate::{Download, FilePath, Nudge, Session};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Asked {
    pub path: FilePath,
    pub size: Option<u64>,
    pub modified: Option<Duration>,
}

#[derive(Clone, Debug, Default)]
pub(super) enum Stage {
    #[default]
    Empty,
    Loading {
        asked: Asked,
        download: Download,
    },
    Failed {
        path: FilePath,
        words: String,
    },
    Open {
        asked: Asked,
        file: Arc<DecodedFile>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Viewer {
    pub(super) room: ViewerRoom,
    pub(super) stage: Stage,
    pub(super) named: Option<FilePath>,
    pub(super) look: ViewerLook,
    pub(super) place: Option<PathPlace>,
    bed: Option<[[f64; 2]; 2]>,
    is_led_by_hand: bool,
    pub(super) is_an_example: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewerStep {
    Aside(Nudge),
    Closer,
    Farther,
    Whole,
    LayerUp,
    LayerDown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ViewerLook {
    pub layer: usize,
    pub colouring: Colouring,
    pub alone: Option<LegendKey>,
    pub shows_moves: bool,
    pub follows: bool,
    pub camera: ViewerCamera,
}

impl Default for ViewerLook {
    fn default() -> Self {
        Self {
            layer: 0,
            colouring: Colouring::default(),
            alone: None,
            shows_moves: false,
            follows: true,
            camera: ViewerCamera::default(),
        }
    }
}

impl Viewer {
    pub const FOLLOW: &str = "Follow the print";
    pub const MOVES: &str = "Moves without printing";
    pub const PICTURE: &str = "Toolpaths";
    pub const COLOURS: &str = "Colours";
    pub const LAYER: &str = "Layer";
    pub const AT_THE_TOP: &str = "This is the highest layer";
    pub const AT_THE_BOTTOM: &str = "This is the lowest layer";
    pub const LAYER_UP: &str = "One layer up";
    pub const LAYER_DOWN: &str = "One layer down";
    pub const MANY_LAYERS: usize = 10;

    pub fn within(room: ViewerRoom) -> Self {
        Self {
            room,
            ..Self::default()
        }
    }

    pub fn room(&self) -> ViewerRoom {
        self.room
    }

    pub fn name(&mut self, path: Option<FilePath>) -> bool {
        let is_new = self.named != path;

        self.named = path;
        is_new
    }

    pub fn named(&self) -> Option<&FilePath> {
        self.named.as_ref()
    }

    pub fn is_open_as_named(&self) -> bool {
        matches!(
            &self.stage,
            Stage::Open { asked, .. } if self.named.as_ref().is_none_or(|named| *named == asked.path)
        )
    }

    pub fn has(&self, path: &FilePath) -> bool {
        matches!(
            &self.stage,
            Stage::Open { asked, .. } | Stage::Loading { asked, .. } if asked.path == *path
        )
    }

    pub fn is_up_to_date(&self, session: &Session, path: &FilePath) -> bool {
        self.has(path) && !self.has_changed_since(session)
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.stage, Stage::Loading { .. })
    }

    pub fn file(&self) -> Option<&Arc<DecodedFile>> {
        match &self.stage {
            Stage::Open { file, .. } => Some(file),
            _ => None,
        }
    }

    pub fn load(&mut self, session: &Session, path: &FilePath, now: Duration) {
        let asked = Asked::of(session, path);

        self.named = Some(path.clone());
        self.place = None;
        self.stage = Stage::Loading {
            download: Download::new(path.name(), asked.size.unwrap_or_default(), now),
            asked,
        };
    }

    pub fn is_as_large_as(&mut self, size: u64) {
        if let Stage::Loading { asked, download } = &mut self.stage {
            asked.size = Some(size);
            download.is_as_large_as(size);
        }
    }

    pub fn has_read(&mut self, bytes: u64) {
        if let Stage::Loading { download, .. } = &mut self.stage {
            download.has_moved(bytes);
        }
    }

    pub fn open(&mut self, session: &Session, file: Arc<DecodedFile>) {
        let Stage::Loading { asked, .. } = &self.stage else {
            return;
        };

        self.look = ViewerLook {
            layer: file.layers().saturating_sub(1),
            alone: None,
            follows: true,
            camera: self.look.camera.whole(),
            ..self.look
        };
        self.stage = Stage::Open {
            asked: asked.clone(),
            file,
        };
        self.hear(session);
        self.is_led_by_hand = true;
    }

    pub fn fail(&mut self, error: &ViewerError) {
        if let Stage::Loading { asked, .. } = &self.stage {
            self.stage = Stage::Failed {
                path: asked.path.clone(),
                words: error.sentence(),
            };
        }
    }

    pub fn call_off(&mut self) {
        if self.is_loading() {
            self.stage = Stage::Empty;
        }
    }

    pub fn hear(&mut self, session: &Session) -> bool {
        if self.is_an_example {
            return false;
        }

        let place = self.place_of_the_print(session);
        let bed = bed_of(session);
        let layer = place
            .filter(|_| self.look.follows)
            .map_or(self.look.layer, |place| place.layer);

        let has_changed = (place, bed, layer) != (self.place, self.bed, self.look.layer);

        if has_changed {
            self.place = place;
            self.bed = bed;
            self.look.layer = layer;
            self.is_led_by_hand = false;
        }

        has_changed
    }

    pub fn scene(
        &self,
        inks: ViewerInks,
        area: PaintedArea,
        pixels_for_one: f64,
    ) -> Option<ViewerScene> {
        let file = self.file().filter(|file| file.layers() > 0)?;
        let has_room = area.width >= 1.0 && area.height >= 1.0;

        has_room.then(|| ViewerScene {
            file: Arc::clone(file),
            layer: self.look.layer,
            printed: self.printed(),
            nozzle: self
                .place
                .filter(|place| place.layer == self.look.layer)
                .and_then(|place| place.at),
            bed: self.bed,
            colouring: self.look.colouring,
            alone: self.look.alone,
            shows_moves: self.look.shows_moves,
            camera: self.look.camera,
            inks,
            area,
            pixels_for_one: pixels_for_one.clamp(1.0, self.room.most_pixels_for_one()),
            is_led_by_hand: self.is_led_by_hand,
        })
    }

    pub fn layer(&self) -> usize {
        self.look.layer
    }

    pub fn layers(&self) -> usize {
        self.file().map_or(0, |file| file.layers())
    }

    pub fn camera(&self) -> ViewerCamera {
        self.look.camera
    }

    pub fn colouring(&self) -> Colouring {
        self.look.colouring
    }

    pub fn shows_moves(&self) -> bool {
        self.look.shows_moves
    }

    pub fn follows(&self) -> bool {
        self.look.follows && self.place.is_some()
    }

    pub fn go_to(&mut self, layer: usize) {
        self.look.layer = layer.min(self.layers().saturating_sub(1));
        self.look.follows = false;
        self.is_led_by_hand = true;
    }

    pub fn climb(&mut self, layers: usize) {
        self.go_to(self.look.layer.saturating_add(layers));
    }

    pub fn descend(&mut self, layers: usize) {
        self.go_to(self.look.layer.saturating_sub(layers));
    }

    pub fn follow(&mut self, follows: bool) {
        self.look.follows = follows;

        if let Some(place) = self.place.filter(|_| follows) {
            self.look.layer = place.layer;
        }
    }

    pub fn colour_by(&mut self, colouring: Colouring) {
        if self.look.colouring != colouring {
            self.look.colouring = colouring;
            self.look.alone = None;
            self.is_led_by_hand = self.look.camera.face == ViewerFace::InSpace;
        }
    }

    pub fn show_alone(&mut self, key: LegendKey) {
        self.look.alone = (self.look.alone != Some(key)).then_some(key);
        self.is_led_by_hand = self.look.camera.face == ViewerFace::InSpace;
    }

    pub fn show_moves(&mut self, shows_moves: bool) {
        self.look.shows_moves = shows_moves;
    }

    pub fn look_from(&mut self, camera: ViewerCamera) {
        self.look.camera = camera;
        self.is_led_by_hand = true;
    }

    pub fn step(&mut self, step: ViewerStep) {
        let camera = self.look.camera;

        match step {
            ViewerStep::Aside(nudge) => self.look_from(camera.nudged(nudge)),
            ViewerStep::Closer => self.look_from(camera.closer()),
            ViewerStep::Farther => self.look_from(camera.farther()),
            ViewerStep::Whole => self.look_from(camera.turned_back()),
            ViewerStep::LayerUp => self.climb(1),
            ViewerStep::LayerDown => self.descend(1),
        }
    }

    pub(super) fn has_changed_since(&self, session: &Session) -> bool {
        let Stage::Open { asked, .. } = &self.stage else {
            return false;
        };

        session.files().item(&asked.path).is_some_and(|item| {
            is_another(asked.modified, item.modified) || is_another(asked.size, item.size)
        })
    }

    fn printed(&self) -> Printed {
        match self.place {
            None => Printed::Whole,
            Some(place) if place.layer > self.look.layer => Printed::Whole,
            Some(place) if place.layer < self.look.layer => Printed::Nothing,
            Some(place) => Printed::UpTo(place.printed_to),
        }
    }

    fn place_of_the_print(&self, session: &Session) -> Option<PathPlace> {
        let Stage::Open { asked, file } = &self.stage else {
            return None;
        };
        let is_printed = session.file_in_print().as_ref() == Some(&asked.path)
            && !self.has_changed_since(session);

        is_printed
            .then(|| session.known().printer.status().read(VIRTUAL_SDCARD))
            .flatten()
            .and_then(|card: VirtualSdcard| file.paths.place_at(card.file_position))
    }
}

impl Asked {
    fn of(session: &Session, path: &FilePath) -> Self {
        let item = session.files().item(path);

        Self {
            path: path.clone(),
            size: size_of(session, path),
            modified: item.and_then(|item| item.modified),
        }
    }
}

fn is_another<T: PartialEq>(known: Option<T>, now: Option<T>) -> bool {
    known.zip(now).is_some_and(|(known, now)| known != now)
}

pub(super) fn size_of(session: &Session, path: &FilePath) -> Option<u64> {
    let listed = session.files().item(path).and_then(|item| item.size);

    listed.or_else(|| {
        let is_printed = session.file_in_print().as_ref() == Some(path);

        session
            .printer()
            .metadata()
            .filter(|_| is_printed)
            .and_then(|metadata| metadata.size)
    })
}

fn bed_of(session: &Session) -> Option<[[f64; 2]; 2]> {
    let printer = session.known().printer;
    let toolhead = printer.toolhead();

    let is_round = printer
        .status()
        .setting::<BedMeshSettings>(BED_MESH)
        .is_some_and(|mesh| mesh.mesh_radius.is_some());
    let [left, front, ..] = toolhead.axis_minimum;
    let [right, back, ..] = toolhead.axis_maximum;

    let is_a_bed = right - left > 1.0 && back - front > 1.0;

    (is_a_bed && !is_round).then_some([[left, front], [right, back]])
}
