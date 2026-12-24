use std::time::Duration;

use leptos::prelude::*;
use tiller_client::{Film, Films, Topic};

use super::{NothingToShow, measuring::Measuring, player::Player};
use crate::{
    browser::{every_second, seconds_east, since_the_epoch},
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    pages::files::Fetch,
    parts::{
        button::{Button, Look},
        card::Card,
        icon::{Glyph, Icon},
        picture::Picture,
    },
};

fn follow_the_news(link: Link) -> Memo<(u64, u64, tiller_client::Phase)> {
    let files = link.follow(Feed::Topic(Topic::Files), |session| {
        session.files().revision()
    });
    let lengths = link.follow(Feed::Topic(Topic::Timelapse), |session| {
        session.timelapse().revision()
    });
    let phase = link.follow(Feed::Printer, tiller_client::Session::phase);

    Memo::new(move |_| (files.get(), lengths.get(), phase.get()))
}

pub fn follow_the_films(link: Link, minute: Signal<Duration>, most: Signal<usize>) -> Memo<Films> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        news.get();
        minute.get();
        link.read(|session| Films::of(session, most.get(), since_the_epoch(), seconds_east))
    })
}

#[component]
pub fn FilmShelf() -> impl IntoView {
    let link = expect_link();
    let most = RwSignal::new(Films::AT_ONCE);
    let played = RwSignal::new(None::<Film>);
    let fetch = Fetch::new();

    let seconds = every_second();
    let minute = Memo::new(move |_| {
        seconds.track();
        Duration::from_mins(since_the_epoch().as_secs() / 60)
    });
    let films = follow_the_films(link, minute.into(), most.into());
    let blank = Memo::new(move |_| films.read().blank.clone());
    let more = Memo::new(move |_| films.read().more);

    fetch.finish_once_let_in(link);
    Measuring::new(link).goes_on_by_itself(Signal::derive(move || films.track()), most.into());

    let paths = move || {
        films.with(|films| {
            films
                .films
                .iter()
                .map(|film| film.path.clone())
                .collect::<Vec<_>>()
        })
    };

    let card = move |path: tiller_client::FilePath| {
        let film = Memo::new(move |last: Option<&Option<Film>>| {
            films
                .with(|films| films.films.iter().find(|film| film.path == path).cloned())
                .or_else(|| last.cloned().flatten())
        });

        view! {
            <li>
                {move || {
                    film.get()
                        .map(|film| {
                            view! {
                                <FilmCard
                                    film
                                    on_play=move |film| played.set(Some(film))
                                    on_download=move |film: Film| {
                                        fetch.start(&film.path, link);
                                    }
                                />
                            }
                        })
                }}
            </li>
        }
    };

    view! {
        <Card title="Videos">
            {move || {
                blank
                    .get()
                    .map(|blank| {
                        view! {
                            <NothingToShow
                                blank
                                on_try_again=move |()| link.read_files_again()
                            />
                        }
                    })
            }}
            <ul class="films">
                <For each=paths key=Clone::clone children=card />
            </ul>
            <Show when=move || { more.get() > 0 }>
                <div>
                    <Button
                        label=move || format!("Show {} more", more.get().min(Films::AT_ONCE))
                        on_press=move |()| most.update(|most| *most += Films::AT_ONCE)
                    />
                </div>
            </Show>
            <Player film=played fetch />
        </Card>
    }
}

#[component]
pub fn FilmCard(
    film: Film,
    #[prop(into)] on_play: Callback<Film>,
    #[prop(into)] on_download: Callback<Film>,
) -> impl IntoView {
    let kept = StoredValue::new(film.clone());
    let is_a_video = film.is_a_video();
    let delete = film.delete();
    let spoken = |deed: &str| {
        Some(format!(
            "{deed} {}",
            kept.with_value(|film| film.name.clone())
        ))
    };

    let face = if is_a_video {
        view! {
            <button
                type="button"
                class="film-face"
                tabindex="-1"
                aria-hidden="true"
                on:click=move |_| on_play.run(kept.get_value())
            >
                <Picture path=film.picture />
                <span class="film-play">
                    <Glyph icon=Icon::Play />
                </span>
            </button>
        }
        .into_any()
    } else {
        view! {
            <div class="film-face">
                <Glyph icon=Icon::Files />
            </div>
        }
        .into_any()
    };

    let play = is_a_video.then(|| {
        view! {
            <Button
                label="Play"
                spoken=spoken("Play")
                icon=Icon::Play
                on_press=move |()| on_play.run(kept.get_value())
            />
        }
    });

    view! {
        <article class="film" aria-label=film.in_words>
            {face}
            <h3>{film.name}</h3>
            <p class="quiet">{film.in_short}</p>
            <div class="film-deeds">
                {play}
                <Button
                    label="Download"
                    spoken=spoken("Download")
                    icon=Icon::Download
                    on_press=move |()| on_download.run(kept.get_value())
                />
                <ActionButton
                    action=delete
                    spoken=spoken("Delete")
                    look=Look::Bare
                    icon=Icon::Bin
                />
            </div>
        </article>
    }
}
