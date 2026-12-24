use leptos::prelude::*;
use tiller_client::{LogRow, Logs, MachineDeed, Topic};

use crate::{
    browser::seconds_east,
    controls::ActionButton,
    link::{Feed, expect_link},
    pages::files::Fetch,
    parts::{button::IconButton, card::Card, icon::Icon},
    routes::Route,
};

#[component]
pub fn LogsCard() -> impl IntoView {
    let link = expect_link();
    let fetch = Fetch::new();
    let logs = link.follow(Feed::Topic(Topic::Files), |session| {
        Logs::of(session, seconds_east)
    });

    fetch.finish_once_let_in(link);

    let free = Signal::derive(move || logs.read().as_ref().and_then(|logs| logs.free.clone()));
    let rows = move || {
        logs.get().map(|logs| {
            let rows = logs
                .rows
                .into_iter()
                .map(|row| view! { <Log row fetch /> })
                .collect_view();
            let older = logs.older.zip(Logs::folder()).map(|(older, folder)| {
                view! {
                    <a class="link" href=Route::path_to_folder(&folder)>
                        {older}
                    </a>
                }
            });

            view! {
                {logs.blank.map(|blank| view! { <p class="quiet">{blank}</p> })}
                <ul class="machine-rows">{rows}</ul>
                {older}
            }
        })
    };

    view! {
        <Show when=move || logs.read().is_some()>
            <Card title=Logs::TITLE tools=move || view! { <span class="card-note">{free}</span> }>
                {rows}
                <div class="cluster">
                    <ActionButton action=MachineDeed::RollKlippersLogOver.action() />
                </div>
            </Card>
        </Show>
    }
}

#[component]
fn Log(row: LogRow, fetch: Fetch) -> impl IntoView {
    let link = expect_link();
    let LogRow {
        path,
        name,
        size,
        changed,
    } = row;

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{name.clone()}</span>
                <span class="row-words">{changed}</span>
            </span>
            <span class="number">{size}</span>
            <span class="machine-row-deeds">
                <IconButton
                    label=format!("Download {name}")
                    icon=Icon::Download
                    on_press=move |()| fetch.start(&path, link)
                />
            </span>
        </li>
    }
}
