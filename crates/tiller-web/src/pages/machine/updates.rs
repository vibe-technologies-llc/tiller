mod row;
mod run;

use leptos::prelude::*;
use tiller_client::{Session, ShownRun, Topic, UpdateRow, UpdatesBlank, UpdatesHead};

use self::row::Program;
#[cfg(debug_assertions)]
pub use self::row::UpdateLine;
pub use self::run::RunShown;
use crate::{
    browser::seconds_east,
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Button, card::Card, say_once::SayOnce, toned},
};

#[component]
pub fn UpdatesCard() -> impl IntoView {
    let link = expect_link();

    let is_served = link.follow(Feed::Printer, Session::serves_updates);
    let blank = link.follow(Feed::Printer, UpdatesBlank::of);
    let run = follow_the_run(link);

    view! {
        <Show when=move || is_served.get()>
            <Card title=UpdatesHead::TITLE>
                <RunShown run />
                {move || match blank.get() {
                    Some(blank) => view! { <NothingToShow blank /> }.into_any(),
                    None => view! { <Programs /> }.into_any(),
                }}
            </Card>
        </Show>
    }
}

fn follow_the_run(link: Link) -> Memo<Option<ShownRun>> {
    let state = link.follow(Feed::Printer, ShownRun::of);
    let steps = link.follow(Feed::Topic(Topic::UpdateSteps), ShownRun::of);

    Memo::new(move |_| {
        let _either_wakes_this = (state.read(), steps.read());

        link.read(ShownRun::of)
    })
}

#[component]
fn NothingToShow(blank: UpdatesBlank) -> impl IntoView {
    let link = expect_link();

    let try_again = blank.can_try_again.then(|| {
        view! {
            <div class="cluster">
                <Button label="Try again" on_press=move |()| link.read_updates_again() />
            </div>
        }
    });

    view! {
        <p>{blank.title}</p>
        <p class="quiet">{blank.words}</p>
        {try_again}
    }
}

#[component]
fn Programs() -> impl IntoView {
    let link = expect_link();

    let head = link.follow(Feed::Printer, UpdatesHead::of);
    let refused = link.follow(Feed::Printer, UpdatesHead::shared_refusal);
    let rows = link.follow(Feed::Printer, |session| {
        UpdateRow::all(session, seconds_east)
    });
    let names = Memo::new(move |_| {
        rows.read()
            .iter()
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    });

    let told = move || {
        head.get().map(|head| {
            view! {
                <p class="state" data-tone=toned(head.tone)>
                    {head.headline}
                </p>
                <p class="quiet">{head.words}</p>
            }
        })
    };
    let deeds = Memo::new(move |_| head.get().map_or_default(|head| head.deeds));

    view! {
        <div>{told}</div>
        <SayOnce reason=refused>
            <div class="cluster">
                {move || {
                    deeds
                        .get()
                        .into_iter()
                        .map(|deed| view! { <ActionButton label=deed.label action=deed.action /> })
                        .collect_view()
                }}
            </div>
            <ul class="machine-rows updates">
                <For each=move || names.get() key=Clone::clone let(name)>
                    <Program name rows />
                </For>
            </ul>
        </SayOnce>
    }
}

#[cfg(test)]
mod tests;
