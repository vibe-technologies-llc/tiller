use leptos::{prelude::*, task::spawn_local};
use tiller_client::{FilePath, Film, Session, Ticket, with_token};
use tiller_protocol::Secret;

use crate::{
    browser::{FilmAddress, whole_film},
    link::{Feed, Link, expect_link},
    pages::files::Fetch,
    parts::{
        button::{Button, Look},
        dialog::Dialog,
        icon::Icon,
    },
};

const CANNOT_BE_PLAYED: &str = "This browser cannot play it. Download it instead.";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Reel {
    Loading,
    At(String),
    Unplayable,
}

fn find_the_reel(link: Link, path: &FilePath, reel: RwSignal<Reel>) {
    let address = path.served_at();

    if !link.read(Session::needs_a_token) {
        reel.set(Reel::At(address));
        return;
    }

    let token: Option<Ticket<Secret>> = link.ask_for_a_token();
    let kept = StoredValue::new_local(None::<FilmAddress>);

    let let_in = link.follow(Feed::Answers, move |_| {
        match token.as_ref().map(Ticket::outcome) {
            Some(None) => None,
            Some(Some(Ok(token))) => Some(Some(with_token(&address, token))),
            None | Some(Some(Err(_))) => Some(None),
        }
    });

    Effect::new(move |_| match let_in.get() {
        None => {}
        Some(None) => reel.set(Reel::Unplayable),

        Some(Some(address)) => spawn_local(async move {
            let film = whole_film(&address).await;
            let found = film
                .as_ref()
                .map_or(Reel::Unplayable, |film| Reel::At(film.as_str().to_owned()));

            let _the_player_may_be_closed_by_now = kept.try_set_value(film);
            let _the_player_may_be_closed_by_now = reel.try_set(found);
        }),
    });
}

#[component]
pub fn Player(film: RwSignal<Option<Film>>, fetch: Fetch) -> impl IntoView {
    let link = expect_link();
    let close = move |()| film.set(None);

    move || {
        film.get().map(|shown| {
            let path = StoredValue::new(shown.path);

            view! {
                <Dialog title=shown.name on_close=close>
                    <Reeled path=path.get_value() />
                    <div class="dialog-buttons">
                        <Button
                            label="Download"
                            icon=Icon::Download
                            on_press=move |()| fetch.start(&path.get_value(), link)
                        />
                        <Button label="Close" look=Look::Primary on_press=close />
                    </div>
                </Dialog>
            }
        })
    }
}

#[component]
fn Reeled(path: FilePath) -> impl IntoView {
    let link = expect_link();
    let reel = RwSignal::new(Reel::Loading);

    find_the_reel(link, &path, reel);

    move || match reel.get() {
        Reel::Loading => {
            view! { <p class="film-reel" role="status">"Loading the video"</p> }.into_any()
        }

        Reel::Unplayable => {
            view! { <p class="film-reel" role="alert">{CANNOT_BE_PLAYED}</p> }.into_any()
        }

        Reel::At(address) => view! {
            <video
                class="film-reel"
                src=address
                controls
                autoplay
                playsinline
                tabindex="0"
                data-focus-first
                aria-label="The video"
                on:error=move |_| reel.set(Reel::Unplayable)
            ></video>
        }
        .into_any(),
    }
}
