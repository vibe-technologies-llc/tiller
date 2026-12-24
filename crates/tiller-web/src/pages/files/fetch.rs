use leptos::prelude::*;
use tiller_client::{FilePath, Session, Ticket, with_token};
use tiller_protocol::Secret;

use crate::{
    browser::download,
    link::{Feed, Link},
};

#[derive(Clone, Copy)]
pub struct Fetch(RwSignal<Option<Fetched>>);

#[derive(Clone)]
struct Fetched {
    address: String,
    name: String,
    token: Ticket<Secret>,
}

impl Fetch {
    pub fn new() -> Self {
        Self(RwSignal::new(None))
    }

    pub fn start(self, path: &FilePath, link: Link) {
        self.start_at(path.served_at(), path.name().to_owned(), link);
    }

    pub fn start_at(self, address: String, name: String, link: Link) {
        if link.read(Session::needs_a_token) {
            self.0.set(link.ask_for_a_token().map(|token| Fetched {
                address,
                name,
                token,
            }));
        } else {
            download(&address, &name);
        }
    }

    pub fn finish_once_let_in(self, link: Link) {
        let address = link.follow(Feed::Answers, move |_| {
            self.0.with(|fetched| {
                let Fetched {
                    address,
                    name,
                    token,
                } = fetched.as_ref()?;
                let token = token.outcome()?.as_ref().ok()?;

                Some((name.clone(), with_token(address, token)))
            })
        });

        Effect::new(move |_| {
            if let Some((name, address)) = address.get() {
                download(&address, &name);
                self.0.set(None);
            }
        });
    }
}
