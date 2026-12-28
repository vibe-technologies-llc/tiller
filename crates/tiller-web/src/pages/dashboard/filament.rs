use leptos::prelude::*;
use tiller_client::FilamentSensor;

use crate::{
    link::{Feed, Sent, expect_link},
    parts::{switch::HeldSwitch, toned},
};

#[component]
pub fn FilamentSensors(sensors: Memo<Vec<FilamentSensor>>) -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let objects = Memo::new(move |_| {
        sensors
            .read()
            .iter()
            .map(|sensor| sensor.object.clone())
            .collect::<Vec<_>>()
    });
    let is_there = Memo::new(move |_| !objects.read().is_empty());

    view! {
        <Show when=move || is_there.get()>
            <ul class="filaments" aria-label=FilamentSensor::TITLE data-old=is_old>
                <For each=move || objects.get() key=Clone::clone let(object)>
                    <Followed object sensors />
                </For>
            </ul>
        </Show>
    }
}

#[component]
fn Followed(object: String, sensors: Memo<Vec<FilamentSensor>>) -> impl IntoView {
    let link = expect_link();
    let sensor = Memo::new(move |_| {
        sensors
            .read()
            .iter()
            .find(|sensor| sensor.object == object)
            .cloned()
    });
    let refused = link.follow(Feed::Printer, move |session| {
        sensor
            .get_untracked()
            .and_then(|sensor| sensor.refusal(session))
    });
    let turn = move |is_on: bool| {
        sensor
            .get_untracked()
            .and_then(|sensor| link.press(&sensor.turned(is_on)))
    };

    view! { <FilamentLine sensor refused on_turn=turn /> }
}

#[component]
pub fn FilamentLine(
    #[prop(into)] sensor: Signal<Option<FilamentSensor>>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_turn: Callback<bool, Option<Sent>>,
) -> impl IntoView {
    let name = Signal::derive(move || {
        sensor
            .read()
            .as_ref()
            .map_or_default(|sensor| sensor.name.clone())
    });
    let is_on = Signal::derive(move || {
        sensor
            .read()
            .as_ref()
            .is_some_and(|sensor| sensor.is_enabled)
    });
    let state = move || {
        sensor.get().map(|sensor| {
            view! {
                <span class="state" data-tone=toned(sensor.tone())>
                    {sensor.words()}
                </span>
            }
        })
    };

    view! {
        <li>
            <HeldSwitch label=name is_on refused on_turn aside=state />
        </li>
    }
}
