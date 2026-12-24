use leptos::prelude::*;
use tiller_client::{FilePath, Session, Ticket, with_token};
use tiller_protocol::Secret;

use crate::{
    browser::download,
    link::{Feed, Link},
};

#[derive(Clone, Copy)]
pub struct Fetch(RwSignal<Option<(FilePath, Ticket<Secret>)>>);

impl Fetch {
    pub fn new() -> Self {
        Self(RwSignal::new(None))
    }

    pub fn start(self, path: &FilePath, link: Link) {
        if link.read(Session::needs_a_token) {
            self.0
                .set(link.ask_for_a_token().map(|token| (path.clone(), token)));
        } else {
            download(&path.served_at(), path.name());
        }
    }

    pub fn finish_once_let_in(self, link: Link) {
        let address = link.follow(Feed::Answers, move |_| {
            self.0.with(|fetched| {
                let (path, token) = fetched.as_ref()?;
                let token = token.outcome()?.as_ref().ok()?;

                Some((path.clone(), with_token(&path.served_at(), token)))
            })
        });

        Effect::new(move |_| {
            if let Some((path, address)) = address.get() {
                download(&address, path.name());
                self.0.set(None);
            }
        });
    }
}
