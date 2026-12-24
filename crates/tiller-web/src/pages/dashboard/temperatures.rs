use leptos::prelude::*;
use tiller_client::{
    Blank, DashboardCard, Preset, PresetRow, SensorRow, ShownTemperature, Thermal, Topic,
};

use super::{OldTag, chart::TemperatureChart, sensors::SensorList};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, card::Card, empty::Empty, icon::Icon, target_field::TargetField},
};

#[component]
pub fn TemperaturesCard() -> impl IntoView {
    let link = expect_link();
    let thermals = link.follow(Feed::Printer, Thermal::all);
    let blank = link.follow(Feed::Printer, Blank::without_temperatures);
    let is_old = link.is_old();
    let sensors = follow_the_sensors(link);

    let has_any = Memo::new(move |_| !thermals.read().is_empty() || !sensors.read().is_empty());

    let inside = move || {
        if !has_any.get() {
            return view! {
                <Empty
                    icon=Icon::Waiting
                    title=move || blank.get().title.to_owned()
                    words=move || blank.get().words.to_owned()
                />
            }
            .into_any();
        }

        view! {
            <TemperatureChart />
            <PresetButtons />
            <ul class="thermals" aria-label="Heaters and sensors" data-old=is_old>
                <For
                    each=move || thermals.get()
                    key=|thermal| format!("{thermal:?}")
                    let(thermal)
                >
                    <ThermalRow thermal />
                </For>
            </ul>
            <SensorList rows=sensors />
        }
        .into_any()
    };

    view! {
        <Card title=DashboardCard::Temperatures.title() tools=move || view! { <OldTag is_old /> }>
            {inside}
        </Card>
    }
}

pub fn follow_the_sensors(link: Link) -> Memo<Vec<SensorRow>> {
    link.follow(Feed::Topic(Topic::Sensors), SensorRow::all)
}

pub fn follow_the_temperature(link: Link, object: String) -> Memo<ShownTemperature> {
    link.follow(Feed::Object(object.clone()), move |session| {
        ShownTemperature::of(session, &object)
    })
}

pub fn colour_of(line: usize) -> String {
    format!("--line:var(--line-{line})")
}

#[component]
fn PresetButtons() -> impl IntoView {
    let presets = follow_the_presets(expect_link());
    let is_there = Memo::new(move |_| !presets.read().is_empty());

    view! {
        <Show when=move || is_there.get()>
            <div class="cluster" role="group" aria-label=Preset::TITLE>
                <For each=move || presets.get() key=|preset| format!("{preset:?}") let(preset)>
                    <ActionButton action=preset.press label=preset.name spoken=Some(preset.spoken) />
                </For>
            </div>
        </Show>
    }
}

pub fn follow_the_presets(link: Link) -> Memo<Vec<PresetRow>> {
    link.follow(Feed::Printer, PresetRow::all)
}

#[component]
fn ThermalRow(thermal: Thermal) -> impl IntoView {
    let shown = follow_the_temperature(expect_link(), thermal.object.clone());
    let temperature = Memo::new(move |_| shown.read().temperature.clone());
    let power = Memo::new(move |_| shown.read().power.clone());
    let is_on = Memo::new(move |_| shown.read().is_on);
    let is_settable = thermal.scale.is_some();

    view! {
        <li class="thermal" data-on=is_on data-settable=is_settable>
            <span class="swatch" style=thermal.line.map(colour_of)></span>
            <span class="thermal-name" title=thermal.name.clone()>
                {thermal.name.clone()}
            </span>
            <span class="thermal-now number">{temperature}</span>
            <span class="thermal-power number">{power}</span>
            <TargetControls thermal shown is_on />
        </li>
    }
}

#[component]
fn TargetControls(
    thermal: Thermal,
    shown: Memo<ShownTemperature>,
    is_on: Memo<bool>,
) -> impl IntoView {
    let link = expect_link();
    let scale = thermal.scale?;
    let name = thermal.name.clone();
    let off = thermal.set_to(0.0);

    let asked = off.clone();
    let refused = link.follow(Feed::Printer, move |session| {
        session.offer(&asked).reason().map(ToString::to_string)
    });
    let look = move || {
        if is_on.get() { Look::Plain } else { Look::Bare }
    };

    Some(view! {
        <TargetField
            name=name.clone()
            reported=move || shown.read().target
            scale
            refused
            on_enter=move |celsius| link.press(&thermal.set_to(celsius))
        />
        <ActionButton
            action=off
            label=Signal::stored("Off".to_owned())
            spoken=format!("Turn {name} off")
            look=Signal::derive(look)
        />
    })
}
