use leptos::prelude::*;
use tiller_client::{ArchiveWords, FilePath, Notice, Session, Ticket, format, with_token};
use tiller_protocol::{
    Secret,
    calls::files::{PackFiles, PackedFiles},
};

use crate::{
    browser::download,
    link::{Feed, Link},
};

#[derive(Clone, Copy)]
pub struct Fetch(RwSignal<Option<Fetched>>);

#[derive(Clone)]
enum Fetched {
    Token {
        address: String,
        name: String,
        token: Ticket<Secret>,
    },
    Pack(Ticket<PackedFiles>),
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
            self.0
                .set(link.ask_for_a_token().map(|token| Fetched::Token {
                    address,
                    name,
                    token,
                }));
        } else {
            download(&address, &name);
        }
    }

    pub fn pack(self, call: &PackFiles, link: Link) {
        match link.ask(call) {
            Ok(ticket) => self.0.set(Some(Fetched::Pack(ticket))),

            Err(problem) => link.tell(Notice {
                title: ArchiveWords::NOT_DOWNLOADED.to_owned(),
                words: format::sentence(&problem.to_string()),
            }),
        }
    }

    pub fn finish_once_let_in(self, link: Link) {
        let ready = link.follow(Feed::Answers, move |_| {
            self.0.with(|fetched| match fetched.as_ref()? {
                Fetched::Token {
                    address,
                    name,
                    token,
                } => {
                    let token = token.outcome()?.as_ref().ok()?;

                    Some(Ok((name.clone(), Secret::new(with_token(address, token)))))
                }

                Fetched::Pack(ticket) => Some(match ticket.outcome()? {
                    Ok(packed) => Ok((packed.filename.clone(), packed.path.clone())),
                    Err(problem) => Err(ArchiveWords::problem(problem)),
                }),
            })
        });

        Effect::new(move |_| {
            if let Some(outcome) = ready.get() {
                match outcome {
                    Ok((name, address)) => download(address.reveal(), &name),

                    Err(words) => link.tell(Notice {
                        title: ArchiveWords::NOT_DOWNLOADED.to_owned(),
                        words,
                    }),
                }

                self.0.set(None);
            }
        });
    }
}
