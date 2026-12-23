use std::{
    sync::Arc,
    thread::{self, JoinHandle},
};

use parking_lot::Mutex;
use tiller_client::{Action, Credential, Reach, Session, SessionError, Ticket};
use tiller_protocol::{Call, calls::printer::Acknowledged};
use tokio::runtime::Builder;

use crate::{
    LinkError, LinkOptions, Standing, Updates,
    run::{Route, keep_connected},
    shared::Shared,
    trust::Trust,
};

const THREAD_NAME: &str = "tiller-link";

pub struct Link {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

struct Ending(Arc<Shared>);

impl Drop for Ending {
    fn drop(&mut self) {
        self.0.ended(Standing::Closed);
        self.0.end_the_news();
    }
}

impl Link {
    pub fn start(options: LinkOptions) -> Result<(Self, Updates), LinkError> {
        let trust = Trust::in_public_authorities()?;
        let runtime = Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(LinkError::RuntimeNotStarted)?;
        let (shared, woken) = Shared::new(Session::new(options.session));
        let shared = Arc::new(shared);

        let route = Route {
            address: options.address,
            trust,
            timing: options.timing,
            roll: options.roll,
        };
        let kept = Ending(Arc::clone(&shared));

        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                runtime.block_on(keep_connected(&kept.0, route));
                runtime.shutdown_background();
            })
            .map_err(LinkError::ThreadNotStarted)?;

        let updates = Updates::new(Arc::clone(&shared), woken);
        let link = Self {
            shared,
            thread: Mutex::new(Some(thread)),
        };

        Ok((link, updates))
    }

    pub fn read<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        self.shared.read(look)
    }

    pub fn standing(&self) -> Standing {
        self.shared.standing()
    }

    pub fn emergency_stop(&self) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared.change(|session, _| session.emergency_stop())
    }

    pub fn press(&self, action: &Action) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared
            .change(|session, now| session.press(now, action))
    }

    pub fn send_typed(&self, text: &str) -> Result<Ticket<Acknowledged>, SessionError> {
        self.shared
            .change(|session, now| session.send_typed(now, text))
    }

    pub fn call<C: Call>(&self, call: &C) -> Result<Ticket<C::Reply>, SessionError>
    where
        C::Reply: Send + Sync + 'static,
    {
        self.shared.change(|session, _| session.call(call))
    }

    pub fn sign_in(&self, credential: Credential) {
        self.shared
            .change(|session, now| session.sign_in(now, credential));
    }

    pub fn sign_out(&self) -> Result<(), SessionError> {
        self.shared.change(Session::sign_out)
    }

    pub fn read_prints(&self, reach: Reach) {
        self.shared.change(|session, _| session.read_prints(reach));
    }

    pub fn read_prints_again(&self) {
        self.shared.change(|session, _| session.read_prints_again());
    }

    pub fn look_up_print(&self, id: &str) {
        self.shared.change(|session, _| session.look_up_print(id));
    }

    pub fn check_now(&self) {
        self.shared.doubt();
    }

    pub fn close(&self) {
        self.shared.close();
    }

    pub fn close_and_wait(&self) {
        self.close();

        if let Some(thread) = self.thread.lock().take() {
            let _a_panic_has_been_printed = thread.join();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.close();
    }
}
