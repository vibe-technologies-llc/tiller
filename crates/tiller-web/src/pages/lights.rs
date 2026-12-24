mod card;
mod desk;
mod drawing;
mod setting;

use leptos::prelude::*;
use tiller_client::{
    LightsBlank, LightsDesk, LightsSubject, Page, SceneRow, ShownLights, StageRow,
};

use self::{card::StripControls, desk::Desk};
#[cfg(debug_assertions)]
pub use self::{drawing::StripDrawing, setting::LightsLine};
use crate::{
    browser::on_closing,
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    pane::Pane,
    parts::{
        button::{Button, Look},
        card::Card,
        empty::Empty,
        glow::Glow,
        icon::Icon,
    },
};

type Seen = Memo<Option<ShownLights>>;

pub fn follow_the_lights(link: Link) -> Seen {
    link.follow(Feed::Lights, ShownLights::of)
}

pub fn follow_the_desk(link: Link) -> Memo<Option<LightsDesk>> {
    link.follow(Feed::Lights, LightsDesk::of)
}

pub fn open(link: Link, subject: &LightsSubject) {
    link.open_the_lights(subject);
    show_from_the_top();
}

pub fn show_from_the_top() {
    if let Some(pane) = use_context::<Pane>() {
        pane.take_the_focus();
    }
}

#[component]
pub fn Lights() -> impl IntoView {
    let link = expect_link();
    let blank = link.follow(Feed::Lights, LightsBlank::of);
    let desk = follow_the_desk(link);
    let is_editing = Memo::new(move |_| desk.read().is_some());

    link.read_lights();
    on_cleanup(move || link.leave_the_lights());
    on_closing(move || link.leave_the_lights());

    let inside = move || match (blank.get(), is_editing.get()) {
        (Some(blank), _) => view! { <NothingToShow blank /> }.into_any(),
        (None, true) => view! { <Desk desk /> }.into_any(),
        (None, false) => view! { <Everything /> }.into_any(),
    };

    view! { <div class="lights">{inside}</div> }
}

#[component]
fn NothingToShow(blank: LightsBlank) -> impl IntoView {
    let link = expect_link();

    view! {
        <h1>{Page::Lights.title()}</h1>
        <Empty icon=Icon::Lights title=blank.title words=blank.words>
            {blank.can_try_again.then(|| view! {
                <Button
                    label=LightsBlank::TRY_AGAIN
                    on_press=move |()| link.read_lights_again()
                />
            })}
        </Empty>
    }
}

#[component]
fn Everything() -> impl IntoView {
    let seen = follow_the_lights(expect_link());
    let strips = move || {
        seen.with(|seen| {
            seen.as_ref().map_or_default(|seen| {
                seen.strips
                    .iter()
                    .map(|strip| strip.strip.clone())
                    .collect::<Vec<_>>()
            })
        })
    };

    view! {
        <h1>{Page::Lights.title()}</h1>
        <p class="quiet">
            {move || seen.with(|seen| seen.as_ref().map(|seen| seen.now.clone()))}
        </p>
        <For each=strips key=Clone::clone let(strip)>
            <StripControls seen strip />
        </For>
        <p class="quiet">{ShownLights::LASTS}</p>
        <div class="lights-more">
            <Scenes seen />
            <Stages seen />
        </div>
    }
}

#[component]
fn Scenes(seen: Seen) -> impl IntoView {
    let link = expect_link();
    let refused = Memo::new(move |_| seen.read().as_ref()?.new_scene_refused.clone());
    let scenes = Memo::new(move |_| {
        seen.with(|seen| seen.as_ref().map_or_default(|seen| seen.scenes.clone()))
    });

    view! {
        <Card title=ShownLights::SCENES>
            <Show when=move || scenes.read().is_empty()>
                <p class="quiet">{ShownLights::NO_SCENES}</p>
            </Show>
            <Show when=move || !scenes.read().is_empty()>
                <ul class="lights-list">
                    <For each=move || scenes.get() key=|scene| format!("{scene:?}") let(scene)>
                        <SceneLine scene />
                    </For>
                </ul>
            </Show>
            <div class="cluster">
                <Button
                    label=ShownLights::NEW_SCENE
                    refused
                    on_press=move |()| open(link, &LightsSubject::Scene(None))
                />
            </div>
        </Card>
    }
}

#[component]
fn SceneLine(scene: SceneRow) -> impl IntoView {
    let link = expect_link();
    let glow = scene.glow;
    let subject = scene.change;
    let [shown, changed, deleted] = [ShownLights::SHOW, ShownLights::CHANGE, ShownLights::DELETE]
        .map(|does| format!("{does} {}", scene.name));

    view! {
        <li class="lights-row">
            <Glow glow=Signal::stored(glow) />
            <span class="lights-row-words">
                <span>{scene.name}</span>
                <span class="quiet">{scene.about}</span>
            </span>
            <span class="cluster">
                <ActionButton action=scene.apply label=Signal::stored(ShownLights::SHOW.to_owned()) spoken=shown />
                <Button
                    label=ShownLights::CHANGE
                    spoken=changed
                    look=Look::Bare
                    on_press=move |()| open(link, &subject)
                />
                <ActionButton action=scene.delete spoken=deleted look=Look::Bare />
            </span>
        </li>
    }
}

#[component]
fn Stages(seen: Seen) -> impl IntoView {
    let link = expect_link();
    let stages = Memo::new(move |_| {
        seen.with(|seen| seen.as_ref().map_or_default(|seen| seen.stages.clone()))
    });

    view! {
        <Card title=ShownLights::STAGES>
            <ul class="lights-list">
                <For each=move || stages.get() key=|stage| format!("{stage:?}") let(stage)>
                    <StageLine stage />
                </For>
            </ul>
            <p class="quiet">
                {move || seen.with(|seen| seen.as_ref().map(|seen| seen.goes_out.clone()))}
            </p>
            <div class="cluster">
                <Button
                    label=ShownLights::CHANGE
                    spoken=format!("{}: {}", ShownLights::STAGES, ShownLights::CHANGE)
                    on_press=move |()| open(link, &LightsSubject::Stages)
                />
            </div>
        </Card>
    }
}

#[component]
fn StageLine(stage: StageRow) -> impl IntoView {
    view! {
        <li class="lights-row">
            <Glow glow=Signal::stored(stage.glow) />
            <span class="lights-row-words">
                <span>{stage.title}</span>
                <span class="quiet">{stage.shows}</span>
            </span>
        </li>
    }
}

#[cfg(test)]
mod tests;
