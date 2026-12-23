mod feed;
mod watch;

use std::collections::HashMap;

use async_channel::{Receiver, Sender};
use gpui::{Context, EventEmitter, Task};
use tiller_client::{
    Action, CallId, Changes, Credential, Notice, Offer, Reach, Session, SessionError,
    SessionOptions, Ticket,
};
use tiller_link::{Address, Link, LinkError, LinkOptions, Standing, Updates};
use tiller_protocol::calls::{printer::Acknowledged, server::ClientKind};

pub use self::{feed::Feed, watch::Watch};

pub struct Connection {
    address: Address,
    link: Link,
    standing: Standing,
    pressed: HashMap<CallId, Pressed>,
    _following: Task<()>,
}

pub struct Heard(pub Changes);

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

impl EventEmitter<Notice> for Connection {}

impl Connection {
    pub fn new((link, updates): (Link, Updates), address: Address, cx: &mut Context<Self>) -> Self {
        let following = cx.spawn(async move |this, cx| {
            while let Some(news) = updates.next().await {
                let taken = this.update(cx, |connection, cx| {
                    if let Some(standing) = news.standing {
                        connection.standing = standing;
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
            address,
            standing: link.standing(),
            link,
            pressed: HashMap::new(),
            _following: following,
        }
    }

    pub fn address(&self) -> &Address {
        &self.address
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

pub fn open_a_link(
    address: &Address,
    credential: Option<Credential>,
) -> Result<(Link, Updates), LinkError> {
    let mut session = SessionOptions::new("tiller", env!("CARGO_PKG_VERSION"), ClientKind::Desktop);

    session.credential = credential;
    Link::start(LinkOptions::new(address.clone(), session))
}
