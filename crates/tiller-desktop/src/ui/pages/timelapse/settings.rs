use std::collections::HashMap;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, SettingGroup, SettingKnob, ShownSetting, TimelapseChoices};

use crate::{
    connection::{Feed, Heard},
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            card::Card,
            choice::Choice,
            icon::{Glyph, Icon},
            menu::{Menu, MenuItem, Trigger},
            number_field::{NumberField, Settled},
            switch::Switch,
        },
        skin::Skin,
    },
};

const TITLE: &str = "How it is made";
const NOTHING_CHOSEN: &str = "Choose one";
const GAP: f32 = 16.0;
const EDGE_OF_A_BARE_BUTTON: f32 = 15.0;

pub struct SettingsCard {
    controls: Controls,
    choices: Option<TimelapseChoices>,
    numbers: HashMap<&'static str, Entity<NumberField>>,
    menus: HashMap<&'static str, Entity<Menu>>,
    open: Vec<&'static str>,
    _following: Subscription,
    #[cfg(test)]
    pub times_drawn: usize,
}

pub fn press(
    controls: &Controls,
    action: impl FnOnce(&TimelapseChoices) -> Option<Action>,
    window: &mut Window,
    cx: &mut App,
) {
    let action = controls
        .connection
        .read(cx)
        .read(TimelapseChoices::of)
        .and_then(|choices| action(&choices));

    if let Some(action) = action {
        controls.press(&action, |_, _| {}, window, cx);
    }
}

impl SettingsCard {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut card = Self {
            controls: controls.clone(),
            choices: None,
            numbers: HashMap::new(),
            menus: HashMap::new(),
            open: Vec::new(),
            _following: cx.subscribe_in(
                &controls.connection,
                window,
                |card, _, Heard(changes), window, cx| {
                    if Feed::Printer.is_touched_by(changes) {
                        card.look_again(window, cx);
                    }
                },
            ),
            #[cfg(test)]
            times_drawn: 0,
        };

        card.look_again(window, cx);
        card
    }

    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self.controls.connection.read(cx).read(TimelapseChoices::of);

        if self.choices != choices {
            self.choices = choices;
            self.fill_the_fields(window, cx);
            cx.notify();
        }
    }

    fn fill_the_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings: Vec<_> = self.settings().cloned().collect();

        for setting in &settings {
            match &setting.knob {
                SettingKnob::Switch(_) | SettingKnob::Choice { .. } => {}
                SettingKnob::Number { .. } => self.fill_a_number(setting, window, cx),
                SettingKnob::Menu { .. } => self.fill_a_menu(setting, window, cx),
            }
        }
    }

    fn fill_a_number(
        &mut self,
        setting: &ShownSetting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SettingKnob::Number { value, scale, unit } = setting.knob else {
            return;
        };
        let name = setting.setting;

        let field = self.numbers.entry(name).or_insert_with(|| {
            let field =
                cx.new(|cx| NumberField::new(setting.label, value, scale, unit, window, cx));

            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            cx.subscribe_in(
                &field,
                window,
                move |card, _, Settled(value), window, cx| {
                    card.change(name, |setting| Some(setting.at(*value)), window, cx);
                },
            )
            .detach();
            field
        });

        field.update(cx, |field, cx| {
            field.report(value, scale, cx);
            field.refuse(setting.refused.clone().map(Into::into), cx);
        });
    }

    fn fill_a_menu(&mut self, setting: &ShownSetting, window: &mut Window, cx: &mut Context<Self>) {
        let SettingKnob::Menu { options, chosen } = &setting.knob else {
            return;
        };
        let name = setting.setting;
        let card = cx.weak_entity();

        let items = options
            .iter()
            .enumerate()
            .map(|(at, option)| {
                let card = card.clone();

                MenuItem::new(option.clone(), move |window, cx| {
                    let _the_page_may_be_gone = card.update(cx, |card, cx| {
                        card.change(name, |setting| setting.choosing(at), window, cx);
                    });
                })
                .current(*chosen == Some(at))
                .refused(setting.refused.clone())
            })
            .collect();
        let says = chosen_in(setting);

        let menu = self.menus.entry(name).or_insert_with(|| {
            let face = move |_: &mut Window, cx: &mut App| {
                let says = card
                    .read_with(cx, |card, _| card.setting(name).map(chosen_in))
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

            cx.new(|cx| Menu::new(setting.label, Trigger::Button, face, window, cx))
        });

        menu.update(cx, |menu, cx| {
            menu.offer(items, cx);
            menu.say(&says, cx);
        });
    }

    fn settings(&self) -> impl Iterator<Item = &ShownSetting> {
        self.choices.iter().flat_map(|choices| {
            let folded = choices.folds.iter().flat_map(|fold| &fold.settings);

            choices.first.iter().chain(folded)
        })
    }

    fn setting(&self, name: &str) -> Option<&ShownSetting> {
        self.settings().find(|setting| setting.setting == name)
    }

    fn change(
        &mut self,
        name: &'static str,
        action: impl FnOnce(&ShownSetting) -> Option<Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(action) = self.setting(name).and_then(action) {
            self.controls.clone().press(&action, |_, _| {}, window, cx);
        }

        self.choices = self.controls.connection.read(cx).read(TimelapseChoices::of);
        self.fill_the_fields(window, cx);
        cx.notify();
    }

    fn turn_the_fold(&mut self, title: &'static str, cx: &mut Context<Self>) {
        let before = self.open.len();

        self.open.retain(|open| *open != title);

        if self.open.len() == before {
            self.open.push(title);
        }

        cx.notify();
    }

    fn line(&self, setting: &ShownSetting, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let name = setting.setting;
        let help = setting
            .help
            .clone()
            .map(|help| div().text_size(px(13.0)).text_color(skin.muted).child(help));

        let knob = match &setting.knob {
            SettingKnob::Switch(is_on) => {
                let card = cx.entity();

                Switch::new(name, setting.label, *is_on, move |is_on, window, cx| {
                    card.update(cx, |card, cx| {
                        card.change(name, |setting| Some(setting.turned(is_on)), window, cx);
                    });
                })
                .refused(setting.refused.clone())
                .into_any_element()
            }

            SettingKnob::Choice { options, chosen } => {
                let card = cx.entity();
                let choice = Choice::new(
                    name,
                    setting.label,
                    options.iter().cloned(),
                    chosen.unwrap_or(usize::MAX),
                    move |at, window, cx| {
                        card.update(cx, |card, cx| {
                            card.change(name, |setting| setting.choosing(at), window, cx);
                        });
                    },
                )
                .segmented()
                .refused(setting.refused.clone());

                labelled(setting.label, div().flex().child(choice), skin)
            }

            SettingKnob::Number { .. } => match self.numbers.get(name) {
                Some(field) => field.clone().into_any_element(),
                None => gpui::Empty.into_any_element(),
            },

            SettingKnob::Menu { .. } => labelled(
                setting.label,
                div().flex().children(self.menus.get(name).cloned()),
                skin,
            ),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(knob)
            .children(help)
            .into_any_element()
    }

    fn fold(&self, group: &SettingGroup, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let title = group.title;
        let is_open = self.open.contains(&title);
        let card = cx.entity();

        let inside = is_open.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .pt(px(8.0))
                .pb(px(GAP))
                .children(
                    group
                        .words
                        .iter()
                        .map(|words| div().text_color(skin.muted).child(words.clone())),
                )
                .children(
                    group
                        .settings
                        .iter()
                        .map(|setting| self.line(setting, skin, cx)),
                )
        });

        div()
            .border_t_1()
            .border_color(skin.border)
            .pt(px(8.0))
            .child(
                div().flex().ml(-px(EDGE_OF_A_BARE_BUTTON)).child(
                    Button::new(title, title)
                        .look(Look::Bare)
                        .expanded(is_open)
                        .on_press(move |_, cx| {
                            card.update(cx, |card, cx| card.turn_the_fold(title, cx));
                        }),
                ),
            )
            .children(inside)
            .into_any_element()
    }
}

impl Render for SettingsCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let Some(choices) = &self.choices else {
            return Card::new(TITLE);
        };

        let first: Vec<_> = choices
            .first
            .iter()
            .map(|setting| self.line(setting, skin, cx))
            .collect();
        let folds: Vec<_> = choices
            .folds
            .iter()
            .map(|fold| self.fold(fold, skin, cx))
            .collect();

        Card::new(TITLE).children(first).children(folds)
    }
}

fn labelled(label: &'static str, control: impl IntoElement, skin: Skin) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(label),
        )
        .child(control)
        .into_any_element()
}

fn chosen_in(setting: &ShownSetting) -> SharedString {
    let SettingKnob::Menu { options, chosen } = &setting.knob else {
        return SharedString::default();
    };

    chosen
        .and_then(|chosen| options.get(chosen).cloned())
        .map_or_else(|| NOTHING_CHOSEN.into(), Into::into)
}
