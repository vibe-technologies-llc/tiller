use leptos::{ev::Event, prelude::*};
use tiller_client::{Session, Ticket, with_token};
use tiller_protocol::Secret;
use wasm_bindgen::JsCast as _;
use web_sys::HtmlImageElement;

use super::icon::{Glyph, Icon};
use crate::link::{Feed, Link, expect_link};

#[derive(Clone, PartialEq)]
pub enum Source {
    Nothing,
    At { path: String, address: String },
    Refused { path: String },
}

#[derive(Clone)]
enum Way {
    Open,
    Behind(Option<Ticket<Secret>>),
}

#[derive(Clone, Copy)]
pub struct Request {
    link: Link,
    asked: RwSignal<Option<(String, Way)>>,
}

impl Request {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            asked: RwSignal::new(None),
        }
    }

    pub fn make(self, path: Option<String>) {
        let asked = path.map(|path| {
            let way = if self.link.read(Session::needs_a_token) {
                Way::Behind(self.link.ask_for_a_token())
            } else {
                Way::Open
            };

            (path, way)
        });

        self.asked.set(asked);
    }

    pub fn make_elsewhere(self, address: String) {
        self.asked.set(Some((address, Way::Open)));
    }

    pub fn follow(self) -> Memo<Source> {
        self.link.follow(Feed::Answers, move |_| {
            self.asked.with(|asked| {
                let Some((path, way)) = asked else {
                    return Source::Nothing;
                };
                let path = path.clone();

                match way {
                    Way::Open => Source::At {
                        address: path.clone(),
                        path,
                    },

                    Way::Behind(None) => Source::Refused { path },

                    Way::Behind(Some(token)) => match token.outcome() {
                        None => Source::Nothing,
                        Some(Ok(token)) => Source::At {
                            address: with_token(&path, token),
                            path,
                        },
                        Some(Err(_)) => Source::Refused { path },
                    },
                }
            })
        })
    }
}

#[component]
pub fn Picture(
    #[prop(into)] path: Signal<Option<String>>,
    #[prop(optional)] on_shown: Option<Callback<HtmlImageElement>>,
) -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let missing = RwSignal::new(None::<String>);
    let request = Request::new(link);
    let source = request.follow();

    let wanted = Memo::new(move |_| {
        path.get()
            .filter(|path| missing.read().as_ref() != Some(path))
    });

    Effect::new(move |_| {
        if !is_old.get() {
            missing.set(None);
        }
    });

    Effect::new(move |_| request.make(wanted.get()));

    Effect::new(move |_| {
        if let Source::Refused { path } = source.get() {
            missing.set(Some(path));
        }
    });

    let is_there = Memo::new(move |_| matches!(*source.read(), Source::At { .. }));
    let address = Memo::new(move |_| match source.get() {
        Source::At { address, .. } => address,
        Source::Nothing | Source::Refused { .. } => String::new(),
    });

    let miss = move |_| {
        if let Source::At { path, .. } = source.get_untracked() {
            missing.set(Some(path));
        }
    };

    let shown = move |event: Event| {
        let picture = event
            .target()
            .and_then(|target| target.dyn_into::<HtmlImageElement>().ok());

        if let (Some(on_shown), Some(picture)) = (on_shown, picture) {
            on_shown.run(picture);
        }
    };

    let picture = move || {
        if is_there.get() {
            view! { <img src=address alt="" decoding="async" on:load=shown on:error=miss /> }
                .into_any()
        } else {
            view! { <Glyph icon=Icon::Viewer /> }.into_any()
        }
    };

    view! { <div class="picture">{picture}</div> }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_client::Credential;

    use super::*;
    use crate::{bench::Bench, browser::since_the_epoch};

    const PATH: &str = "/server/files/gcodes/.thumbs/benchy.png?modified=1";
    const ASKING: &str = "access.oneshot_token";

    fn address(source: &Source) -> Option<&str> {
        match source {
            Source::At { address, .. } => Some(address),
            Source::Nothing | Source::Refused { .. } => None,
        }
    }

    fn tokens_asked_for(bench: &Bench) -> usize {
        bench
            .answer_everything()
            .iter()
            .filter(|(method, _)| method == ASKING)
            .count()
    }

    #[test]
    fn a_picture_on_a_trusted_connection_keeps_its_address() {
        let bench = Bench::with(json!({}));
        let request = Request::new(bench.link);
        let source = request.follow();

        request.make(Some(PATH.to_owned()));

        assert_eq!(address(&source.get_untracked()), Some(PATH));
        assert_eq!(tokens_asked_for(&bench), 0);
    }

    #[test]
    fn a_picture_behind_a_login_brings_a_token_of_its_own_each_time_it_is_asked_for() {
        let bench = Bench::with(json!({}));

        bench.link.change(|session| {
            session.sign_in(since_the_epoch(), Credential::ApiKey("key".to_owned()));
        });
        bench.answer_everything();

        let request = Request::new(bench.link);
        let source = request.follow();

        request.make(Some(PATH.to_owned()));

        assert_eq!(address(&source.get_untracked()), None);
        assert_eq!(tokens_asked_for(&bench), 1);
        assert_eq!(
            address(&source.get_untracked()),
            Some(format!("{PATH}&token=ok").as_str())
        );
        assert_eq!(tokens_asked_for(&bench), 0);

        request.make(Some(PATH.to_owned()));

        assert_eq!(tokens_asked_for(&bench), 1);
    }
}
