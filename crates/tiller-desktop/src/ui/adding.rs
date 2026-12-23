use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{Credential, SigningIn, format};
use tiller_link::{Address, LinkError};

use crate::{
    checking::{Verdict, check},
    desk::Desk,
    ui::{
        key_form::{KeyForm, KeyFormEvent},
        parts::{
            button::{Button, Look},
            icon::Icon,
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
        setback::Setback,
    },
};

const ADDRESS_HELP: &str = "A name or an IP address, with the port if it is not 7125: voron.local or \
                            192.168.1.20:7130. Behind a proxy, the whole address, such as \
                            https://prints.example/voron.";
const NOT_AN_ADDRESS: &str = "This is not an address of a printer.";
const KEEPS_KNOCKING: &str = "It can be added all the same: tiller keeps trying until it answers.";
const GUARDED_BY_ANOTHER: &str = "Something in front of the printer's server keeps this computer out, such as \
                                  a proxy with a login of its own, which tiller cannot answer.";

pub enum AddingEvent {
    Added,
    GivenUp,
}

pub struct Adding {
    desk: Entity<Desk>,
    address: Entity<TextField>,
    name: Entity<TextField>,
    key: Option<Lock>,
    state: State,
    may_give_up: bool,
}

struct Lock {
    address: Address,
    form: Entity<KeyForm>,
}

enum State {
    Asking,
    Mistyped(String),
    Checking {
        _check: Task<()>,
    },
    SetBack {
        address: Address,
        icon: Icon,
        words: String,
        advice: &'static str,
    },
}

struct NothingTyped;

impl EventEmitter<AddingEvent> for Adding {}

impl Focusable for Adding {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.address.focus_handle(cx)
    }
}

impl Adding {
    pub fn new(
        desk: Entity<Desk>,
        may_give_up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = cx.new(|cx| TextField::new("Address", "voron.local", window, cx));
        let name =
            cx.new(|cx| TextField::new("Name", "The one the printer gives itself", window, cx));

        for field in [&address, &name] {
            cx.subscribe_in(field, window, |form, _, event, window, cx| match event {
                TextFieldEvent::Submitted => form.submit(window, cx),
                TextFieldEvent::Changed => form.changed(cx),
                TextFieldEvent::Left => {}
            })
            .detach();
        }

        Self {
            desk,
            address,
            name,
            key: None,
            state: State::Asking,
            may_give_up,
        }
    }

    fn typed_address(&self, cx: &App) -> Option<Address> {
        self.address.read(cx).text().parse().ok()
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed_address(cx);

        self.key
            .take_if(|lock| Some(&lock.address) != typed.as_ref());
        self.state = State::Asking;
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Checking { .. }) {
            return;
        }

        self.state = match self.typed_address(cx) {
            None => State::Mistyped(NOT_AN_ADDRESS.to_owned()),

            Some(address) => match self.desk.read(cx).is_known(&address) {
                Some(known) => {
                    State::Mistyped(format!("{} is already at this address.", known.name))
                }

                None => match self.key_for(&address, cx) {
                    Ok(credential) => Self::checking(address, credential, window, cx),
                    Err(NothingTyped) => State::Asking,
                },
            },
        };

        cx.notify();
    }

    fn key_for(
        &self,
        address: &Address,
        cx: &mut Context<Self>,
    ) -> Result<Option<Credential>, NothingTyped> {
        self.key
            .as_ref()
            .filter(|lock| lock.address == *address)
            .map(|lock| {
                lock.form
                    .update(cx, KeyForm::credential)
                    .ok_or(NothingTyped)
            })
            .transpose()
    }

    fn checking(
        address: Address,
        credential: Option<Credential>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> State {
        State::Checking {
            _check: cx.spawn_in(window, async move |this, cx| {
                let verdict = check(address.clone(), credential, cx).await;

                let _the_form_may_be_gone = this.update_in(cx, |form, window, cx| {
                    form.took(address, verdict, window, cx);
                });
            }),
        }
    }

    fn took(
        &mut self,
        address: Address,
        verdict: Verdict,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match verdict {
            Verdict::Answers {
                hostname,
                credential,
            } => self.add(address, hostname, credential, cx),

            Verdict::WantsAKey { rejection } => {
                let words = rejection.map_or_else(
                    || format!("{}. {}", SigningIn::HEADLINE, SigningIn::WANTED),
                    |rejection| rejection.sentence(),
                );

                self.ask_for_a_key(&address, window, cx);
                self.set_back(address, Icon::Key, words, "");
            }

            Verdict::TurnsAway { words } => {
                let words = format!("{address} answers, but refuses: {words}");

                self.set_back(address, Icon::Warning, words, KEEPS_KNOCKING);
            }

            Verdict::OutOfReach(problem) => {
                let advice = match *problem {
                    LinkError::Unauthorised(_) => GUARDED_BY_ANOTHER,
                    _ => KEEPS_KNOCKING,
                };
                let words = format::sentence(&problem.to_string());

                self.set_back(address, Icon::Unplugged, words, advice);
            }
        }

        cx.notify();
    }

    fn set_back(&mut self, address: Address, icon: Icon, words: String, advice: &'static str) {
        self.state = State::SetBack {
            address,
            icon,
            words,
            advice,
        };
    }

    fn ask_for_a_key(&mut self, address: &Address, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .key
            .as_ref()
            .is_some_and(|lock| lock.address == *address)
        {
            return;
        }

        let form = cx.new(|cx| KeyForm::new(address, window, cx));

        cx.subscribe_in(&form, window, |adding, _, event, window, cx| match event {
            KeyFormEvent::Submitted => adding.submit(window, cx),

            KeyFormEvent::Changed => {
                adding.state = State::Asking;
                cx.notify();
            }
        })
        .detach();
        window.focus(&form.focus_handle(cx), cx);

        self.key = Some(Lock {
            address: address.clone(),
            form,
        });
    }

    fn add(
        &mut self,
        address: Address,
        hostname: Option<String>,
        credential: Option<Credential>,
        cx: &mut Context<Self>,
    ) {
        let typed = self.name.read(cx).text().trim().to_owned();
        let name = if typed.is_empty() {
            hostname.unwrap_or_else(|| address.host().to_owned())
        } else {
            typed
        };

        self.state = State::Asking;
        self.desk
            .update(cx, |desk, cx| desk.add(name, address, credential, cx));
        cx.emit(AddingEvent::Added);
    }

    fn add_unreached(&mut self, cx: &mut Context<Self>) {
        if let State::SetBack { address, .. } = &self.state {
            self.add(address.clone(), None, None, cx);
        }
    }
}

impl Render for Adding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = cx.entity();
        let submitted = form.clone();

        let is_checking = matches!(self.state, State::Checking { .. });
        let mistyped = match &self.state {
            State::Mistyped(words) => Some(words.clone()),
            State::Asking | State::Checking { .. } | State::SetBack { .. } => None,
        };
        let setback = match &self.state {
            State::SetBack {
                icon,
                words,
                advice,
                ..
            } => Some(Setback::new(*icon, words.clone(), *advice)),

            State::Asking | State::Checking { .. } | State::Mistyped(_) => None,
        };
        let is_set_back = setback.is_some();

        let press = |act: fn(&mut Self, &mut Context<Self>)| {
            let form = form.clone();

            move |_: &mut Window, cx: &mut App| form.update(cx, act)
        };
        let check = Button::new(
            "check",
            match (is_checking, is_set_back && self.key.is_none()) {
                (true, _) => "Checking",
                (false, true) => "Check again",
                (false, false) => "Add printer",
            },
        )
        .look(Look::Primary)
        .busy(is_checking)
        .on_press(move |window, cx| {
            submitted.update(cx, |form, cx| form.submit(window, cx));
        });

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                Labelled::new("Address", &self.address)
                    .problem(mistyped)
                    .help(ADDRESS_HELP),
            )
            .child(Labelled::new("Name (optional)", &self.name))
            .children(self.key.as_ref().map(|lock| lock.form.clone()))
            .children(setback)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(8.0))
                    .when(self.may_give_up, |row| {
                        row.child(Button::new("back", "Back").on_press(press(|_, cx| {
                            cx.emit(AddingEvent::GivenUp);
                        })))
                    })
                    .when(is_set_back, |row| {
                        row.child(
                            Button::new("add-anyway", "Add it anyway")
                                .on_press(press(Self::add_unreached)),
                        )
                    })
                    .child(check),
            )
    }
}
