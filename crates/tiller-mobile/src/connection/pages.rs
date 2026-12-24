use std::sync::Arc;

use tiller_client::{Decoding, FileSearch, Onlooker, SigningWay, Unfilled, ViewerRoom};
use tiller_link::{Address, Link};

use super::{
    PrinterConnection,
    wishes::{FolderWish, read_the_history, read_the_machine, read_the_timelapse},
};
use crate::{
    MobileError, Pressed, PrinterArea, PrinterZone, ShownCameras, ShownCurves, ShownFiles,
    ShownHistory, ShownMachine, ShownMesh, ShownQueue, ShownSettings, ShownSignIn, ShownTimelapse,
    ShownViewerPage, action::file_path, shown::plot,
};

#[uniffi::export]
impl PrinterConnection {
    pub fn keep_time_of(&self, zone: Box<dyn PrinterZone>) {
        self.core.keep_the_time_of(Arc::from(zone));
    }

    pub fn sign_in(
        &self,
        name: String,
        password: String,
        source: Option<String>,
    ) -> Result<(), MobileError> {
        let credential = SigningWay::User
            .credential("", &name, &password)
            .map_err(|missing| match missing {
                Unfilled::Password => MobileError::PasswordMissing,
                Unfilled::Username | Unfilled::ApiKey => MobileError::UsernameMissing,
            })?;

        self.core.sign_in(credential, source);
        Ok(())
    }

    pub fn sign_out(&self) -> Pressed {
        self.core.sign_out()
    }

    pub fn signing_in(&self) -> ShownSignIn {
        let address: &Address = &self.core.address;
        let is_protected = address.is_protected_on_the_way();

        self.core.look(|view| ShownSignIn::of(view, is_protected))
    }

    pub fn credential_to_be_kept(&self) -> Option<String> {
        self.core.credential()?.to_be_kept()
    }

    pub fn open_folder(&self, folder: String) -> Result<(), MobileError> {
        let folder = file_path(&folder)?;
        let search = FileSearch::default();
        let depth = search.depth();

        let wished = FolderWish {
            folder: folder.clone(),
            search,
        };

        self.core.wish(
            PrinterArea::Files,
            |wishes| wishes.files = Some(wished),
            |link| link.read_files(&folder, depth),
        );
        Ok(())
    }

    pub fn search_files(&self, text: String) {
        let Some(mut wish) = self.core.wishes().files else {
            return;
        };

        wish.search.text = text;

        let (folder, depth) = (wish.folder.clone(), wish.search.depth());

        self.core.wish(
            PrinterArea::Files,
            |wishes| wishes.files = Some(wish),
            |link| link.read_files(&folder, depth),
        );
    }

    pub fn files(&self, first: u32, count: u32) -> Option<ShownFiles> {
        self.core.look(|view| ShownFiles::of(view, first, count))
    }

    pub fn read_queue(&self) {
        self.core.wish(PrinterArea::Queue, |_| {}, Link::read_queue);
    }

    pub fn queue(&self, first: u32, count: u32) -> ShownQueue {
        self.core.look(|view| ShownQueue::of(view, first, count))
    }

    pub fn read_history(&self, newest: u32) {
        let newest = usize::try_from(newest).unwrap_or(usize::MAX);

        self.core.wish(
            PrinterArea::History,
            |wishes| wishes.history = Some(wishes.history.unwrap_or_default().max(newest)),
            |link| read_the_history(link, newest),
        );
    }

    pub fn history(&self, first: u32, count: u32) -> ShownHistory {
        self.core.look(|view| ShownHistory::of(view, first, count))
    }

    pub fn read_bed_mesh(&self) {
        self.core.wish(PrinterArea::BedMesh, |_| {}, |_| {});
    }

    pub fn bed_mesh(&self, first_row: u32, rows: u32) -> ShownMesh {
        self.core.look(|view| ShownMesh::of(view, first_row, rows))
    }

    pub fn view_file(&self, file: Option<String>) -> Result<(), MobileError> {
        let path = file.as_deref().map(file_path).transpose()?;
        let mut desk = self.core.viewer.lock();

        desk.viewer.name(path);
        desk.turns += 1;
        drop(desk);

        self.core.wish(PrinterArea::Viewer, |_| {}, |_| {});
        Ok(())
    }

    pub fn load_viewed_file(&self) -> Option<String> {
        let now = super::clock::since_the_epoch();
        let path = self.core.viewer.lock().viewer.named().cloned()?;

        self.core.look(|view| {
            let mut desk = self.core.viewer.lock();

            desk.viewer.load(view.session, &path, now);
            desk.decoding = Some(Decoding::within(ViewerRoom::Phone));
            desk.turns += 1;
        });
        self.core.bell.nudge();

        Some(path.served_at())
    }

    pub fn viewer_read(&self, piece: Vec<u8>) {
        let mut desk = self.core.viewer.lock();

        let desk = &mut *desk;

        if let Some(decoding) = &mut desk.decoding {
            decoding.read(&piece);
            desk.viewer.has_read(decoding.bytes_read());
            desk.turns += 1;
        }

        self.core.bell.nudge();
    }

    pub fn viewer_has_read_all(&self) {
        let Some(decoding) = self.core.viewer.lock().decoding.take() else {
            return;
        };
        let file = Arc::new(decoding.finish().finish());

        self.core.look(|view| {
            let mut desk = self.core.viewer.lock();

            desk.viewer.open(view.session, file);
            desk.turns += 1;
        });
        self.core.bell.nudge();
    }

    pub fn viewer_go_to_layer(&self, layer: u32) {
        let mut desk = self.core.viewer.lock();

        desk.viewer
            .go_to(usize::try_from(layer).unwrap_or(usize::MAX));
        desk.turns += 1;
        drop(desk);

        self.core.bell.nudge();
    }

    pub fn viewer_follow(&self, follows: bool) {
        let mut desk = self.core.viewer.lock();

        desk.viewer.follow(follows);
        desk.turns += 1;
        drop(desk);

        self.core.bell.nudge();
    }

    pub fn viewer(&self) -> ShownViewerPage {
        self.core
            .look(|view| ShownViewerPage::of(view, &self.core.viewer.lock().viewer))
    }

    pub fn read_cameras(&self) {
        let onlooker = Onlooker {
            host: self.core.address.host().to_owned(),
            is_protected: self.core.address.is_secure(),
            ..Onlooker::default()
        };

        self.core.wish(
            PrinterArea::Cameras,
            |wishes| wishes.cameras = Some(onlooker),
            Link::read_cameras,
        );
    }

    pub fn cameras(&self) -> ShownCameras {
        self.core.look(ShownCameras::of)
    }

    pub fn read_timelapse(&self, films: u32) {
        let films = usize::try_from(films).unwrap_or(usize::MAX);

        self.core.wish(
            PrinterArea::Timelapse,
            |wishes| wishes.films = Some(films),
            read_the_timelapse,
        );
    }

    pub fn timelapse(&self) -> ShownTimelapse {
        self.core.look(ShownTimelapse::of)
    }

    pub fn read_machine(&self) {
        self.core
            .wish(PrinterArea::Machine, |_| {}, read_the_machine);
    }

    pub fn machine(&self) -> ShownMachine {
        self.core.look(ShownMachine::of)
    }

    pub fn read_settings(&self) {
        self.core
            .wish(PrinterArea::Settings, |_| {}, Link::read_settings);
    }

    pub fn settings(&self) -> ShownSettings {
        self.core.look(ShownSettings::of)
    }

    pub fn read_temperature_curves(&self) {
        self.core
            .wish(PrinterArea::TemperatureCurves, |_| {}, |_| {});
    }

    pub fn temperature_curves(
        &self,
        width: f64,
        height: f64,
        seconds: u32,
    ) -> Result<ShownCurves, MobileError> {
        let plot = plot(width, height, seconds)?;

        Ok(self.core.look(|view| ShownCurves::of(view, plot)))
    }
}
