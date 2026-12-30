use std::sync::Arc;

use leptos::prelude::*;
use tiller_client::{AboutPrint, FileDeed, HistoryBlank, LookedUp, Page, Section};

use super::{NothingToShow, follow_the_day, follow_the_news, now_and_east};
use crate::{
    browser::screen_pixels,
    controls::ActionButton,
    link::{Link, expect_link},
    pages::ViewerDesk,
    pane::Pane,
    parts::{
        button::{Button, Look},
        card::Card,
        icon::Icon,
        long_name::LongName,
        picture::Picture,
        toned,
    },
    routes::{Route, Router},
};

const PICTURE: u32 = 240;

pub fn follow_one(
    link: Link,
    id: Arc<str>,
    pixels: u32,
) -> Memo<Result<AboutPrint, Option<HistoryBlank>>> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        let (now, east) = now_and_east();

        news.get();
        link.read(|session| match session.prints().print(&id) {
            LookedUp::Found(print) => Ok(AboutPrint::of(session, &print, pixels, now, east)),
            LookedUp::Reading | LookedUp::Missing => Err(HistoryBlank::of_one(session, &id)),
        })
    })
}

#[component]
pub fn PrintPage(id: String) -> impl IntoView {
    let id: Arc<str> = id.into();
    let link = expect_link();
    let pane = expect_context::<Pane>();
    let today = follow_the_day();

    let about = follow_one(link, Arc::clone(&id), screen_pixels(PICTURE));

    link.look_up_print(&id);
    link.read_prices();
    request_animation_frame(move || pane.take_the_focus());

    let inside = move || {
        today.get();

        match about.get() {
            Ok(about) => view! { <Everything about /> }.into_any(),

            Err(blank) => view! {
                <h1>{Page::History.title()}</h1>
                {blank.map(|blank| view! { <NothingToShow blank /> })}
            }
            .into_any(),
        }
    };

    view! {
        <a class="link back" href=Route::path_to(Page::History)>
            "← All prints"
        </a>
        {inside}
    }
}

#[component]
fn Everything(about: AboutPrint) -> impl IntoView {
    let again = match (about.again, about.not_again) {
        (Some(action), _) => view! {
            <ActionButton
                action
                label=Signal::stored(AboutPrint::PRINT_AGAIN.to_owned())
                look=Look::Primary
                icon=Icon::Restart
            />
        }
        .into_any(),

        (None, Some(reason)) => view! {
            <Button
                label=AboutPrint::PRINT_AGAIN
                icon=Icon::Restart
                refused=reason.to_owned()
                on_press=|()| {}
            />
        }
        .into_any(),

        (None, None) => ().into_any(),
    };
    let viewing = about.viewing.map(|path| {
        let desk = expect_context::<ViewerDesk>();
        let router = expect_context::<Router>();

        view! {
            <Button
                label=FileDeed::View.label()
                icon=FileDeed::View.icon()
                on_press=move |()| desk.view(&path, router)
            />
        }
    });
    let deletion = about
        .deletion
        .map(|action| view! { <ActionButton action look=Look::Danger icon=Icon::Bin /> });
    let sections = about
        .sections
        .into_iter()
        .map(|section| view! { <Facts section /> })
        .collect_view();

    view! {
        <header class="past-head">
            <div class="past-big-picture">
                <Picture path=about.picture />
            </div>
            <div class="past-about">
                <p class="quiet">{about.folder}</p>
                <h1>
                    <LongName name=about.name />
                </h1>
                <p class="state" data-tone=toned(about.tone)>
                    {about.headline}
                </p>
                <p>{about.why}</p>
                <div class="past-buttons">{again} {viewing} {deletion}</div>
            </div>
        </header>
        <div class="past-sections">{sections}</div>
    }
}

#[component]
pub fn Facts(section: Section) -> impl IntoView {
    let facts = section
        .facts
        .into_iter()
        .map(|(label, value)| {
            view! {
                <div>
                    <dt>{label}</dt>
                    <dd>{value}</dd>
                </div>
            }
        })
        .collect_view();

    view! {
        <Card title=section.title>
            <dl class="told">{facts}</dl>
        </Card>
    }
}
