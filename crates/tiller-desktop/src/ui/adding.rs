use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Task, Window,
    div, prelude::*, px,
};
use tiller_client::format;
use tiller_link::{Address, LinkError};

use crate::{
    checking::{Verdict, check},
    desk::Desk,
    ui::{
        parts::{
            button::{Button, Look},
            icon::{Glyph, Icon},
            labelled::Labelled,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const ADDRESS_HELP: &str = "A name or an IP address, with the port if it is not 7125: voron.local or \
                            192.168.1.20:7130. Behind a proxy, the whole address, such as \
                            https://prints.example/voron.";
const NOT_AN_ADDRESS: &str = "This is not an address of a printer.";
const KEEPS_KNOCKING: &str = "It can be added all the same: tiller keeps trying until it answers.";
const WANTS_A_LOGIN: &str = "It wants an API key or a login, which tiller cannot store yet. Until then, \
                             add this computer to trusted_clients in moonraker.conf.";

pub enum AddingEvent {
    Added,
    GivenUp,
}

pub struct Adding {
    desk: Entity<Desk>,
    address: Entity<TextField>,
    name: Entity<TextField>,
    state: State,
    may_give_up: bool,
}

enum State {
    Asking,
    Mistyped(String),
    Checking {
        _check: Task<()>,
    },
    NotReached {
        address: Address,
        words: String,
        advice: &'static str,
    },
}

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
            cx.subscribe(field, |form, _, event, cx| match event {
                TextFieldEvent::Submitted => form.submit(cx),
                TextFieldEvent::Left => {}

                TextFieldEvent::Changed => {
                    if !matches!(form.state, State::Asking) {
                        form.state = State::Asking;
                        cx.notify();
                    }
                }
            })
            .detach();
        }

        Self {
            desk,
            address,
            name,
            state: State::Asking,
            may_give_up,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, State::Checking { .. }) {
            return;
        }

        self.state = match self.address.read(cx).text().parse::<Address>() {
            Err(_) => State::Mistyped(NOT_AN_ADDRESS.to_owned()),

            Ok(address) => match self.desk.read(cx).is_known(&address) {
                Some(known) => {
                    State::Mistyped(format!("{} is already at this address.", known.name))
                }

                None => State::Checking {
                    _check: cx.spawn(async move |this, cx| {
                        let verdict = check(address.clone(), cx).await;

                        let _the_form_may_be_gone =
                            this.update(cx, |form, cx| form.took(address, verdict, cx));
                    }),
                },
            },
        };

        cx.notify();
    }

    fn took(&mut self, address: Address, verdict: Verdict, cx: &mut Context<Self>) {
        match verdict {
            Verdict::Answers { hostname } => self.add(address, hostname, cx),

            Verdict::TurnsAway { words } => {
                self.state = State::NotReached {
                    words: format!("{address} answers, but refuses: {words}"),
                    advice: WANTS_A_LOGIN,
                    address,
                };
            }

            Verdict::OutOfReach(problem) => {
                let advice = match *problem {
                    LinkError::Unauthorised(_) => WANTS_A_LOGIN,
                    _ => KEEPS_KNOCKING,
                };

                self.state = State::NotReached {
                    words: format::sentence(&problem.to_string()),
                    advice,
                    address,
                };
            }
        }

        cx.notify();
    }

    fn add(&mut self, address: Address, hostname: Option<String>, cx: &mut Context<Self>) {
        let typed = self.name.read(cx).text().trim().to_owned();
        let name = if typed.is_empty() {
            hostname.unwrap_or_else(|| address.host().to_owned())
        } else {
            typed
        };

        self.state = State::Asking;
        self.desk.update(cx, |desk, cx| desk.add(name, address, cx));
        cx.emit(AddingEvent::Added);
    }

    fn add_unreached(&mut self, cx: &mut Context<Self>) {
        if let State::NotReached { address, .. } = &self.state {
            self.add(address.clone(), None, cx);
        }
    }
}

impl Render for Adding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let form = cx.entity();

        let is_checking = matches!(self.state, State::Checking { .. });
        let mistyped = match &self.state {
            State::Mistyped(words) => Some(words.clone()),
            State::Asking | State::Checking { .. } | State::NotReached { .. } => None,
        };
        let not_reached = match &self.state {
            State::NotReached { words, advice, .. } => Some((words.clone(), *advice)),
            State::Asking | State::Checking { .. } | State::Mistyped(_) => None,
        };

        let press = |act: fn(&mut Self, &mut Context<Self>)| {
            let form = form.clone();

            move |_: &mut Window, cx: &mut App| form.update(cx, act)
        };
        let check = Button::new(
            "check",
            match (is_checking, not_reached.is_some()) {
                (true, _) => "Checking",
                (false, true) => "Check again",
                (false, false) => "Add printer",
            },
        )
        .look(Look::Primary)
        .busy(is_checking)
        .on_press(press(Self::submit));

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
            .children(not_reached.clone().map(|(words, advice)| {
                div()
                    .id("not-reached")
                    .debug_selector(|| "not-reached".to_owned())
                    .flex()
                    .gap(px(12.0))
                    .p(px(12.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(skin.warning)
                    .child(Glyph::new(Icon::Unplugged).colour(skin.warning))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(words)
                            .child(div().text_color(skin.muted).child(advice)),
                    )
            }))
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
                    .when(not_reached.is_some(), |row| {
                        row.child(
                            Button::new("add-anyway", "Add it anyway")
                                .on_press(press(Self::add_unreached)),
                        )
                    })
                    .child(check),
            )
    }
}
