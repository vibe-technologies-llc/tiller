use leptos::prelude::*;
use tiller_client::{SetupTick, SetupWork, ShownChange};
use tiller_protocol::calls::macros::SetupStep;

use super::follow_the_setup;
use crate::{
    controls::ActionButton,
    link::{Outcome, Sent, expect_link},
    pane::Pane,
    parts::{button::Look, card::Card, changed_lines::ChangedLines, tick::Tick},
};

#[component]
pub fn Changing() -> impl IntoView {
    let link = expect_link();
    let pane = expect_context::<Pane>();

    let ticks = follow_the_setup(link, SetupTick::all);
    let changes = follow_the_setup(link, ShownChange::all);
    let work = follow_the_setup(link, SetupWork::as_shown);
    let is_behind = follow_the_setup(link, |session| session.setup().is_being_worked_out());

    let steps = Memo::new(move |_| {
        ticks.with(|ticks| {
            ticks
                .iter()
                .map(|tick| tick.step.clone())
                .collect::<Vec<_>>()
        })
    });
    let paths = Memo::new(move |_| {
        changes.with(|changes| {
            changes
                .iter()
                .map(|change| change.path.clone())
                .collect::<Vec<_>>()
        })
    });
    let has_ticks = Memo::new(move |_| !steps.read().is_empty());

    let sent = RwSignal::new(None::<Sent>);
    let outcome = link.outcome(sent.into());

    Effect::new(move |_| {
        if matches!(outcome.get(), Outcome::Done | Outcome::Refused) {
            pane.scroll_to(0);
            pane.take_the_focus();
        }
    });

    view! {
        <Card title=SetupTick::TITLE>
            <Show when=move || has_ticks.get() fallback=|| view! { <p>{SetupTick::NOTHING}</p> }>
                <ul class="ticks">
                    <For each=move || steps.get() key=SetupStep::clone let:step>
                        <li>
                            <Step step ticks />
                        </li>
                    </For>
                </ul>
                <div class="setup-changes" aria-busy=move || is_behind.get().to_string()>
                    <For each=move || paths.get() key=String::clone let:path>
                        <Change path changes />
                    </For>
                    <Show when=move || paths.read().is_empty()>
                        <p class="quiet">{ShownChange::NOTHING}</p>
                    </Show>
                </div>
                <div class="cluster">
                    <ActionButton action=work look=Look::Primary sent />
                </div>
            </Show>
        </Card>
    }
}

#[component]
fn Step(step: SetupStep, ticks: Memo<Vec<SetupTick>>) -> impl IntoView {
    let link = expect_link();
    let step = StoredValue::new(step);
    let tick = Memo::new(move |last: Option<&Option<SetupTick>>| {
        ticks
            .with(|ticks| {
                step.with_value(|step| ticks.iter().find(|tick| tick.step == *step).cloned())
            })
            .or_else(|| last.cloned().flatten())
    });

    let read = move |look: fn(&SetupTick) -> Option<String>| {
        Memo::new(move |_| tick.with(|tick| tick.as_ref().and_then(look)))
    };
    let label = read(|tick| Some(tick.words.clone()));

    view! {
        <Tick
            label=move || label.get().unwrap_or_default()
            is_on=move || tick.with(|tick| tick.as_ref().is_some_and(|tick| tick.is_on))
            note=read(|tick| tick.note.clone())
            refused=read(|tick| tick.refused.clone())
            on_tick=move |is_on| step.with_value(|step| link.tick_a_step(step, is_on))
        />
    }
}

#[component]
fn Change(path: String, changes: Memo<Vec<ShownChange>>) -> impl IntoView {
    let label = ShownChange::label_of(&path);
    let name = path.clone();
    let change = Memo::new(move |last: Option<&Option<ShownChange>>| {
        changes
            .with(|changes| changes.iter().find(|change| change.path == path).cloned())
            .or_else(|| last.cloned().flatten())
    });

    let summary = move || {
        change.with(|change| {
            change
                .as_ref()
                .map_or_default(|change| change.summary.clone())
        })
    };
    let lines = Memo::new(move |_| {
        change.with(|change| change.as_ref().map(|change| change.lines.clone()))
    });

    view! {
        <section class="setup-change">
            <header>
                <h3>{name}</h3>
                <span class="quiet">{summary}</span>
            </header>
            <ChangedLines label lines=move || lines.get().unwrap_or_else(|| [].into()) />
        </section>
    }
}
