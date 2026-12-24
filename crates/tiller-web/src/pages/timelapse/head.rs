use leptos::prelude::*;
use tiller_client::{Action, Fact, ShownSetting, TimelapseChoices, TimelapseHead, Tone};

use super::settings::press;
use crate::{
    controls::{ActionButton, Controls},
    link::{Feed, Sent, expect_link},
    parts::{card::Card, picture::Picture, progress::Progress, switch::Switch, toned},
};

#[component]
pub fn Head() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let sent = RwSignal::new(None::<Sent>);

    let switch = link.follow(Feed::Printer, |session| {
        TimelapseChoices::of(session).map(|choices| choices.switch)
    });
    let head = link.follow(Feed::Printer, TimelapseHead::of);

    let label = move || switch.with(|switch| switch.as_ref().map_or("", |switch| switch.label));
    let is_on = Memo::new(move |_| switch.read().as_ref().is_some_and(ShownSetting::is_on));
    let refused = move || switch.with(|switch| switch.as_ref()?.refused.clone());

    let turn = move |is_on| {
        press(link, controls, sent, |_| {
            Some(switch.read_untracked().as_ref()?.turned(is_on))
        });
    };

    view! {
        <Card title=TimelapseHead::TITLE>
            <Switch label=Signal::derive(move || label().to_owned()) is_on refused on_turn=turn />
            <HeadFace head />
        </Card>
    }
}

#[component]
pub fn HeadFace(#[prop(into)] head: Signal<Option<TimelapseHead>>) -> impl IntoView {
    let read = move |look: fn(&TimelapseHead) -> String| {
        Memo::new(move |_| head.with(|head| head.as_ref().map_or_default(look)))
    };

    let headline = read(|head| head.headline.clone());
    let words = read(|head| head.words.clone());
    let trouble = read(|head| head.trouble.clone().unwrap_or_default());
    let caption = read(|head| head.caption.clone());

    let tone = Memo::new(move |_| {
        toned(head.with(|head| head.as_ref().map_or(Tone::Quiet, |head| head.tone)))
    });
    let picture = Memo::new(move |_| head.with(|head| head.as_ref()?.picture.clone()));
    let facts = Memo::new(move |_| {
        head.with(|head| head.as_ref().map_or_default(|head| head.facts.clone()))
    });
    let deeds = Memo::new(move |_| {
        head.with(|head| {
            head.as_ref().map_or_default(|head| {
                head.deeds
                    .iter()
                    .map(|deed| deed.action.clone())
                    .collect::<Vec<_>>()
            })
        })
    });

    view! {
        <div class="timelapse-says" role="status">
            <p class="queue-headline state" data-tone=tone>
                {headline}
            </p>
            <p>{words}</p>
            <p class="timelapse-trouble">{trouble}</p>
        </div>
        <Making head />
        <figure class="timelapse-picture">
            <Picture path=picture />
            <figcaption>{caption}</figcaption>
        </figure>
        <dl class="facts">{move || facts.get().into_iter().map(shown).collect_view()}</dl>
        <Show when=move || !deeds.read().is_empty()>
            <div class="print-buttons">
                {move || deeds.get().into_iter().map(button).collect_view()}
            </div>
        </Show>
    }
}

#[component]
fn Making(head: Signal<Option<TimelapseHead>>) -> impl IntoView {
    let rendering = Memo::new(move |_| head.with(|head| head.as_ref()?.rendering.clone()));
    let is_shown = Memo::new(move |_| rendering.read().is_some());

    let words = Memo::new(move |_| {
        rendering.with(|rendering| {
            rendering
                .as_ref()
                .map_or_default(|rendering| rendering.words.clone())
        })
    });
    let fraction = Memo::new(move |_| {
        rendering.with(|rendering| {
            rendering
                .as_ref()
                .and_then(|rendering| rendering.fraction)
                .unwrap_or_default()
        })
    });

    view! {
        <Show when=move || is_shown.get()>
            <div class="timelapse-making">
                <Progress label="Making the video" fraction shown=words />
                <span class="number">{words}</span>
            </div>
        </Show>
    }
}

fn shown(fact: Fact) -> impl IntoView {
    view! {
        <div>
            <dt>{fact.label}</dt>
            <dd class="number">{fact.value}</dd>
        </div>
    }
}

fn button(action: Action) -> impl IntoView {
    view! { <ActionButton action /> }
}
