use leptos::{prelude::*, task::spawn_local};
use tiller_client::{FilmPart, FilmProbe, Films, Session, Ticket, with_token};
use tiller_protocol::Secret;

use crate::{
    browser::read_a_part,
    link::{Feed, Link},
};

#[derive(Clone)]
struct Asked {
    probe: FilmProbe,
    token: Option<Ticket<Secret>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Due {
    Nothing,
    Read { address: String, part: FilmPart },
    IsOver,
}

#[derive(Clone, Copy)]
pub struct Measuring {
    link: Link,
    asked: RwSignal<Option<Asked>>,
}

impl Measuring {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            asked: RwSignal::new(None),
        }
    }

    pub fn begin(self, most: usize) {
        if self.asked.read_untracked().is_some() {
            return;
        }

        if let Some(probe) = self
            .link
            .read(|session| Films::next_to_measure(session, most))
        {
            self.ask(probe);
        }
    }

    pub fn follow(self) -> Memo<Due> {
        self.link.follow(Feed::Answers, move |_| {
            self.asked.with(|asked| {
                let Some(Asked { probe, token }) = asked else {
                    return Due::Nothing;
                };
                let Some(part) = probe.next() else {
                    return Due::IsOver;
                };
                let address = probe.path().served_at();

                match token.as_ref().map(Ticket::outcome) {
                    None => Due::Read { address, part },
                    Some(None) => Due::Nothing,
                    Some(Some(Err(_))) => Due::IsOver,

                    Some(Some(Ok(token))) => Due::Read {
                        address: with_token(&address, token),
                        part,
                    },
                }
            })
        })
    }

    pub fn took(self, bytes: Option<&[u8]>) {
        let Some(Asked { mut probe, .. }) = self.asked.try_get_untracked().flatten() else {
            return;
        };

        match bytes {
            Some(bytes) => probe.took(bytes),
            None => probe.failed(),
        }

        if probe.next().is_some() {
            self.ask(probe);
        } else {
            self.asked.set(Some(Asked { probe, token: None }));
        }
    }

    pub fn end(self) {
        if let Some(Asked { mut probe, .. }) = self.asked.get_untracked() {
            if probe.next().is_some() {
                probe.failed();
            }

            self.asked.set(None);
            self.link.film_was_measured(probe);
        }
    }

    pub fn goes_on_by_itself(self, news: Signal<()>, most: Signal<usize>) {
        let due = self.follow();

        Effect::new(move |_| {
            news.get();
            self.asked.track();
            self.begin(most.get());
        });

        Effect::new(move |_| match due.get() {
            Due::Nothing => {}
            Due::IsOver => self.end(),

            Due::Read { address, part } => spawn_local(async move {
                let bytes = read_a_part(&address, part).await;

                self.took(bytes.as_deref());
            }),
        });
    }

    fn ask(self, probe: FilmProbe) {
        let needs_a_token = self.link.read(Session::needs_a_token);
        let token = needs_a_token.then(|| self.link.ask_for_a_token()).flatten();

        self.asked.set(Some(Asked { probe, token }));
    }
}
