mod developing;
mod follower;
mod slot;

use std::{sync::Arc, thread};

use self::follower::Follower;
pub use self::slot::Slot;
use super::{PrinterConnection, core::Core};
use crate::{MobileError, PrinterCameraListener, ShownCameraPicture, ShownCameraWatch};

const THREAD_NAME: &str = "tiller-watch";
const SMALLEST_SIDE: u32 = 16;

#[derive(uniffi::Object)]
pub struct PrinterCameraWatch {
    core: Arc<Core>,
    uid: String,
    slot: Arc<Slot>,
}

impl PrinterCameraWatch {
    fn new(core: Arc<Core>, uid: String, listener: Box<dyn PrinterCameraListener>) -> Arc<Self> {
        let slot = Arc::new(Slot::new(listener));

        Arc::new(Self { core, uid, slot })
    }
}

impl Drop for PrinterCameraWatch {
    fn drop(&mut self) {
        self.slot.stop();
    }
}

#[uniffi::export]
impl PrinterCameraWatch {
    pub fn start(&self, largest_side: u32) -> Result<(), MobileError> {
        self.slot.want_sides_of(largest_side.max(SMALLEST_SIDE));
        self.core.look_at_one_camera_alone(&self.uid, &self.slot);

        if !self.slot.begins() {
            return Ok(());
        }

        let follower = Follower::new(
            Arc::clone(&self.core),
            self.uid.clone(),
            Arc::clone(&self.slot),
        );

        thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || follower.follow())
            .map(drop)
            .map_err(|problem| {
                self.slot.has_no_thread();
                MobileError::ThreadNotStarted(problem)
            })
    }

    pub fn stop(&self) {
        self.slot.stop();
    }

    pub fn picture(&self) -> Option<ShownCameraPicture> {
        self.slot.take_the_picture()
    }

    pub fn state(&self) -> ShownCameraWatch {
        self.slot.state()
    }
}

#[uniffi::export]
impl PrinterConnection {
    pub fn watch_camera(
        &self,
        id: String,
        listener: Box<dyn PrinterCameraListener>,
    ) -> Arc<PrinterCameraWatch> {
        PrinterCameraWatch::new(Arc::clone(&self.core), id, listener)
    }
}
