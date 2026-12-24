use std::{path::Path, sync::Arc};

use tiller_firmware::Firmware;
pub use tiller_klippy::{Bridge, Klippy, KlippyError, SocketReader, SocketWriter, glance_at};

#[derive(Debug)]
pub struct RunsThePrinter {
    firmware: Arc<dyn Firmware>,
    klipper: Option<Klippy>,
}

impl RunsThePrinter {
    pub fn klipper_at(socket: &Path) -> Self {
        let klipper = Klippy::start(socket);

        Self {
            firmware: Arc::new(klipper.clone()),
            klipper: Some(klipper),
        }
    }

    pub fn other_than_klipper(firmware: Arc<dyn Firmware>) -> Self {
        Self {
            firmware,
            klipper: None,
        }
    }

    pub fn firmware(&self) -> &Arc<dyn Firmware> {
        &self.firmware
    }

    pub fn klipper(&self) -> Option<&Klippy> {
        self.klipper.as_ref()
    }
}
