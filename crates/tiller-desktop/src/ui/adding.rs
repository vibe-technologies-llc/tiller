use std::time::Duration;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Task, Window,
    div, prelude::*, px,
};
use tiller_client::{CloudflarePass, CloudflareSignIn, Credential, Nearby, SigningIn, format};
use tiller_link::{Address, Authorities, LinkError};

use crate::{
    checking::{Verdict, check},
    connection::Destination,
    desk::{Desk, MovedPrinter, NewPrinter},
    error::tell,
    lookout::{Sighting, look_out},
    ui::{
        authority::pick_authorities,
        cloudflare::{CloudflareEvent, SigningInAway},
        found::{Found, FoundPrinter, Known},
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
const LOOKED_A_WHILE: Duration = Duration::from_secs(4);
const NOT_AN_ADDRESS: &str = "This is not an address of a printer.";
const KEEPS_KNOCKING: &str = "It can be added all the same: tiller keeps trying until it answers.";
const GUARDED_BY_ANOTHER: &str = "Something in front of the printer's server keeps this computer out, such as \
                                  a proxy with a login of its own, which tiller cannot answer.";
const OWN_AUTHORITY: &str =
    "If it is your own, choose its file; tiller trusts it for this printer alone.";
const CHOOSE_AUTHORITY: &str = "Choose authority…";

pub enum AddingEvent {
    Added,
    GivenUp,
}

pub struct Adding {
    desk: Entity<Desk>,
    address: Entity<TextField>,
    name: Entity<TextField>,
    key: Option<Lock>,
    pass: Option<(Address, CloudflarePass)>,
    authorities: Option<(Address, Authorities)>,
    signing_in: Option<Entity<SigningInAway>>,
    state: State,
    may_give_up: bool,
    search: Search,
    _looking: Task<()>,
    picking: Task<()>,
}

enum Search {
    UnderWay {
        nearby: Nearby,
        has_looked_a_while: bool,
    },
    Impossible,
}

struct Lock {
    address: Address,
    form: Entity<KeyForm>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Remedy {
    None,
    SignIn,
    ChooseAuthority,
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
        remedy: Remedy,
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
            pass: None,
            authorities: None,
            signing_in: None,
            state: State::Asking,
            may_give_up,
            search: Search::UnderWay {
                nearby: Nearby::default(),
                has_looked_a_while: false,
            },
            _looking: Self::look_out(cx),
            picking: Task::ready(()),
        }
    }

    fn look_out(cx: &mut Context<Self>) -> Task<()> {
        let starting = look_out(cx);
        let a_while = cx.background_executor().timer(LOOKED_A_WHILE);

        cx.spawn(async move |this, cx| {
            let lookout = match starting.await {
                Ok(lookout) => lookout,

                Err(problem) => {
                    tell(&problem);

                    let _the_form_may_be_gone = this.update(cx, |form, cx| {
                        form.search = Search::Impossible;
                        cx.notify();
                    });

                    return;
                }
            };

            let waiting = cx.spawn({
                let this = this.clone();

                async move |cx| {
                    a_while.await;

                    let _the_form_may_be_gone = this.update(cx, Self::has_looked_a_while);
                }
            });

            while let Some(sighting) = lookout.next().await {
                let noted = this.update(cx, |form, cx| form.sees(&sighting, cx));

                if noted.is_err() {
                    return;
                }
            }

            waiting.await;
        })
    }

    fn sees(&mut self, sighting: &Sighting, cx: &mut Context<Self>) {
        if let Search::UnderWay { nearby, .. } = &mut self.search {
            match sighting {
                Sighting::Appears(announced) => nearby.appears(announced),
                Sighting::Leaves(id) => nearby.leaves(id),
            }

            self.desk
                .update(cx, |desk, cx| desk.learn_announced(nearby, cx));
            cx.notify();
        }
    }

    fn has_looked_a_while(&mut self, cx: &mut Context<Self>) {
        if let Search::UnderWay {
            has_looked_a_while, ..
        } = &mut self.search
        {
            *has_looked_a_while = true;
            cx.notify();
        }
    }

    fn pick(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.address
            .update(cx, |field, cx| field.set_text(address.to_owned(), cx));
        self.changed(cx);
        window.focus(&self.address.focus_handle(cx), cx);
        self.submit(window, cx);
    }

    fn use_the_new_address(&mut self, moved: MovedPrinter, cx: &mut Context<Self>) {
        self.desk
            .update(cx, |desk, cx| desk.use_the_new_address(moved, cx));
        cx.emit(AddingEvent::Added);
    }

    fn found(&self, cx: &Context<Self>) -> Option<Found> {
        let Search::UnderWay {
            nearby,
            has_looked_a_while,
        } = &self.search
        else {
            return None;
        };
        let desk = self.desk.read(cx);
        let form = cx.entity();
        let moving = form.clone();

        let moved = desk
            .printers()
            .iter()
            .filter_map(|saved| desk.where_now(saved, nearby))
            .collect::<Vec<_>>();
        let printers = nearby.printers().into_iter().map(|printer| {
            let address = printer.address.parse::<Address>().ok();
            let known = match moved
                .iter()
                .find(|moved| Some(&moved.to) == address.as_ref())
            {
                Some(moved) => Known::Moved(moved.clone()),

                None if address.is_some_and(|address| desk.is_known(&address).is_some()) => {
                    Known::Added
                }

                None => Known::No,
            };

            FoundPrinter {
                printer: printer.clone(),
                known,
            }
        });

        Some(Found::new(
            printers.collect(),
            *has_looked_a_while,
            move |address, window, cx| form.update(cx, |form, cx| form.pick(address, window, cx)),
            move |moved, _, cx| {
                moving.update(cx, |form, cx| form.use_the_new_address(moved.clone(), cx));
            },
        ))
    }

    fn typed_address(&self, cx: &App) -> Option<Address> {
        self.address.read(cx).text().parse().ok()
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let typed = self.typed_address(cx);

        self.key
            .take_if(|lock| Some(&lock.address) != typed.as_ref());
        self.pass
            .take_if(|(address, _)| Some(&*address) != typed.as_ref());
        self.authorities
            .take_if(|(address, _)| Some(&*address) != typed.as_ref());
        self.picking = Task::ready(());
        self.state = State::Asking;
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Checking { .. }) {
            return;
        }

        self.picking = Task::ready(());

        self.state = match self.typed_address(cx) {
            None => State::Mistyped(NOT_AN_ADDRESS.to_owned()),

            Some(address) => match self.desk.read(cx).is_known(&address) {
                Some(known) => {
                    State::Mistyped(format!("{} is already at this address.", known.name))
                }

                None => match self.key_for(&address, cx) {
                    Ok(credential) => self.checking(address, credential, window, cx),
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
        &self,
        address: Address,
        credential: Option<Credential>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> State {
        let pass = self.pass_for(&address);
        let destination = Destination {
            outside: pass.is_some().then(|| address.clone()),
            pass,
            credential,
            authorities: self.authorities_for(&address),
            ..Destination::at(address.clone())
        };

        State::Checking {
            _check: cx.spawn_in(window, async move |this, cx| {
                let verdict = check(destination, cx).await;

                let _the_form_may_be_gone = this.update_in(cx, |form, window, cx| {
                    form.took(address, verdict, window, cx);
                });
            }),
        }
    }

    fn pass_for(&self, address: &Address) -> Option<CloudflarePass> {
        self.pass
            .as_ref()
            .filter(|(signed_in_at, _)| signed_in_at == address)
            .map(|(_, pass)| pass.clone())
    }

    fn authorities_for(&self, address: &Address) -> Authorities {
        self.authorities
            .as_ref()
            .filter(|(vouched_for, _)| vouched_for == address)
            .map_or_default(|(_, authorities)| authorities.clone())
    }

    fn choose_an_authority(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let State::SetBack { address, .. } = &self.state else {
            return;
        };
        let address = address.clone();
        let picked = pick_authorities(cx);

        self.picking = cx.spawn_in(window, async move |this, cx| {
            let Some(found) = picked.await else {
                return;
            };

            let _the_form_may_be_gone = this.update_in(cx, |form, window, cx| {
                if form.typed_address(cx).as_ref() != Some(&address) {
                    return;
                }

                match found {
                    Ok(authorities) => {
                        form.authorities = Some((address, authorities));
                        form.submit(window, cx);
                    }

                    Err(words) => {
                        form.authorities = None;
                        form.set_back(
                            address,
                            Icon::Warning,
                            words,
                            OWN_AUTHORITY,
                            Remedy::ChooseAuthority,
                        );
                        cx.notify();
                    }
                }
            });
        });
    }

    fn sign_in_at_cloudflare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let State::SetBack { address, .. } = &self.state else {
            return;
        };
        let address = address.clone();

        let signing_in = cx.new(|cx| SigningInAway::new(address.clone(), cx));

        cx.subscribe_in(&signing_in, window, move |adding, _, event, window, cx| {
            adding.signing_in = None;
            adding.state = State::Asking;
            window.focus(&adding.address.focus_handle(cx), cx);

            if let CloudflareEvent::SignedIn(pass) = event {
                adding.pass = Some((address.clone(), pass.clone()));
                adding.submit(window, cx);
            }

            cx.notify();
        })
        .detach();
        window.focus(&signing_in.focus_handle(cx), cx);
        self.signing_in = Some(signing_in);
        cx.notify();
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
            } => {
                let is_outside = self.pass_for(&address).is_some();

                self.add(address, is_outside, hostname, credential, cx);
            }

            Verdict::WantsAKey { rejection } => {
                let words = rejection.map_or_else(
                    || format!("{}. {}", SigningIn::HEADLINE, SigningIn::WANTED),
                    |rejection| rejection.sentence(),
                );

                self.ask_for_a_key(&address, window, cx);
                self.set_back(address, Icon::Key, words, "", Remedy::None);
            }

            Verdict::TurnsAway { words } => {
                let words = format!("{address} answers, but refuses: {words}");

                self.set_back(address, Icon::Warning, words, KEEPS_KNOCKING, Remedy::None);
            }

            Verdict::OutOfReach(problem) => {
                if problem.is_answered_by_signing_in() {
                    let words = format::sentence(&problem.to_string());

                    self.pass = None;
                    self.set_back(address, Icon::Key, words, "", Remedy::SignIn);
                } else if matches!(*problem, LinkError::AuthorityUnknown(_)) {
                    let was_one_chosen = self.authorities.take().is_some();
                    let words = if was_one_chosen {
                        format!(
                            "The certificate of {address} does not come from the authority chosen."
                        )
                    } else {
                        format!(
                            "The certificate of {address} comes from an authority that is not \
                             known here."
                        )
                    };

                    self.set_back(
                        address,
                        Icon::Warning,
                        words,
                        OWN_AUTHORITY,
                        Remedy::ChooseAuthority,
                    );
                } else {
                    let advice = match *problem {
                        LinkError::Unauthorised(_) => GUARDED_BY_ANOTHER,
                        _ => KEEPS_KNOCKING,
                    };
                    let words = format::sentence(&problem.to_string());

                    self.set_back(address, Icon::Unplugged, words, advice, Remedy::None);
                }
            }
        }

        cx.notify();
    }

    fn set_back(
        &mut self,
        address: Address,
        icon: Icon,
        words: String,
        advice: &'static str,
        remedy: Remedy,
    ) {
        self.state = State::SetBack {
            address,
            icon,
            words,
            advice,
            remedy,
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
        is_outside: bool,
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

        let added = NewPrinter {
            name,
            is_outside,
            credential,
            pass: self.pass_for(&address),
            authorities: if is_outside {
                Authorities::default()
            } else {
                self.authorities_for(&address)
            },
            address,
        };

        self.desk.update(cx, |desk, cx| {
            desk.add(added, cx);

            if let Search::UnderWay { nearby, .. } = &self.search {
                desk.learn_announced(nearby, cx);
            }
        });
        cx.emit(AddingEvent::Added);
    }

    fn add_unreached(&mut self, cx: &mut Context<Self>) {
        if let State::SetBack {
            address, remedy, ..
        } = &self.state
        {
            self.add(address.clone(), *remedy == Remedy::SignIn, None, None, cx);
        }
    }

    #[cfg(test)]
    pub fn setback_words(&self) -> Option<&str> {
        match &self.state {
            State::SetBack { words, .. } => Some(words),
            State::Asking | State::Mistyped(_) | State::Checking { .. } => None,
        }
    }

    #[cfg(test)]
    pub fn typed(&self, cx: &App) -> (String, String) {
        (
            self.address.read(cx).text().to_owned(),
            self.name.read(cx).text().to_owned(),
        )
    }

    fn remedy_button(&self, cx: &Context<Self>) -> Option<Button> {
        let acting = cx.entity();

        match self.state {
            State::SetBack {
                remedy: Remedy::SignIn,
                ..
            } => Some(
                Button::new("sign-in-at-cloudflare", CloudflareSignIn::SIGN_IN)
                    .icon(Icon::Key)
                    .look(Look::Primary)
                    .on_press(move |window, cx| {
                        acting.update(cx, |form, cx| form.sign_in_at_cloudflare(window, cx));
                    }),
            ),

            State::SetBack {
                remedy: Remedy::ChooseAuthority,
                ..
            } => Some(
                Button::new("choose-authority", CHOOSE_AUTHORITY)
                    .look(Look::Primary)
                    .on_press(move |window, cx| {
                        acting.update(cx, |form, cx| form.choose_an_authority(window, cx));
                    }),
            ),

            State::Asking
            | State::Checking { .. }
            | State::Mistyped(_)
            | State::SetBack {
                remedy: Remedy::None,
                ..
            } => None,
        }
    }
}

impl Render for Adding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(signing_in) = &self.signing_in {
            return div().child(signing_in.clone());
        }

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
        let remedy = self.remedy_button(cx);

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
        .look(if remedy.is_some() {
            Look::Plain
        } else {
            Look::Primary
        })
        .busy(is_checking)
        .on_press(move |window, cx| {
            submitted.update(cx, |form, cx| form.submit(window, cx));
        });

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(self.found(cx))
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
                    .child(check)
                    .children(remedy),
            )
    }
}
