use gpui::{
    AnyElement, Context, Entity, IntoElement, Render, Role, Subscription, Window, div, prelude::*,
    px,
};
use tiller_client::{Action, Grade, MeshDeed, MeshProfile, MeshProfiles, Tone};

use super::the_bed;
use crate::{
    connection::{Connection, Heard},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::Look,
            card::Card,
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const FROM_THE_LABEL_TO_THE_FIELD: f32 = 26.0;

pub struct ProfilesCard {
    controls: Controls,
    kept: MeshProfiles,
    rows: Vec<Row>,
    name: Entity<TextField>,
    save: Entity<ActionButton>,
    save_for_good: Entity<ActionButton>,
    _following: Subscription,
    _typing: Subscription,
}

struct Row {
    profile: MeshProfile,
    loading: Entity<ActionButton>,
    remove: Entity<ActionButton>,
}

impl ProfilesCard {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| TextField::new(MeshDeed::SAVE_AS, "", window, cx));

        let button = |action, cx: &mut Context<Self>| {
            cx.new(|cx| ActionButton::new(controls.clone(), action, Look::Plain, cx))
        };

        let mut card = Self {
            save: button(Action::Mesh(saving_as("")), cx),
            save_for_good: button(Action::SaveConfig, cx),
            _following: cx.subscribe(
                &controls.connection,
                |card, connection, Heard(changes), cx| {
                    if the_bed().is_touched_by(changes) {
                        card.look_again(&connection, cx);
                    }
                },
            ),
            _typing: cx.subscribe_in(&name, window, |card, _, event, window, cx| match event {
                TextFieldEvent::Changed => card.aim(cx),

                TextFieldEvent::Submitted => {
                    card.save.update(cx, |save, cx| save.press(window, cx));
                }

                TextFieldEvent::Left => {}
            }),
            controls: controls.clone(),
            kept: MeshProfiles::default(),
            rows: Vec::new(),
            name,
        };

        card.look_again(&controls.connection, cx);
        card
    }

    fn look_again(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let kept = connection.read(cx).read(MeshProfiles::of);

        if self.kept == kept {
            return;
        }

        let mut before = std::mem::take(&mut self.rows);

        self.rows = kept
            .profiles
            .iter()
            .map(|profile| {
                let known = before.iter().position(|row| {
                    row.profile.name == profile.name && row.profile.is_loaded == profile.is_loaded
                });

                match known {
                    Some(index) => Row {
                        profile: profile.clone(),
                        ..before.swap_remove(index)
                    },
                    None => self.row(profile.clone(), cx),
                }
            })
            .collect();

        if loaded(&kept) != loaded(&self.kept) {
            self.clear_the_name_once_saved(&kept, cx);
        }

        self.kept = kept;
        cx.notify();
    }

    fn clear_the_name_once_saved(&self, kept: &MeshProfiles, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| {
            if loaded(kept) == Some(name.text().trim()) {
                name.set_text(String::new(), cx);
            }
        });
        self.aim(cx);
    }

    fn row(&self, profile: MeshProfile, cx: &mut Context<Self>) -> Row {
        let button = |action: Action, look, cx: &mut Context<Self>| {
            let label = action.label();
            let spoken = format!("{label} {}", profile.name);

            cx.new(|cx| {
                ActionButton::new(self.controls.clone(), action, look, cx).named(label, spoken)
            })
        };

        Row {
            loading: if profile.is_loaded {
                button(Action::Mesh(MeshDeed::Clear), Look::Bare, cx)
            } else {
                button(profile.load.clone(), Look::Plain, cx)
            },
            remove: button(profile.remove.clone(), Look::Bare, cx),
            profile,
        }
    }

    fn aim(&self, cx: &mut Context<Self>) {
        let action = Action::Mesh(saving_as(self.name.read(cx).text()));
        let label = action.label();

        self.save
            .update(cx, |save, cx| save.turn_into(action, &label, cx));
        cx.notify();
    }

    fn unsaved(&self, skin: Skin) -> Option<AnyElement> {
        let words = self.kept.unsaved.clone()?;
        let selector = words.clone();

        Some(
            div()
                .debug_selector(|| selector)
                .flex()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .p(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(skin.warning)
                .child(words)
                .child(self.save_for_good.clone())
                .into_any_element(),
        )
    }
}

fn loaded(kept: &MeshProfiles) -> Option<&str> {
    kept.profiles
        .iter()
        .find(|profile| profile.is_loaded)
        .map(|profile| profile.name.as_str())
}

fn saving_as(profile: &str) -> MeshDeed {
    MeshDeed::SaveAs {
        profile: profile.to_owned(),
    }
}

fn colour_of(grade: Grade) -> Tone {
    match grade {
        Grade::Good => Tone::Quiet,
        grade => grade.tone(),
    }
}

impl Row {
    fn draw(&self, index: usize, skin: Skin) -> AnyElement {
        let profile = &self.profile;
        let selector = format!("profile {}", profile.name);
        let range = profile.range.as_ref().map(|(grade, words)| {
            div()
                .text_size(px(13.0))
                .text_color(skin.tone(colour_of(*grade)))
                .child(words.clone())
        });

        div()
            .id(index)
            .debug_selector(|| selector)
            .role(Role::ListItem)
            .aria_label(profile.name.clone())
            .flex()
            .items_center()
            .gap(px(8.0))
            .py(px(8.0))
            .when(index > 0, |row| row.border_t_1().border_color(skin.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(profile.name.clone()))
                    .children(range),
            )
            .when(profile.is_loaded, |row| {
                row.child(
                    div()
                        .flex_none()
                        .text_color(skin.good)
                        .child(MeshProfiles::LOADED),
                )
            })
            .child(self.loading.clone())
            .child(self.remove.clone())
            .into_any_element()
    }
}

impl Render for ProfilesCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let problem = saving_as(self.name.read(cx).text()).problem_with_the_name();

        let rows = div()
            .id("profiles")
            .role(Role::List)
            .aria_label(MeshProfiles::TITLE)
            .flex()
            .flex_col()
            .children(
                self.rows
                    .iter()
                    .enumerate()
                    .map(|(index, row)| row.draw(index, skin)),
            );
        let save_as = div()
            .flex()
            .items_start()
            .gap(px(8.0))
            .child(
                div()
                    .debug_selector(|| "name of the mesh".to_owned())
                    .flex_1()
                    .min_w_0()
                    .child(Labelled::new(MeshDeed::SAVE_AS, &self.name).problem(problem)),
            )
            .child(
                div()
                    .flex_none()
                    .pt(px(FROM_THE_LABEL_TO_THE_FIELD))
                    .child(self.save.clone()),
            );

        Card::new(MeshProfiles::TITLE)
            .children(
                self.kept
                    .nothing_kept
                    .map(|words| div().text_color(skin.muted).child(words)),
            )
            .when(!self.rows.is_empty(), |card| card.child(rows))
            .child(save_as)
            .children(self.unsaved(skin))
    }
}
