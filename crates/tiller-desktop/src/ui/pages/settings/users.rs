use gpui::{
    App, ClipboardItem, Context, Div, Entity, Focusable as _, IntoElement, Render, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{Notice, ShownKey, SigningIn, Topic, UserForm, UsersCard};

use super::quiet;
use crate::{
    clock::seconds_east,
    connection::Heard,
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

pub struct Users {
    controls: Controls,
    card: Option<UsersCard>,
    reading: bool,
    key: ShownKey,
    copied: bool,
}

impl Users {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&controls.connection, |this, _, Heard(changes), cx| {
            if changes.is_about(Topic::Users) || changes.is_about(Topic::Phase) {
                this.follow(cx);
            }
        })
        .detach();

        let mut users = Self {
            controls,
            card: None,
            reading: false,
            key: ShownKey::default(),
            copied: false,
        };

        users.follow(cx);
        users
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let connection = &self.controls.connection;
        let (available, card) = connection.read(cx).read(|session| {
            (
                UsersCard::available(session),
                UsersCard::of(session, seconds_east),
            )
        });

        if available && !self.reading {
            connection.update(cx, |connection, cx| {
                connection.press(&UsersCard::read(), cx)
            });
        }

        self.reading = available;

        if card.as_ref().map(|card| card.key_revision)
            != self.card.as_ref().map(|card| card.key_revision)
        {
            self.hide();
        }

        self.card = card;
        cx.notify();
    }

    fn hide(&mut self) {
        self.key = ShownKey::default();
        self.copied = false;
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.key.revealed().is_some() {
            self.hide();
        } else {
            self.controls
                .connection
                .update(cx, |connection, cx| connection.press(&self.key.show(), cx));
        }

        cx.notify();
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.key.revealed() {
            cx.write_to_clipboard(ClipboardItem::new_string(key.to_owned()));
            self.copied = true;
            cx.notify();
        }
    }

    fn keys(&self, busy: bool, cx: &Context<Self>) -> Div {
        let revealed = self.key.revealed();
        let label = if revealed.is_some() {
            UsersCard::HIDE
        } else {
            UsersCard::SHOW
        };
        let toggle = cx.entity();
        let copy = cx.entity();
        let controls = self.controls.clone();

        let buttons = cluster()
            .child(
                Button::new("show", label)
                    .busy(busy)
                    .on_press(move |_, cx| toggle.update(cx, Self::toggle)),
            )
            .when(revealed.is_some(), |buttons| {
                buttons
                    .child(
                        Button::new("copy", UsersCard::COPY)
                            .on_press(move |_, cx| copy.update(cx, Self::copy)),
                    )
                    .when(self.copied, |buttons| buttons.child(UsersCard::COPIED))
            })
            .child(Button::new("renew", UsersCard::RENEW).busy(busy).on_press(
                move |window, cx| {
                    controls.press(&UsersCard::renew(), |_, _| {}, window, cx);
                },
            ));

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(revealed.map(|text| div().text_size(px(13.0)).child(text.to_owned())))
            .child(buttons)
    }

    fn form(&self, which: UserForm, busy: bool) -> Button {
        let controls = self.controls.clone();

        Button::new(which.label(), which.label())
            .busy(busy)
            .when(which == UserForm::Add, |button| button.icon(Icon::Plus))
            .on_press(move |window, cx| UserDialog::open(&controls, which, window, cx))
    }
}

fn cluster() -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.0))
}

fn warning(controls: &Controls, cx: &App) -> Option<Div> {
    let protected = controls
        .connection
        .read(cx)
        .is_answering_at()
        .0
        .is_protected_on_the_way();

    (!protected).then(|| {
        div()
            .text_size(px(13.0))
            .text_color(Skin::of(cx).warning)
            .child(SigningIn::UNPROTECTED)
    })
}

impl Render for Users {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(card) = &self.card else {
            return div();
        };
        let skin = Skin::of(cx);

        let rows = card.rows.iter().enumerate().map(|(index, row)| {
            let controls = self.controls.clone();
            let remove = UsersCard::remove(&row.name);
            let name = format!("{} {}", UsersCard::REMOVE, row.name);

            cluster()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(130.0))
                        .child(row.title.clone())
                        .children(row.created.clone().map(|when| quiet(when, skin))),
                )
                .child(
                    Button::new(("remove", index), UsersCard::REMOVE)
                        .spoken(Some(name.into()))
                        .refused(row.refusal.clone())
                        .on_press(move |window, cx| controls.press(&remove, |_, _| {}, window, cx)),
                )
        });
        let forms = cluster()
            .child(self.form(UserForm::Add, card.changing))
            .when(card.password.is_ok(), |buttons| {
                buttons.child(self.form(UserForm::Password, card.changing))
            });

        div().child(
            Card::new(UsersCard::TITLE)
                .when(card.rows.is_empty(), |card| {
                    card.child(quiet(UsersCard::EMPTY, skin))
                })
                .children(rows)
                .children(
                    card.password
                        .as_ref()
                        .err()
                        .map(|words| quiet(*words, skin)),
                )
                .when(
                    self.controls
                        .connection
                        .read(cx)
                        .read(|session| session.credential().is_none()),
                    |card| {
                        card.child(quiet(
                            "To sign in as a user, open the printer menu at the top left and choose Sign in.",
                            skin,
                        ))
                    },
                )
                .child(forms)
                .child(self.keys(card.changing, cx))
                .children(warning(&self.controls, cx)),
        )
    }
}

struct UserDialog {
    controls: Controls,
    which: UserForm,
    fields: [Entity<TextField>; 3],
    problem: Option<String>,
    saving: Option<Task<()>>,
}

impl UserDialog {
    fn open(controls: &Controls, which: UserForm, window: &mut Window, cx: &mut App) {
        let dialogue = cx.new(|cx| {
            let fields =
                [which.first(), UserForm::NEW, UserForm::AGAIN].map(|label| {
                    let field = cx.new(|cx| {
                        let field = TextField::new(label, "", window, cx);

                        if label == SigningIn::USERNAME {
                            field
                        } else {
                            field.masked()
                        }
                    });

                    cx.subscribe_in(&field, window, |this: &mut Self, _, event, window, cx| {
                        match event {
                            TextFieldEvent::Submitted => this.submit(window, cx),

                            TextFieldEvent::Changed => {
                                this.problem = None;
                                cx.notify();
                            }

                            TextFieldEvent::Left => {}
                        }
                    })
                    .detach();
                    field
                });

            Self {
                controls: controls.clone(),
                which,
                fields,
                problem: None,
                saving: None,
            }
        });
        let focus = dialogue.read(cx).fields[0].focus_handle(cx);

        controls.overlays.update(cx, |overlays, cx| {
            overlays.open(which.label(), dialogue, &focus, window, cx);
        });
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }

        self.problem = None;
        cx.notify();

        let [first, new, again] = self.fields.each_ref().map(|field| field.read(cx).text());

        let action = match self.which.enter(first, new, again) {
            Ok(action) => action,

            Err(reason) => {
                self.problem = Some(reason.to_string());
                return;
            }
        };
        let sent = self.controls.connection.update(cx, |connection, cx| {
            connection.press_and_listen(&action, None, cx)
        });
        let answer = match sent {
            Ok(answer) => answer,

            Err(problem) => {
                self.problem = Some(Notice::not_sent(self.which.label(), &problem).words);
                return;
            }
        };

        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            let result = answer.answer().await;

            let _the_dialog_may_be_gone = this.update_in(cx, |dialog, window, cx| {
                dialog.saving = None;

                match result {
                    Ok(_) => dialog.controls.overlays.update(cx, |overlays, cx| {
                        overlays.close(window, cx);
                    }),

                    Err(problem) => {
                        dialog.problem =
                            Some(Notice::of_a_problem(dialog.which.label(), &problem).words);
                        cx.notify();
                    }
                }
            });
        }));
    }
}

impl Render for UserDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlays = self.controls.overlays.clone();
        let fields = cx.entity();
        let skin = Skin::of(cx);

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Labelled::new(self.which.first(), &self.fields[0]))
            .child(Labelled::new(UserForm::NEW, &self.fields[1]))
            .child(Labelled::new(UserForm::AGAIN, &self.fields[2]))
            .children(self.problem.as_deref().map(|problem| {
                div()
                    .debug_selector(|| problem.to_owned())
                    .text_color(skin.warning)
                    .child(problem.to_owned())
            }))
            .when(self.which == UserForm::Password, |body| {
                body.child(quiet(UserForm::STAYS, skin))
            })
            .children(warning(&self.controls, cx))
            .child(
                cluster()
                    .justify_end()
                    .child(
                        Button::new("back", UserForm::BACK).on_press(move |window, cx| {
                            overlays.update(cx, |overlays, cx| overlays.close(window, cx));
                        }),
                    )
                    .child(
                        Button::new("save", self.which.label())
                            .look(Look::Primary)
                            .busy(self.saving.is_some())
                            .on_press(move |window, cx| {
                                fields.update(cx, |fields, cx| fields.submit(window, cx));
                            }),
                    ),
            )
    }
}
