use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Decoding, Viewer, ViewerError, ViewerRoom};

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

    fn give_up(&self, end: impl FnOnce(&mut Viewer)) {
        if self.decoding.lock().take().is_none() {
            return;
        }

        let mut desk = self.core.viewer.lock();

        if desk.load == self.turn {
            end(&mut desk.viewer);
            desk.turns += 1;
        }

        drop(desk);
        self.core.bell.nudge();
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

    pub fn was_refused(&self, status: u16, body: Vec<u8>) {
        let error = ViewerError::of_an_answer(status, &body);

        self.give_up(|viewer| viewer.fail(&error));
    }

    pub fn was_cut(&self) {
        self.give_up(|viewer| viewer.fail(&ViewerError::Lost));
    }

    pub fn call_off(&self) {
        self.give_up(Viewer::call_off);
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
