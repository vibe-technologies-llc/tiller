use gpui::{
    App, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Task, Window, div,
    prelude::*, px,
};
use tiller_client::{Rejection, SigningIn, format};
use tiller_link::Address;

use crate::{
    checking::{Verdict, check},
    connection::Destination,
    desk::Desk,
    preferences::SavedPrinter,
    ui::{
        controls::question_body,
        key_form::{KeyForm, KeyFormEvent},
        overlays::Overlays,
        parts::{
            button::{Button, Look},
            icon::Icon,
        },
        setback::Setback,
        skin::Skin,
    },
};

struct Signing {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    address: Address,
    form: Entity<KeyForm>,
    state: State,
}

struct SigningOut {
    desk: Entity<Desk>,
    overlays: Entity<Overlays>,
    address: Address,
    consequence: String,
    no: FocusHandle,
}

enum State {
    Asking,
    Checking { _check: Task<()> },
    SetBack { icon: Icon, words: String },
}

pub fn ask_for_a_key(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let address = printer.address.0.clone();
    let seen_at = desk
        .read(cx)
        .connection()
        .map_or(&address, |connection| {
            connection.read(cx).is_answering_at().0
        })
        .clone();
    let form = cx.new(|cx| KeyForm::new(&seen_at, window, cx));
    let first = form.focus_handle(cx);

    let signing = cx.new(|cx| Signing::new(desk, overlays, address, form, window, cx));

    overlays.update(cx, |overlays, cx| {
        overlays.open(
            format!("{} to {}", SigningIn::SIGN_IN, printer.name),
            signing,
            &first,
            window,
            cx,
        );
    });
}

pub fn ask_before_signing_out(
    desk: &Entity<Desk>,
    overlays: &Entity<Overlays>,
    printer: &SavedPrinter,
    window: &mut Window,
    cx: &mut App,
) {
    let address = printer.address.0.clone();
    let username = desk.read(cx).connection().and_then(|connection| {
        connection
            .read(cx)
            .read(|session| session.signed_in_as().map(str::to_owned))
    });
    let consequence = match username {
        Some(username) => SigningIn::ends_everywhere(&username),
        None => SigningIn::KEY_IS_FORGOTTEN.to_owned(),
    };

    let question = cx.new(|cx| SigningOut {
        desk: desk.clone(),
        overlays: overlays.clone(),
        address,
        consequence,
        no: cx.focus_handle().tab_stop(true),
    });
    let first = question.read(cx).no.clone();

    overlays.update(cx, |overlays, cx| {
        overlays.open(
            format!("{} of {}?", SigningIn::SIGN_OUT, printer.name),
            question,
            &first,
            window,
            cx,
        );
    });
}

impl Signing {
    fn new(
        desk: &Entity<Desk>,
        overlays: &Entity<Overlays>,
        address: Address,
        form: Entity<KeyForm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe_in(&form, window, |signing, _, event, window, cx| match event {
            KeyFormEvent::Submitted => signing.submit(window, cx),

            KeyFormEvent::Changed => {
                signing.state = State::Asking;
                cx.notify();
            }
        })
        .detach();

        Self {
            desk: desk.clone(),
            overlays: overlays.clone(),
            address,
            form,
            state: State::Asking,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Checking { .. }) {
            return;
        }

        let Some(credential) = self.form.update(cx, KeyForm::credential) else {
            return;
        };
        let destination = Destination {
            credential: Some(credential),
            ..self.desk.read(cx).destination_of(&self.address)
        };

        self.state = State::Checking {
            _check: cx.spawn_in(window, async move |this, cx| {
                let verdict = check(destination, cx).await;

                let _the_dialog_may_be_gone = this.update_in(cx, |signing, window, cx| {
                    signing.took(verdict, window, cx);
                });
            }),
        };
        cx.notify();
    }

    fn took(&mut self, verdict: Verdict, window: &mut Window, cx: &mut Context<Self>) {
        self.state = match verdict {
            Verdict::Answers {
                credential: Some(credential),
                ..
            } => {
                self.overlays
                    .update(cx, |overlays, cx| overlays.close(window, cx));
                self.desk
                    .update(cx, |desk, cx| desk.sign_in(&self.address, credential, cx));
                State::Asking
            }

            Verdict::Answers {
                credential: None, ..
            }
            | Verdict::WantsAKey { rejection: None } => State::SetBack {
                icon: Icon::Key,
                words: SigningIn::WANTED.to_owned(),
            },

            Verdict::WantsAKey {
                rejection: Some(rejection),
            } => State::SetBack {
                icon: Icon::Key,
                words: Rejection::sentence(&rejection),
            },

            Verdict::TurnsAway { words } => State::SetBack {
                icon: Icon::Warning,
                words: format!("{} answers, but refuses: {words}", self.address),
            },

            Verdict::OutOfReach(problem) => State::SetBack {
                icon: Icon::Unplugged,
                words: format::sentence(&problem.to_string()),
            },
        };

        cx.notify();
    }
}

impl Render for Signing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let signing = cx.entity();
        let overlays = self.overlays.clone();
        let is_checking = matches!(self.state, State::Checking { .. });

        let setback = match &self.state {
            State::SetBack { icon, words } => Some(Setback::new(*icon, words.clone(), "")),
            State::Asking | State::Checking { .. } => None,
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(self.form.clone())
            .children(setback)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(Button::new("back", "Back").on_press(move |window, cx| {
                        overlays.update(cx, |overlays, cx| overlays.close(window, cx));
                    }))
                    .child(
                        Button::new(
                            "sign-in",
                            if is_checking {
                                "Signing in"
                            } else {
                                SigningIn::SIGN_IN
                            },
                        )
                        .look(Look::Primary)
                        .busy(is_checking)
                        .on_press(move |window, cx| {
                            signing.update(cx, |signing, cx| signing.submit(window, cx));
                        }),
                    ),
            )
    }
}

impl Render for SigningOut {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overlays = self.overlays.clone();
        let asked = cx.entity();

        let no = Button::new("no", "Stay signed in")
            .focus(&self.no)
            .on_press(move |window, cx| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            });
        let yes = Button::new("yes", SigningIn::SIGN_OUT)
            .look(Look::Danger)
            .on_press(move |window, cx| {
                asked.update(cx, |asked, cx| {
                    asked
                        .overlays
                        .update(cx, |overlays, cx| overlays.close(window, cx));
                    asked
                        .desk
                        .update(cx, |desk, cx| desk.sign_out(&asked.address, cx));
                });
            });

        question_body(&self.consequence, no, yes, Skin::of(cx))
    }
}
