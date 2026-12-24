use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Decoding, ViewerRoom};

use super::core::Core;

#[derive(uniffi::Object)]
pub struct ViewerLoad {
    core: Arc<Core>,
    turn: u64,
    address: String,
    decoding: Mutex<Option<Decoding>>,
}

impl ViewerLoad {
    pub(super) fn new(core: Arc<Core>, turn: u64, address: String) -> Arc<Self> {
        Arc::new(Self {
            core,
            turn,
            address,
            decoding: Mutex::new(Some(Decoding::within(ViewerRoom::Phone))),
        })
    }

    fn is_wanted(&self) -> bool {
        self.core.viewer.lock().load == self.turn
    }
}

#[uniffi::export]
impl ViewerLoad {
    pub fn address(&self) -> String {
        self.address.clone()
    }

    pub fn read(&self, piece: Vec<u8>) {
        let mut decoding = self.decoding.lock();

        if !self.is_wanted() {
            *decoding = None;
            return;
        }

        let Some(decoding) = decoding.as_mut() else {
            return;
        };

        decoding.read(&piece);

        let mut desk = self.core.viewer.lock();

        if desk.load == self.turn {
            desk.viewer.has_read(decoding.bytes_read());
            desk.turns += 1;
        }

        drop(desk);
        self.core.bell.nudge();
    }

    pub fn has_read_all(&self) {
        let Some(decoding) = self.decoding.lock().take() else {
            return;
        };

        if !self.is_wanted() {
            return;
        }

        let file = Arc::new(decoding.finish().finish());

        self.core.look(|view| {
            let mut desk = self.core.viewer.lock();

            if desk.load == self.turn {
                desk.viewer.open(view.session, file);
                desk.turns += 1;
            }
        });
        self.core.stir_the_painter_if_it_can();
        self.core.bell.nudge();
    }
}
