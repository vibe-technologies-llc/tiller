mod changing;
mod head;
mod start;

use leptos::prelude::*;
use tiller_client::{KampRow, Page, Phase, Session, SetupBlank, SetupHead, SetupRow, Topic};

use self::{changing::Changing, head::Head, start::StartOfAPrint};
use crate::{
    link::{Feed, Link, expect_link},
    pane::Pane,
    parts::{button::Button, card::Card, empty::Empty, icon::Icon, toned},
    routes::Route,
};

fn follow_the_setup<T>(link: Link, read: impl Fn(&Session) -> T + Send + Sync + 'static) -> Memo<T>
where
    T: PartialEq + Send + Sync + 'static,
{
    let news = follow_the_news(link);

    Memo::new(move |_| {
        news.get();
        link.read(&read)
    })
}

fn follow_the_news(link: Link) -> Memo<(u64, Phase)> {
    let revision = link.follow(Feed::Topic(Topic::Setup), |session| {
        session.setup().revision()
    });
    let phase = link.follow(Feed::Printer, Session::phase);

    Memo::new(move |_| (revision.get(), phase.get()))
}

#[component]
pub fn SetupPage() -> impl IntoView {
    let link = expect_link();
    let pane = expect_context::<Pane>();
    let blank = follow_the_setup(link, SetupBlank::of);

    link.read_setup();
    request_animation_frame(move || pane.take_the_focus());

    let inside = move || match blank.get() {
        Some(blank) => view! { <NothingToShow blank /> }.into_any(),

        None => view! {
            <Head />
            <Standing />
            <Changing />
            <Kamp />
            <StartOfAPrint />
        }
        .into_any(),
    };

    view! {
        <a class="link back" href=Route::path_to(Page::Machine)>
            {format!("← {}", Page::Machine.title())}
        </a>
        <h1>{SetupHead::TITLE}</h1>
        <div class="setup">{inside}</div>
    }
}

#[component]
fn NothingToShow(blank: SetupBlank) -> impl IntoView {
    let link = expect_link();

    view! {
        <Empty icon=Icon::Machine title=blank.title words=blank.words>
            {blank
                .can_try_again
                .then(|| {
                    view! { <Button label="Try again" on_press=move |()| link.read_setup_again() /> }
                })}
        </Empty>
    }
}

#[component]
fn Standing() -> impl IntoView {
    let link = expect_link();
    let rows = follow_the_setup(link, SetupRow::all);
    let notes = follow_the_setup(link, |session| session.setup().notes().to_vec());

    let list = move || {
        rows.get()
            .into_iter()
            .map(|row| {
                view! {
                    <li>
                        <span class="setup-name">{row.name}</span>
                        <span class="state" data-tone=toned(row.tone)>
                            {row.state}
                        </span>
                        <span class="setup-about">{row.words}</span>
                    </li>
                }
            })
            .collect_view()
    };
    let noted = move || {
        notes
            .get()
            .into_iter()
            .map(|note| view! { <p>{note}</p> })
            .collect_view()
    };

    view! {
        <Card title=SetupRow::TITLE>
            <ul class="setup-rows">{list}</ul>
            {noted}
        </Card>
    }
}

#[component]
fn Kamp() -> impl IntoView {
    let rows = follow_the_setup(expect_link(), KampRow::all);

    move || {
        let rows = rows.get();

        (!rows.is_empty()).then(|| {
            let list = rows
                .into_iter()
                .map(|row| {
                    view! {
                        <li>
                            <span class="setup-name">{row.name}</span>
                            <span class="setup-becomes">{row.becomes}</span>
                            <span class="setup-about">{row.words}</span>
                        </li>
                    }
                })
                .collect_view();

            view! {
                <Card title=KampRow::TITLE>
                    <ul class="setup-rows">{list}</ul>
                </Card>
            }
        })
    }
}

#[cfg(test)]
mod tests;
