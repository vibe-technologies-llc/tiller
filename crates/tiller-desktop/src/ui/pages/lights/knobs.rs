use std::{collections::HashMap, rc::Rc};

use gpui::{AnyElement, App, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::{ColourKnob, LightsEdit, LightsKey, LightsKnob, LightsSetting, Scale, Tint};

use super::quiet;
use crate::ui::{
    parts::{
        button::Button,
        choice::Choice,
        glow::Glow,
        labelled::{Labelled, named_above},
        number_field::{NumberField, Settled},
        slider::Slider,
        switch::Switch,
        text_field::{Lettering, TextField, TextFieldEvent},
    },
    skin::Skin,
};

type OnChange = Rc<dyn Fn(LightsEdit, &mut App)>;

pub struct LightsKnobs {
    settings: Vec<LightsSetting>,
    on_change: OnChange,
    texts: HashMap<LightsKey, Entity<TextField>>,
    numbers: HashMap<LightsKey, Entity<NumberField>>,
    sliders: HashMap<LightsKey, Entity<Slider>>,
    channels: HashMap<(LightsKey, usize), Entity<Slider>>,
}

struct Measure {
    value: f64,
    scale: Scale,
    unit: &'static str,
}

impl LightsKnobs {
    pub fn new(on_change: impl Fn(LightsEdit, &mut App) + 'static) -> Self {
        Self {
            settings: Vec::new(),
            on_change: Rc::new(on_change),
            texts: HashMap::new(),
            numbers: HashMap::new(),
            sliders: HashMap::new(),
            channels: HashMap::new(),
        }
    }

    pub fn show(
        &mut self,
        settings: &[LightsSetting],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings == settings {
            return;
        }

        self.settings = settings.to_vec();

        for setting in settings {
            match setting.knob.clone() {
                LightsKnob::Switch(_) | LightsKnob::Choice { .. } => {}

                LightsKnob::Text { text, .. } => {
                    self.fill_a_text(setting.key, setting.label, &text, window, cx);
                }

                LightsKnob::Number { value, scale, unit } => {
                    let measure = Measure { value, scale, unit };

                    self.fill_a_number(setting, &measure, window, cx);
                }

                LightsKnob::Slider { value, scale, unit } => {
                    let measure = Measure { value, scale, unit };

                    self.fill_a_slider(setting, &measure, cx);
                }

                LightsKnob::Colour(knob) => self.fill_a_colour(setting.key, &knob, window, cx),
            }
        }

        cx.notify();
    }

    fn fill_a_text(
        &mut self,
        key: LightsKey,
        label: &'static str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = self.texts.entry(key).or_insert_with(|| {
            let lettering = if label == ColourKnob::HEXADECIMAL {
                Lettering::Code
            } else {
                Lettering::Words
            };
            let field = cx.new(|cx| TextField::new(label, "", window, cx).lettering(lettering));

            cx.subscribe(&field, move |knobs, field, event, cx| {
                if *event == TextFieldEvent::Changed {
                    let text = field.read(cx).text().to_owned();

                    knobs.change(LightsEdit::Write(key, text), cx);
                }
            })
            .detach();
            field
        });

        field.update(cx, |field, cx| field.write(text, text.len(), cx));
    }

    fn fill_a_number(
        &mut self,
        setting: &LightsSetting,
        measure: &Measure,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (key, label) = (setting.key, setting.label);
        let Measure { value, scale, unit } = *measure;

        let field = self.numbers.entry(key).or_insert_with(|| {
            let field = cx.new(|cx| NumberField::new(label, value, scale, unit, window, cx));

            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            cx.subscribe(&field, move |knobs, _, Settled(value), cx| {
                knobs.change(LightsEdit::Put(key, *value), cx);
            })
            .detach();
            field
        });

        field.update(cx, |field, cx| field.report(value, scale, cx));
    }

    fn fill_a_slider(
        &mut self,
        setting: &LightsSetting,
        measure: &Measure,
        cx: &mut Context<Self>,
    ) {
        let (key, label) = (setting.key, setting.label);
        let on_change = Rc::clone(&self.on_change);

        let slider = self.sliders.entry(key).or_insert_with(|| {
            a_slider(label, measure, cx, move |value, cx| {
                on_change(LightsEdit::Put(key, value), cx);
            })
        });

        slider.update(cx, |slider, cx| slider.report(measure.value, cx));
    }

    fn fill_a_colour(
        &mut self,
        key: LightsKey,
        knob: &ColourKnob,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fill_a_text(key, ColourKnob::HEXADECIMAL, &knob.typed.text, window, cx);

        for channel in knob.channels() {
            let measure = Measure {
                value: knob.level_of(*channel),
                scale: ColourKnob::SCALE,
                unit: "",
            };
            let knobs = cx.weak_entity();

            let slider = self
                .channels
                .entry((key, channel.index()))
                .or_insert_with(|| {
                    a_slider(channel.label(), &measure, cx, move |level, cx| {
                        let _the_knobs_may_be_gone = knobs.update(cx, |knobs, cx| {
                            if let Some(colour) =
                                knobs.colour(key).map(|now| now.with(*channel, level))
                            {
                                knobs.change(LightsEdit::Paint(key, colour), cx);
                            }
                        });
                    })
                });

            slider.update(cx, |slider, cx| slider.report(measure.value, cx));
        }
    }

    fn colour(&self, key: LightsKey) -> Option<&ColourKnob> {
        self.settings
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| match &setting.knob {
                LightsKnob::Colour(knob) => Some(knob),
                _ => None,
            })
    }

    fn change(&self, edit: LightsEdit, cx: &mut Context<Self>) {
        let on_change = Rc::clone(&self.on_change);

        cx.defer(move |cx| on_change(edit, cx));
    }

    fn knob(&self, setting: &LightsSetting, skin: Skin) -> AnyElement {
        let LightsSetting { key, label, .. } = *setting;
        let on_change = Rc::clone(&self.on_change);

        match &setting.knob {
            LightsKnob::Switch(is_on) => {
                Switch::new(key.slug(), label, *is_on, move |is_on, _, cx| {
                    on_change(LightsEdit::Turn(key, is_on), cx);
                })
                .into_any_element()
            }

            LightsKnob::Choice { options, chosen } => {
                let choice = Choice::new(
                    key.slug(),
                    label,
                    options.clone(),
                    *chosen,
                    move |at, _, cx| on_change(LightsEdit::Choose(key, at), cx),
                )
                .in_a_grid();

                named_above(label, choice, skin)
            }

            LightsKnob::Text { problem, .. } => self.text(key, label, problem.clone()),
            LightsKnob::Number { .. } => shown(self.numbers.get(&key)),
            LightsKnob::Slider { .. } => shown(self.sliders.get(&key)),
            LightsKnob::Colour(knob) => self.paints(setting, knob, skin),
        }
    }

    fn text(&self, key: LightsKey, label: &'static str, problem: Option<String>) -> AnyElement {
        match self.texts.get(&key) {
            Some(field) => Labelled::new(label, field)
                .problem(problem)
                .into_any_element(),

            None => gpui::Empty.into_any_element(),
        }
    }

    fn paints(&self, setting: &LightsSetting, knob: &ColourKnob, skin: Skin) -> AnyElement {
        let key = setting.key;

        let tints = Tint::ALL.map(|tint| {
            let on_change = Rc::clone(&self.on_change);
            let colour = knob.tinted(tint);

            Button::new(format!("{} {}", key.slug(), tint.label()), tint.label())
                .glowing(tint.glow())
                .on_press(move |_, cx| on_change(LightsEdit::Paint(key, colour), cx))
        });
        let channels = knob
            .channels()
            .iter()
            .map(|channel| shown(self.channels.get(&(key, channel.index()))));

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(Glow::new(knob.glow()))
                    .child(setting.label)
                    .child(quiet(knob.in_words(), skin)),
            )
            .child(div().flex().flex_wrap().gap(px(8.0)).children(tints))
            .children(channels)
            .child(self.text(
                key,
                ColourKnob::HEXADECIMAL,
                knob.typed.problem.map(str::to_owned),
            ))
            .into_any_element()
    }
}

fn a_slider(
    label: &'static str,
    measure: &Measure,
    cx: &mut Context<LightsKnobs>,
    on_change: impl Fn(f64, &mut App) + 'static,
) -> Entity<Slider> {
    let on_drag = Rc::new(on_change);
    let on_release = Rc::clone(&on_drag);
    let Measure { value, scale, unit } = *measure;

    let slider = cx.new(|cx| {
        let release = move |value, _: &mut Window, cx: &mut App| {
            on_release(value, cx);
            None
        };

        Slider::new(label, value, scale, unit, release, cx)
            .while_dragged(move |value, _, cx| on_drag(value, cx))
    });

    cx.observe(&slider, |_, _, cx| cx.notify()).detach();
    slider
}

fn shown<Knob: Render>(knob: Option<&Entity<Knob>>) -> AnyElement {
    match knob {
        Some(knob) => knob.clone().into_any_element(),
        None => gpui::Empty.into_any_element(),
    }
}

impl Render for LightsKnobs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(self.settings.iter().map(|setting| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.knob(setting, skin))
                    .children(setting.help.map(|help| quiet(help, skin)))
            }))
    }
}
