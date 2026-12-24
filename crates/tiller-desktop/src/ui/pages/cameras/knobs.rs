use std::{collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, SharedString, WeakEntity, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, CameraKnob, CameraSetting};

use crate::{
    connection::Answer,
    ui::{
        parts::{
            choice::Choice,
            icon::{Glyph, Icon},
            labelled::{Labelled, named_above},
            menu::{Menu, MenuItem, Trigger},
            number_field::{NumberField, Settled},
            option_list::{ListedOption, OptionList},
            slider::Slider,
            switch::Switch,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const NOTHING_CHOSEN: &str = "Choose one";
const GAP: f32 = 16.0;

type OnChange = Rc<dyn Fn(&Action, &mut App) -> Option<Answer>>;

pub struct Knobs {
    settings: Vec<CameraSetting>,
    on_change: OnChange,
    texts: HashMap<String, TextLine>,
    numbers: HashMap<String, Entity<NumberField>>,
    sliders: HashMap<String, Entity<Slider>>,
    menus: HashMap<String, Entity<Menu>>,
}

struct TextLine {
    field: Entity<TextField>,
    is_typed: bool,
    problem: Option<String>,
}

fn change(
    knobs: &WeakEntity<Knobs>,
    key: &str,
    action: impl FnOnce(&CameraSetting) -> Option<Action>,
    cx: &mut App,
) -> Option<Answer> {
    let (action, on_change) = knobs
        .read_with(cx, |knobs, _| {
            let action = action(knobs.setting(key)?)?;

            Some((action, Rc::clone(&knobs.on_change)))
        })
        .ok()??;

    on_change(&action, cx)
}

impl Knobs {
    pub fn new(on_change: impl Fn(&Action, &mut App) -> Option<Answer> + 'static) -> Self {
        Self {
            settings: Vec::new(),
            on_change: Rc::new(on_change),
            texts: HashMap::new(),
            numbers: HashMap::new(),
            sliders: HashMap::new(),
            menus: HashMap::new(),
        }
    }

    pub fn show(
        &mut self,
        settings: &[CameraSetting],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings == settings {
            return;
        }

        self.settings = settings.to_vec();

        for setting in settings {
            match &setting.knob {
                CameraKnob::Switch(_) | CameraKnob::Choice(_) | CameraKnob::List(_) => {}
                CameraKnob::Text(text) => self.fill_a_text(setting, text, window, cx),
                CameraKnob::Number { .. } => self.fill_a_number(setting, window, cx),
                CameraKnob::Slider { .. } => self.fill_a_slider(setting, cx),
                CameraKnob::Menu(_) => self.fill_a_menu(setting, window, cx),
            }
        }

        cx.notify();
    }

    fn setting(&self, key: &str) -> Option<&CameraSetting> {
        self.settings.iter().find(|setting| setting.key == key)
    }

    fn fill_a_text(
        &mut self,
        setting: &CameraSetting,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = setting.key.clone();

        let line = self.texts.entry(key.clone()).or_insert_with(|| {
            let field = cx.new(|cx| TextField::new(setting.label.clone(), "", window, cx));

            cx.subscribe(&field, move |knobs, _, event, cx| match event {
                TextFieldEvent::Changed => {
                    if let Some(line) = knobs.texts.get_mut(&key) {
                        line.is_typed = true;
                        line.problem = None;
                        cx.notify();
                    }
                }

                TextFieldEvent::Submitted | TextFieldEvent::Left => knobs.enter_a_text(&key, cx),
            })
            .detach();

            TextLine {
                field,
                is_typed: false,
                problem: None,
            }
        });

        if !line.is_typed {
            line.field
                .update(cx, |field, cx| field.set_text(text.to_owned(), cx));
        }
    }

    fn enter_a_text(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(typed) = self
            .setting(key)
            .zip(self.texts.get(key).filter(|line| line.is_typed))
            .map(|(setting, line)| setting.typed(line.field.read(cx).text()))
        else {
            return;
        };

        if let Some(line) = self.texts.get_mut(key) {
            line.is_typed = typed.is_err();
            line.problem = typed.as_ref().err().cloned();
        }

        if let Ok(action) = typed {
            let on_change = Rc::clone(&self.on_change);

            cx.defer(move |cx| {
                let _a_refusal_is_told_elsewhere = on_change(&action, cx);
            });
        }

        cx.notify();
    }

    fn fill_a_number(
        &mut self,
        setting: &CameraSetting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let CameraKnob::Number { value, scale, unit } = setting.knob else {
            return;
        };
        let key = setting.key.clone();

        let field = self.numbers.entry(key.clone()).or_insert_with(|| {
            let label = setting.label.clone();
            let field = cx.new(|cx| NumberField::new(label, value, scale, unit, window, cx));

            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            cx.subscribe(&field, move |_, _, Settled(value), cx| {
                let (knobs, key, value) = (cx.weak_entity(), key.clone(), *value);

                cx.defer(move |cx| {
                    let _a_refusal_is_told_elsewhere =
                        change(&knobs, &key, |setting| setting.at(value), cx);
                });
            })
            .detach();
            field
        });

        field.update(cx, |field, cx| {
            field.report(value, scale, cx);
            field.refuse(setting.refused.clone().map(Into::into), cx);
        });
    }

    fn fill_a_slider(&mut self, setting: &CameraSetting, cx: &mut Context<Self>) {
        let CameraKnob::Slider { value, scale, unit } = setting.knob else {
            return;
        };
        let key = setting.key.clone();

        let slider = self.sliders.entry(key.clone()).or_insert_with(|| {
            let (label, knobs) = (setting.label.clone(), cx.weak_entity());
            let release = move |value, _: &mut Window, cx: &mut App| {
                change(&knobs, &key, |setting| setting.at(value), cx)
            };

            let slider = cx.new(|cx| Slider::new(label, value, scale, unit, release, cx));

            cx.observe(&slider, |_, _, cx| cx.notify()).detach();
            slider
        });

        slider.update(cx, |slider, cx| {
            slider.stretch(scale, cx);
            slider.report(value, cx);
            slider.refuse(setting.refused.clone().map(Into::into), cx);
        });
    }

    fn fill_a_menu(
        &mut self,
        setting: &CameraSetting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = setting.key.clone();
        let knobs = cx.weak_entity();

        let items = setting
            .options()
            .iter()
            .enumerate()
            .map(|(at, option)| {
                let (knobs, key) = (knobs.clone(), key.clone());

                MenuItem::new(option.label.clone(), move |_, cx| {
                    let _a_refusal_is_told_elsewhere =
                        change(&knobs, &key, |setting| setting.choosing(at), cx);
                })
                .current(option.is_chosen)
                .refused(setting.refused.clone().or_else(|| option.refused.clone()))
            })
            .collect();

        let menu = self.menus.entry(key.clone()).or_insert_with(|| {
            let face = move |_: &mut Window, cx: &mut App| {
                let says = knobs
                    .read_with(cx, |knobs, _| knobs.setting(&key).map(chosen_in))
                    .ok()
                    .flatten()
                    .unwrap_or_default();

                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .min_w_0()
                    .child(div().truncate().child(says))
                    .child(Glyph::new(Icon::Down))
                    .into_any_element()
            };
            let label = setting.label.clone();

            cx.new(|cx| Menu::new(label, Trigger::Button, face, window, cx))
        });

        menu.update(cx, |menu, cx| {
            menu.offer(items, cx);
            menu.say(&chosen_in(setting), cx);
        });
    }

    fn line(&self, setting: &CameraSetting, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let small = |words: String| {
            div()
                .text_size(px(13.0))
                .line_height(px(19.0))
                .text_color(skin.muted)
                .child(words)
        };

        let refusals = match setting.knob {
            CameraKnob::Choice(_) => setting
                .options()
                .iter()
                .filter_map(|option| {
                    Some(format!("{}: {}", option.label, option.refused.as_ref()?))
                })
                .collect(),

            _ => Vec::new(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(self.knob(setting, skin, cx))
            .children(refusals.into_iter().map(small))
            .children(setting.help.clone().map(small))
            .into_any_element()
    }

    fn knob(&self, setting: &CameraSetting, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let key = setting.key.clone();
        let id = SharedString::from(key.clone());
        let label = SharedString::from(setting.label.clone());
        let knobs = cx.weak_entity();

        match &setting.knob {
            CameraKnob::Switch(is_on) => Switch::new(id, label, *is_on, move |is_on, _, cx| {
                let _a_refusal_is_told_elsewhere =
                    change(&knobs, &key, |setting| setting.turned(is_on), cx);
            })
            .refused(setting.refused.clone())
            .into_any_element(),

            CameraKnob::Choice(options) => {
                let names = options.iter().map(|option| option.label.clone());
                let refused_ones = options
                    .iter()
                    .enumerate()
                    .filter(|(_, option)| option.refused.is_some())
                    .map(|(at, _)| at)
                    .collect();
                let chosen = setting.chosen().unwrap_or(usize::MAX);

                let choice = Choice::new(id, label.clone(), names, chosen, move |at, _, cx| {
                    let _a_refusal_is_told_elsewhere =
                        change(&knobs, &key, |setting| setting.choosing(at), cx);
                })
                .segmented()
                .refused(setting.refused.clone())
                .refused_ones(refused_ones);

                named_above(label, div().flex().child(choice), skin)
            }

            CameraKnob::List(options) => {
                let options = options
                    .iter()
                    .map(|option| ListedOption {
                        label: option.label.clone().into(),
                        note: option.note.clone().map(Into::into),
                        refused: option.refused.clone().map(Into::into),
                    })
                    .collect();
                let list = OptionList::new(
                    id,
                    label.clone(),
                    options,
                    setting.chosen(),
                    move |at, _, cx| {
                        let _a_refusal_is_told_elsewhere =
                            change(&knobs, &key, |setting| setting.choosing(at), cx);
                    },
                );

                named_above(label, list, skin)
            }

            CameraKnob::Text(_) => match self.texts.get(&key) {
                Some(line) => Labelled::new(label, &line.field)
                    .problem(line.problem.clone())
                    .into_any_element(),

                None => gpui::Empty.into_any_element(),
            },

            CameraKnob::Number { .. } => shown(self.numbers.get(&key)),
            CameraKnob::Slider { .. } => shown(self.sliders.get(&key)),

            CameraKnob::Menu(_) => named_above(
                label,
                div().flex().children(self.menus.get(&key).cloned()),
                skin,
            ),
        }
    }
}

fn shown<Knob: Render>(knob: Option<&Entity<Knob>>) -> AnyElement {
    match knob {
        Some(knob) => knob.clone().into_any_element(),
        None => gpui::Empty.into_any_element(),
    }
}

fn chosen_in(setting: &CameraSetting) -> String {
    setting
        .options()
        .iter()
        .find(|option| option.is_chosen)
        .map_or_else(|| NOTHING_CHOSEN.to_owned(), |option| option.label.clone())
}

impl Render for Knobs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        div().flex().flex_col().gap(px(GAP)).children(
            self.settings
                .iter()
                .map(|setting| self.line(setting, skin, cx)),
        )
    }
}
