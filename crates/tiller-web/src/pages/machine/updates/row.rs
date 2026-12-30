use leptos::prelude::*;
use tiller_client::{CommitRow, UpdateRow, UpdatesHead};

use crate::{
    controls::ActionButton,
    parts::{
        button::{Button, Look},
        toned,
    },
};

#[component]
pub fn Program(name: String, rows: Memo<Vec<UpdateRow>>) -> impl IntoView {
    let row = Memo::new(move |last: Option<&Option<UpdateRow>>| {
        rows.read()
            .iter()
            .find(|row| row.name == name)
            .cloned()
            .or_else(|| last.cloned().flatten())
    });

    move || {
        row.read()
            .is_some()
            .then(|| view! { <UpdateLine row=Signal::derive(move || row.get().unwrap()) /> })
    }
}

#[component]
pub fn UpdateLine(
    #[prop(into)] row: Signal<UpdateRow>,
    #[prop(optional)] is_open: bool,
) -> impl IntoView {
    let is_open = RwSignal::new(is_open);

    let first = Memo::new(move |_| row.read().first.clone());
    let spoken = Memo::new(move |_| Some(first.read().action.label()));
    let has_details = Memo::new(move |_| row.read().has_details());

    let state = move || {
        let row = row.read();

        view! {
            <span class="state" data-tone=toned(row.tone)>
                {row.headline.clone()}
            </span>
        }
    };

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{move || row.read().title.clone()}</span>
                <span class="row-words">{move || row.read().versions.clone()}</span>
            </span>
            {state}
            <span class="machine-row-deeds">
                <ActionButton
                    label=Signal::derive(move || first.read().label.clone())
                    spoken
                    action=Signal::derive(move || first.read().action.clone())
                />
                <span class="update-details-slot">
                    <Show when=move || has_details.get()>
                        <Button
                            label=UpdatesHead::DETAILS
                            spoken=Signal::derive(move || Some(row.read().label_of_its_details()))
                            look=Look::Bare
                            expanded=move || Some(is_open.get())
                            on_press=move |()| is_open.update(|is_open| *is_open = !*is_open)
                        />
                    </Show>
                </span>
            </span>
            <Show when=move || is_open.get() && has_details.get()>
                <Details row />
            </Show>
        </li>
    }
}

#[component]
fn Details(row: Signal<UpdateRow>) -> impl IntoView {
    let told = Memo::new(move |_| {
        let row = row.read();

        (
            row.words.clone(),
            row.packages.clone(),
            row.commits.clone(),
            row.more.clone(),
        )
    });
    let others = Memo::new(move |_| row.read().others.clone());

    let shown = move || {
        let (words, packages, commits, more) = told.get();

        let words = words
            .into_iter()
            .map(|words| view! { <p>{words}</p> })
            .collect_view();
        let commits = (!commits.is_empty()).then(|| view! { <Commits commits /> });

        view! {
            {words}
            {packages.map(|packages| view! { <p class="quiet">{packages}</p> })}
            {commits}
            {more.map(|more| view! { <p class="quiet">{more}</p> })}
        }
    };
    let deeds = move || {
        others
            .get()
            .into_iter()
            .map(|deed| {
                view! {
                    <ActionButton
                        label=deed.label
                        spoken=Some(deed.action.label())
                        action=deed.action
                    />
                }
            })
            .collect_view()
    };

    view! {
        <div class="update-details">
            {shown} <div class="cluster">{deeds}</div>
        </div>
    }
}

#[component]
fn Commits(commits: Vec<CommitRow>) -> impl IntoView {
    let rows = commits
        .into_iter()
        .map(|commit| {
            view! {
                <li>
                    <span class="update-commit-sign">{commit.sign}</span>
                    <span class="update-commit">
                        <span>{commit.subject}</span>
                        <span class="row-words">{commit.about}</span>
                    </span>
                    {commit.tag.map(|tag| view! { <span class="update-tag">{tag}</span> })}
                </li>
            }
        })
        .collect_view();

    view! { <ul class="update-commits">{rows}</ul> }
}
