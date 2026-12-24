use tiller_client::{Colouring, ShownViewer, ViewerCamera, ViewerFace};

use super::PrinterConnection;
use crate::{
    MobileError, PrinterPictureArea, PrinterViewerColours, PrinterViewerStep, ShownViewerPicture,
};

#[uniffi::export]
impl PrinterConnection {
    pub fn show_picture(
        &self,
        area: PrinterPictureArea,
        colours: PrinterViewerColours,
    ) -> Result<(), MobileError> {
        let wish = area.wish(&colours)?;

        self.core.painter.wish_for(wish);
        self.core
            .painter
            .stir(&self.core)
            .map_err(MobileError::ThreadNotStarted)
    }

    pub fn picture(&self) -> Option<ShownViewerPicture> {
        self.core.painter.picture()
    }

    pub fn close_picture(&self) {
        self.core.painter.let_go_and_wait();
        self.core.bell.nudge();
    }

    pub fn viewer_go_to_layer(&self, layer: u32) {
        let layer = usize::try_from(layer).unwrap_or(usize::MAX);

        self.core.change_the_viewer(|desk| desk.viewer.go_to(layer));
    }

    pub fn viewer_follow(&self, follows: bool) {
        self.core
            .change_the_viewer(|desk| desk.viewer.follow(follows));
    }

    pub fn viewer_step(&self, step: PrinterViewerStep) {
        self.core
            .change_the_viewer(|desk| desk.viewer.step(step.into()));
    }

    pub fn viewer_face(&self, choice: u32) {
        let Some(face) = ViewerFace::ALL.get(choice as usize) else {
            return;
        };

        self.core
            .change_the_viewer(|desk| desk.viewer.look_from(ViewerCamera::on(*face)));
    }

    pub fn viewer_colour_by(&self, choice: u32) {
        let Some(colouring) = Colouring::ALL.get(choice as usize) else {
            return;
        };

        self.core
            .change_the_viewer(|desk| desk.viewer.colour_by(*colouring));
    }

    pub fn viewer_show_moves(&self, shows_moves: bool) {
        self.core
            .change_the_viewer(|desk| desk.viewer.show_moves(shows_moves));
    }

    pub fn viewer_show_alone(&self, entry: u32) {
        let key = self.core.look(|view| {
            let shown = ShownViewer::of(view.session, &self.core.viewer.lock().viewer)?;

            shown
                .legend
                .entries
                .get(entry as usize)
                .map(|entry| entry.key)
        });

        if let Some(key) = key {
            self.core
                .change_the_viewer(|desk| desk.viewer.show_alone(key));
        }
    }

    pub fn viewer_take(&self, finger: i32, x: f64, y: f64) {
        let Some(at) = self.at_the_picture(x, y) else {
            return;
        };

        self.core.viewer.lock().grip.take(finger, at);
    }

    pub fn viewer_move(&self, finger: i32, x: f64, y: f64) {
        let (Some(wish), Some(to)) = (self.core.painter.wish(), self.at_the_picture(x, y)) else {
            return;
        };

        let mut desk = self.core.viewer.lock();

        let camera = desk.viewer.camera();
        let moved = desk.grip.move_on(finger, to, false, camera, wish.area);

        drop(desk);

        if let Some(camera) = moved {
            self.core
                .change_the_viewer(|desk| desk.viewer.look_from(camera));
        }
    }

    pub fn viewer_let_go(&self, finger: i32) {
        self.core.viewer.lock().grip.let_go(finger);
    }
}

impl PrinterConnection {
    fn at_the_picture(&self, x: f64, y: f64) -> Option<[f64; 2]> {
        let density = self.core.painter.wish()?.density;

        (x.is_finite() && y.is_finite()).then_some([x / density, y / density])
    }
}
