use leptos::prelude::*;
use tiller_client::{
    Action, Channel, DashboardCard, Lamp, LightsDeed, Page, QuickLights, QuickStrip, SceneRow,
    ShownLight, ShownLights, Tint,
};

use super::OldTag;
use crate::{
    controls::{ActionButton, Controls},
    link::{Feed, Link, Sent, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        choice::Choice,
        glow::Glow,
        number_field::NumberField,
        say_once::SayOnce,
        slider::Slider,
        switch::HeldSwitch,
    },
    routes::Route,
};

#[component]
pub fn LightsCard() -> impl IntoView {
    let link = expect_link();
    let lamps = link.follow(Feed::Printer, Lamp::all);
    let shared = follow_the_lights_refusal(link);
    let is_old = link.is_old();
    let quick = follow_the_quick_lights(link);
    let has_strips = Memo::new(move |_| quick.read().is_some());

    let has_any = Memo::new(move |_| !lamps.read().is_empty() || has_strips.get());

    view! {
        <Show when=move || has_any.get()>
            <Card title=DashboardCard::Lights.title() tools=move || view! { <OldTag is_old /> }>
                <SayOnce reason=shared>
                    <For each=move || lamps.get() key=|lamp| format!("{lamp:?}") let(lamp)>
                        <LampControls lamp />
                    </For>
                </SayOnce>
                <Show when=move || has_strips.get()>
                    <QuickStrips quick />
                </Show>
            </Card>
        </Show>
    }
}

pub fn follow_the_quick_lights(link: Link) -> Memo<Option<QuickLights>> {
    link.follow(Feed::Lights, QuickLights::of)
}

#[component]
fn QuickStrips(quick: Memo<Option<QuickLights>>) -> impl IntoView {
    let strips = move || quick.with(|quick| Some(quick.as_ref()?.strips.clone()));
    let scenes = Memo::new(move |_| {
        quick.with(|quick| quick.as_ref().map_or_default(|quick| quick.scenes.clone()))
    });

    view! {
        <div class="quick-lights">
            <div class="quick-lights-head">
                <h3>{QuickLights::TITLE}</h3>
                <a class="link" href=Route::path_to(Page::Lights)>
                    {QuickLights::PAGE}
                </a>
            </div>
            <For
                each=move || strips().unwrap_or_default()
                key=|strip| strip.strip.clone()
                let(strip)
            >
                <QuickLine quick strip />
            </For>
            <Show when=move || !scenes.read().is_empty()>
                <div class="tints" role="group" aria-label=ShownLights::SCENES>
                    <For each=move || scenes.get() key=|scene| format!("{scene:?}") let(scene)>
                        <SceneButton scene />
                    </For>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn QuickLine(quick: Memo<Option<QuickLights>>, strip: QuickStrip) -> impl IntoView {
    let link = expect_link();
    let id = strip.strip.clone();
    let now = Memo::new(move |_| {
        quick.with(|quick| {
            quick
                .as_ref()
                .and_then(|quick| quick.strips.iter().find(|now| now.strip == id))
                .cloned()
                .unwrap_or_else(|| strip.clone())
        })
    });

    view! {
        <div class="quick-strip">
            <HeldSwitch
                label=move || now.read().name.clone()
                is_on=move || now.read().is_used
                refused=Signal::derive(move || now.read().turn_refused.clone())
                on_turn=move |is_on| link.press(&now.read_untracked().turned(is_on))
            />
            {move || {
                now.read().follow.clone().map(|follow| {
                    let spoken = format!("{}: {}", now.read().name, LightsDeed::FOLLOW);

                    view! { <ActionButton action=follow spoken look=Look::Bare /> }
                })
            }}
        </div>
    }
}

#[component]
fn SceneButton(scene: SceneRow) -> impl IntoView {
    let controls = expect_context::<Controls>();
    let sent = RwSignal::new(None);
    let apply = scene.apply;

    view! {
        <Button
            label=scene.name
            glow=scene.glow
            on_press=move |()| controls.press(&apply, sent)
        />
    }
}

pub fn follow_the_lights_refusal(link: Link) -> Memo<Option<String>> {
    link.follow(Feed::Printer, Lamp::shared_refusal)
}

pub fn follow_the_light(
    link: Link,
    object: String,
    led: Signal<Option<usize>>,
) -> Memo<ShownLight> {
    link.follow(Feed::Object(object.clone()), move |session| {
        ShownLight::of(session, &object, led.get())
    })
}

#[derive(Clone, Copy)]
pub struct LampHandle {
    link: Link,
    lamp: StoredValue<Lamp>,
    part: RwSignal<usize>,
    number: RwSignal<f64>,
}

impl LampHandle {
    pub fn new(link: Link, lamp: Lamp) -> Self {
        Self {
            link,
            lamp: StoredValue::new(lamp),
            part: RwSignal::new(0),
            number: RwSignal::new(1.0),
        }
    }

    pub fn turn(self, is_on: bool) -> Option<Sent> {
        let action = self.look(|lamp, session| lamp.switched(session, is_on));

        self.link.press(&action)
    }

    pub fn dim(self, percent: f64) -> Option<Sent> {
        let led = self.led().get_untracked();
        let action = self.look(|lamp, session| lamp.dimmed_to(session, led, percent));

        self.link.press(&action)
    }

    fn mix(self, channel: Channel, percent: f64) -> Option<Sent> {
        let led = self.led().get_untracked();
        let action = self.look(|lamp, session| lamp.with(session, led, channel, percent));

        self.link.press(&action)
    }

    fn tint(self, tint: Tint) -> Option<Sent> {
        let led = self.led().get_untracked();
        let action = self.look(|lamp, session| lamp.tinted(session, led, tint));

        self.link.press(&action)
    }

    fn led(self) -> Signal<Option<usize>> {
        Signal::derive(move || {
            let number = self.number.get();

            (self.part.get() == 1).then(|| self.lamp.with_value(|lamp| lamp.led_numbered(number)))
        })
    }

    fn look(self, action: impl FnOnce(&Lamp, &tiller_client::Session) -> Action) -> Action {
        self.lamp
            .with_value(|lamp| self.link.read(|session| action(lamp, session)))
    }
}

#[component]
fn LampControls(lamp: Lamp) -> impl IntoView {
    let link = expect_link();
    let handle = LampHandle::new(link, lamp.clone());

    let shown = follow_the_light(link, lamp.object.clone(), handle.led());
    let whole = follow_the_light(link, lamp.object.clone(), Signal::stored(None));
    let is_open = RwSignal::new(false);

    let asked = lamp.clone();
    let refused = link.follow(Feed::Printer, move |session| asked.refusal(session));

    let turn_over = move |()| {
        is_open.update(|is_open| *is_open = !*is_open);
        handle.part.set(0);
    };

    view! {
        <div class="lamp" role="group" aria-label=lamp.name.clone()>
            <div class="lamp-head">
                <Glow glow=move || whole.read().glow />
                <HeldSwitch
                    label=lamp.name.clone()
                    is_on=move || whole.read().is_on
                    refused
                    on_turn=move |is_on| handle.turn(is_on)
                />
            </div>
            <Slider
                label=move || Lamp::brightness_label(handle.led().get())
                value=move || shown.read().brightness
                scale=Lamp::SCALE
                unit=Lamp::UNIT
                refused
                on_release=move |percent| handle.dim(percent)
            />
            {lamp
                .has_more_to_set()
                .then(|| {
                    view! {
                        <div class="fold">
                            <Button
                                label=lamp.more()
                                spoken=format!("{} of {}", lamp.more(), lamp.name)
                                look=Look::Bare
                                expanded=move || Some(is_open.get())
                                on_press=turn_over
                            />
                        </div>
                    }
                })} <Show when=move || is_open.get()>
                <LampColours handle shown refused />
            </Show>
        </div>
    }
}

#[component]
fn LampColours(
    handle: LampHandle,
    shown: Memo<ShownLight>,
    refused: Memo<Option<String>>,
) -> impl IntoView {
    let lamp = handle.lamp.get_value();
    let led = handle.led();
    let has_many = lamp.leds > 1;
    let numbered = lamp.numbered();
    let has_colours = lamp.has_colours();

    let is_uneven = Memo::new(move |_| led.get().is_none() && !shown.read().is_even);
    let mixing = lamp.clone();
    let channels = Memo::new(move |_| {
        if has_colours {
            mixing.channels(led.get())
        } else {
            Vec::new()
        }
    });
    let tints = Memo::new(move |_| lamp.tints(led.get()));

    let which = has_many.then(|| {
        view! {
            <Choice
                label=Lamp::WHICH
                names=Lamp::PARTS.map(str::to_owned).into()
                chosen=handle.part
                on_choose=move |part| handle.part.set(part)
            />
            <Show when=move || led.get().is_some()>
                <NumberField
                    label=Lamp::ONE
                    value=handle.number
                    scale=numbered
                    on_change=move |number| handle.number.set(number)
                />
            </Show>
        }
    });

    view! {
        <div class="lamp-colours">
            {which}
            {move || is_uneven.get().then(|| view! { <p class="quiet">{Lamp::UNEVEN}</p> })}
            <Show when=move || !tints.read().is_empty()>
                <div class="tints">
                    <For each=move || tints.get() key=|tint| tint.label() let(tint)>
                        <Button
                            label=tint.label()
                            glow=tint.glow()
                            refused
                            on_press=move |()| {
                                let _the_dot_shows_what_came_of_it = handle.tint(tint);
                            }
                        />
                    </For>
                </div>
            </Show>
            <Show when=move || !channels.read().is_empty()>
                <div class="channels">
                    <For
                        each=move || channels.get()
                        key=|channel| channel.index()
                        let(channel)
                    >
                        <Slider
                            label=channel.label()
                            value=move || shown.read().share_of(channel)
                            scale=Lamp::SCALE
                            unit=Lamp::UNIT
                            refused
                            on_release=move |percent| handle.mix(channel, percent)
                        />
                    </For>
                </div>
            </Show>
        </div>
    }
}
