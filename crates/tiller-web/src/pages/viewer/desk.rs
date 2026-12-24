use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

use leptos::{prelude::*, task::spawn_local};
use tiller_client::{
    DecodedFile, Decoding, FilePath, Session, Ticket, Viewer, ViewerError, ViewerRoom, with_token,
};
use tiller_protocol::Secret;

use crate::{
    browser::{CallOff, Stream, is_held_in_a_hand, let_the_page_live, since_the_epoch, uptime},
    link::{Feed, Link},
    routes::{Route, Router},
};

const DECODED_AT_ONCE: usize = 64 * 1024;
const LONGEST_SLICE: Duration = Duration::from_millis(12);

#[derive(Clone, Copy)]
pub struct ViewerDesk {
    link: Link,
    viewer: RwSignal<Viewer>,
    waits_for_a_token: RwSignal<Option<(FilePath, Ticket<Secret>)>>,
    under_way: StoredValue<Option<UnderWay>, LocalStorage>,
}

struct UnderWay {
    is_wanted: Rc<Cell<bool>>,
    _call_off: Rc<CallOff>,
}

struct Slice(Duration);

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.is_wanted.set(false);
    }
}

impl Slice {
    async fn rest_when_it_is_time(&mut self) {
        if uptime().saturating_sub(self.0) >= LONGEST_SLICE {
            let_the_page_live().await;
            self.0 = uptime();
        }
    }
}

impl ViewerDesk {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            viewer: RwSignal::new(Viewer::within(ViewerRoom::Browser)),
            waits_for_a_token: RwSignal::new(None),
            under_way: StoredValue::new_local(None),
        }
    }

    #[must_use]
    pub fn goes_on_by_itself(self) -> Self {
        if is_held_in_a_hand() {
            self.viewer.set(Viewer::within(ViewerRoom::Phone));
        }

        let has_answered = self.link.follow(Feed::Answers, move |_| {
            self.waits_for_a_token
                .read()
                .as_ref()
                .is_some_and(|(_, token)| !token.is_waiting())
        });

        Effect::new(move |_| {
            if has_answered.get() {
                self.enter_once_let_in();
            }
        });

        self
    }

    pub fn viewer(self) -> RwSignal<Viewer> {
        self.viewer
    }

    pub fn view(self, path: &FilePath, router: Router) {
        let is_there = self
            .link
            .read(|session| self.viewer.read_untracked().is_up_to_date(session, path));

        if !is_there {
            self.load(path);
        }

        router.go(&Route::path_to_view(path));
    }

    pub fn load(self, path: &FilePath) {
        self.stop();
        self.link.read(|session| {
            self.viewer
                .update(|viewer| viewer.load(session, path, since_the_epoch()));
        });

        if !self.link.read(Session::needs_a_token) {
            self.fetch(path.served_at());
            return;
        }

        match self.link.ask_for_a_token() {
            Some(token) => self.waits_for_a_token.set(Some((path.clone(), token))),
            None => self.fail(&ViewerError::Lost),
        }
    }

    pub fn call_off(self) {
        self.stop();
        self.viewer.update(Viewer::call_off);
    }

    pub fn enter_once_let_in(self) {
        let waited = self
            .waits_for_a_token
            .try_update(|waiting| waiting.take_if(|(_, token)| !token.is_waiting()))
            .flatten();
        let Some((path, token)) = waited else {
            return;
        };

        match token.outcome() {
            Some(Ok(token)) => self.fetch(with_token(&path.served_at(), token)),
            _ => self.fail(&ViewerError::NotLetIn),
        }
    }

    fn stop(self) {
        self.under_way.set_value(None);
        self.waits_for_a_token.set(None);
    }

    fn fail(self, error: &ViewerError) {
        self.viewer.update(|viewer| viewer.fail(error));
    }

    fn fetch(self, address: String) {
        let is_wanted = Rc::new(Cell::new(true));
        let call_off = Rc::new(CallOff::new());

        self.under_way.set_value(Some(UnderWay {
            is_wanted: Rc::clone(&is_wanted),
            _call_off: Rc::clone(&call_off),
        }));

        spawn_local(async move {
            let decoded = self.read(&address, &call_off, &is_wanted).await;

            if !is_wanted.get() {
                return;
            }

            match decoded {
                Ok(file) => self.link.read(|session| {
                    self.viewer
                        .update(|viewer| viewer.open(session, Arc::new(file)));
                }),
                Err(error) => self.fail(&error),
            }
        });
    }

    pub(super) async fn read(
        self,
        address: &str,
        call_off: &CallOff,
        is_wanted: &Cell<bool>,
    ) -> Result<DecodedFile, ViewerError> {
        let mut stream = Stream::open(address, call_off).await?;
        let mut decoding = Decoding::within(self.viewer.read_untracked().room());
        let mut slice = Slice(uptime());

        if let Some(size) = stream.size().filter(|_| is_wanted.get()) {
            self.viewer.update(|viewer| viewer.is_as_large_as(size));
        }

        while let Some(piece) = stream.next().await? {
            for part in piece.chunks(DECODED_AT_ONCE) {
                decoding.read(part);
                slice.rest_when_it_is_time().await;
            }

            if !is_wanted.get() {
                return Err(ViewerError::Lost);
            }

            let read = decoding.bytes_read();

            self.viewer.update(|viewer| viewer.has_read(read));
        }

        let mut ready = decoding.finish();

        while !ready.go_on() {
            slice.rest_when_it_is_time().await;
        }

        Ok(ready.finish())
    }
}
