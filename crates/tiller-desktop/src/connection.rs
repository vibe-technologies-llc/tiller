mod feed;
mod watch;

use std::collections::HashMap;

use async_channel::{Receiver, Sender};
use gpui::{Context, EventEmitter, Task};
use tiller_client::{
    Action, CallId, Changes, CloudflarePass, CommandLine, Credential, Likeness, Notice, Offer,
    Place, Reach, Session, SessionError, SessionOptions, Ticket,
};
use tiller_link::{Address, Link, LinkError, LinkOptions, PassNews, Standing, Updates};
use tiller_protocol::{
    Secret,
    calls::{printer::Acknowledged, server::ClientKind},
};

pub use self::{feed::Feed, watch::Watch};
use crate::preferences::SavedPrinter;

pub struct Connection {
    address: Address,
    at_home: Option<Address>,
    outside: Option<Address>,
    link: Link,
    standing: Standing,
    pressed: HashMap<CallId, Pressed>,
    _following: Task<()>,
}

pub struct Heard(pub Changes);

pub struct Moved;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Refused,
}

pub type Answer = Receiver<Outcome>;

struct Pressed {
    label: String,
    told: Sender<Outcome>,
}

impl EventEmitter<Heard> for Connection {}

impl EventEmitter<Moved> for Connection {}

impl EventEmitter<PassNews> for Connection {}

impl EventEmitter<Notice> for Connection {}

impl Connection {
    pub fn new(
        (link, updates): (Link, Updates),
        printer: &SavedPrinter,
        cx: &mut Context<Self>,
    ) -> Self {
        let following = cx.spawn(async move |this, cx| {
            while let Some(news) = updates.next().await {
                let taken = this.update(cx, |connection, cx| {
                    if let Some(standing) = news.standing {
                        connection.standing = standing;
                        cx.emit(Moved);
                        cx.notify();
                    }

                    if let Some(pass) = news.pass {
                        cx.emit(pass);
                        cx.notify();
                    }

                    if !news.changes.is_empty() {
                        connection.take(news.changes, cx);
                    }
                });

                if taken.is_err() {
                    return;
                }
            }
        });

        Self {
            address: printer.address.0.clone(),
            at_home: printer.at_home().cloned(),
            outside: printer.outside().cloned(),
            standing: link.standing(),
            link,
            pressed: HashMap::new(),
            _following: following,
        }
    }

    pub fn address(&self) -> &Address {
        &self.address
    }

    pub fn place(&self) -> Option<Place> {
        self.standing.place()
    }

    pub fn leads_outside(&self) -> bool {
        self.outside.is_some()
    }

    pub fn is_answering_at(&self) -> (&Address, Option<Secret>) {
        match (self.place(), &self.outside, &self.at_home) {
            (Some(Place::Away), Some(away), _) => {
                let pass = self
                    .pass()
                    .filter(|_| away.is_protected_on_the_way())
                    .map(|pass| pass.token().clone());

                (away, pass)
            }

            (_, _, Some(home)) => (home, None),
            (_, _, None) => (&self.address, None),
        }
    }

    pub fn pass(&self) -> Option<CloudflarePass> {
        self.link.pass()
    }

    pub fn take_pass(&self, pass: Option<CloudflarePass>) {
        self.link.take_pass(pass);
    }

    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    pub fn read<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        self.link.read(look)
    }

    pub fn offer(&self, action: &Action) -> Offer {
        self.read(|session| session.offer(action))
    }

    pub fn press(&mut self, action: &Action, cx: &mut Context<Self>) -> Option<Answer> {
        let sent = self.link.press(action);

        self.await_the_answer(action.label(), sent, cx)
    }

    pub fn send_typed(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let sent = self.link.send_typed(text);

        if let Err(problem) = &sent {
            cx.emit(Notice::not_sent(CommandLine::LABEL, problem));
        }

        sent.is_ok()
    }

    pub fn emergency_stop(&mut self, cx: &mut Context<Self>) -> Option<Answer> {
        let sent = self.link.emergency_stop();

        self.await_the_answer(Action::EmergencyStop.label(), sent, cx)
    }

    pub fn sign_in(&self, credential: Credential) {
        self.link.sign_in(credential);
    }

    pub fn sign_out(&self) -> Result<(), SessionError> {
        self.link.sign_out()
    }

    pub fn read_prints(&self, reach: Reach) {
        self.link.read_prints(reach);
    }

    pub fn read_prints_again(&self) {
        self.link.read_prints_again();
    }

    pub fn look_up_print(&self, id: &str) {
        self.link.look_up_print(id);
    }

    pub fn check_now(&self) {
        self.link.check_now();
    }

    pub fn close_and_wait(&self) {
        self.link.close_and_wait();
    }

    fn await_the_answer(
        &mut self,
        label: String,
        sent: Result<Ticket<Acknowledged>, SessionError>,
        cx: &mut Context<Self>,
    ) -> Option<Answer> {
        match sent {
            Ok(ticket) => {
                let (told, answer) = async_channel::bounded(1);

                self.pressed.insert(ticket.id(), Pressed { label, told });
                Some(answer)
            }

            Err(problem) => {
                cx.emit(Notice::not_sent(&label, &problem));
                None
            }
        }
    }

    fn take(&mut self, changes: Changes, cx: &mut Context<Self>) {
        for answer in &changes.answers {
            let Some(pressed) = self.pressed.remove(&answer.call) else {
                continue;
            };

            let outcome = match &answer.problem {
                Some(problem) => {
                    cx.emit(Notice::of_a_problem(&pressed.label, problem));
                    Outcome::Refused
                }

                None => Outcome::Done,
            };

            let _nobody_may_be_waiting = pressed.told.try_send(outcome);
        }

        cx.emit(Heard(changes));
    }
}

#[derive(Clone, Debug)]
pub struct Destination {
    pub address: Address,
    pub outside: Option<Address>,
    pub pass: Option<CloudflarePass>,
    pub likeness: Option<Likeness>,
    pub credential: Option<Credential>,
}

impl Destination {
    pub fn at(address: Address) -> Self {
        Self {
            address,
            outside: None,
            pass: None,
            likeness: None,
            credential: None,
        }
    }

    pub fn of(printer: &SavedPrinter) -> Self {
        let address = printer.at_home().unwrap_or(&printer.address.0);

        Self {
            outside: printer.outside().cloned(),
            likeness: printer.likeness.clone(),
            ..Self::at(address.clone())
        }
    }

    pub fn open(self) -> Result<(Link, Updates), LinkError> {
        let mut session =
            SessionOptions::new("tiller", env!("CARGO_PKG_VERSION"), ClientKind::Desktop);

        session.credential = self.credential;
        session.learns_the_ways = true;

        Link::start(LinkOptions {
            away: self.outside,
            pass: self.pass,
            likeness: self.likeness,
            ..LinkOptions::new(self.address, session)
        })
    }
}
