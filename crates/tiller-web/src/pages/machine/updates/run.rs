use leptos::prelude::*;
use tiller_client::ShownRun;

use crate::parts::toned;

#[component]
pub fn RunShown(#[prop(into)] run: Signal<Option<ShownRun>>) -> impl IntoView {
    let is_there = Memo::new(move |_| run.read().is_some());
    let head = Memo::new(move |_| {
        run.read()
            .as_ref()
            .map(|run| (run.headline.clone(), run.tone, run.words.clone()))
    });
    let is_under_way = Memo::new(move |_| run.read().as_ref().is_some_and(|run| run.is_under_way));

    let told = move || {
        head.get().map(|(headline, tone, words)| {
            view! {
                <p class="state" data-tone=toned(tone)>
                    {headline}
                </p>
                {(!words.is_empty()).then(|| view! { <p>{words}</p> })}
            }
        })
    };
    let steps = move || {
        run.get().filter(|run| !run.lines.is_empty()).map(|run| {
            let lines = run
                .lines
                .into_iter()
                .map(|line| view! { <li>{line}</li> })
                .collect_view();

            view! {
                {run.earlier.map(|earlier| view! { <p class="quiet">{earlier}</p> })}
                <ol class="update-steps" aria-label=ShownRun::STEPS>
                    {lines}
                </ol>
            }
        })
    };

    view! {
        <div
            class="update-run"
            hidden=move || !is_there.get()
            aria-busy=move || is_under_way.get().then_some("true")
        >
            <div class="update-said" role="status">
                {told}
            </div>
            {steps}
        </div>
    }
}
