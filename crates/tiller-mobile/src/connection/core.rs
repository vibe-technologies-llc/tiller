use std::{sync::Arc, time::Duration};

use parking_lot::Mutex;
use tiller_client::{
    Action, CallError, CallId, Likeness, Notice, Notices, Offer, Question, Session, SessionError,
    SessionOptions, Ticket,
};
use tiller_link::{Address, Link, LinkError, LinkOptions, Standing};
use tiller_protocol::calls::printer::Acknowledged;

use super::{
    bell::Bell,
    clock::since_the_epoch,
    desk::{Desk, Press},
    run::Run,
    view::View,
};
use crate::{MobileError, Pressed, PrinterAction, ShownNotice};

pub struct Core {
    pub name: String,
    pub address: Address,
    pub bell: Bell,
    likeness: Option<Likeness>,
    options: SessionOptions,
    opening: Mutex<()>,
    line: Mutex<Option<Line>>,
    notices: Mutex<Notices>,
}

struct Line {
    run: Arc<Run>,
    is_open: bool,
}

impl Core {
    pub fn new(
        name: String,
        address: Address,
        likeness: Option<Likeness>,
        options: SessionOptions,
    ) -> Self {
        Self {
            name,
            address,
            likeness,
            options,
            bell: Bell::default(),
            opening: Mutex::default(),
            line: Mutex::default(),
            notices: Mutex::default(),
        }
    }

    pub fn connect(self: &Arc<Self>) -> Result<(), MobileError> {
        let _one_at_a_time = self.opening.lock();

        if self.line.lock().as_ref().is_some_and(|line| line.is_open) {
            return Ok(());
        }

        let session = SessionOptions {
            remembered: self
                .run()
                .and_then(|before| before.link.read(Session::remember)),
            ..self.options.clone()
        };
        let started = Link::start(LinkOptions {
            likeness: self.likeness(),
            ..LinkOptions::new(self.address.clone(), session)
        })
        .map_err(MobileError::LinkNotStarted)?;
        let run = Run::follow(self, started)?;

        let mut line = self.line.lock();

        *line = Some(Line { run, is_open: true });
        self.bell.open();

        Ok(())
    }

    pub fn disconnect(&self) {
        let run = self.shut();

        if let Some(run) = run {
            run.close_and_wait();
        }

        self.bell.wait_until_silent();
    }

    pub fn leave(&self) {
        if let Some(run) = self.shut() {
            run.link.close();
        }

        self.bell.end();
    }

    pub fn likeness(&self) -> Option<Likeness> {
        match self.run() {
            Some(run) => run.link.likeness(),
            None => self.likeness.clone(),
        }
    }

    pub fn it_is_the_same_printer(&self) {
        let Some(run) = self.run() else {
            return;
        };

        let standing = run.link.standing();
        let met = standing.problem().and_then(LinkError::stranger);

        if let Some((_, stranger)) = met {
            run.link.take_likeness(stranger.seen.clone());
            self.bell.nudge();
        }
    }

    pub fn check_now(&self) {
        if let Some(run) = self.run() {
            run.link.check_now();
        }
    }

    pub fn look<T>(&self, look: impl FnOnce(&View) -> T) -> T {
        let now = since_the_epoch();

        let Some(run) = self.run() else {
            return look(&View {
                session: &Session::new(self.options.clone()),
                standing: &Standing::Closed,
                name: &self.name,
                now,
                desk: &Desk::default(),
            });
        };
        let desk = run.desk.lock();

        run.link.read_with_standing(|session, standing| {
            look(&View {
                session,
                standing,
                name: &self.name,
                now,
                desk: &desk,
            })
        })
    }

    pub fn let_go_of_what_has_settled(&self) -> Option<Duration> {
        self.run()?.desk.lock().settle(since_the_epoch())
    }

    pub fn emergency_stop(&self) -> Pressed {
        let run = self.run();
        let sent = run
            .as_ref()
            .ok_or(SessionError::NotConnected)
            .and_then(|run| run.link.emergency_stop());
        let press = Press {
            label: Action::EmergencyStop.label(),
            action: Some(Action::EmergencyStop),
            tuned: None,
        };

        self.keep(run.as_deref(), press, sent)
    }

    pub fn press(
        &self,
        pressed: PrinterAction,
        agreed_to: Option<&Question>,
    ) -> Result<Pressed, MobileError> {
        let tuned = pressed.tuned();
        let action = Action::try_from(pressed)?;

        if action == Action::EmergencyStop {
            return Ok(self.emergency_stop());
        }

        let run = self.run();
        let sent = run
            .as_ref()
            .ok_or(SessionError::NotConnected)
            .and_then(|run| run.link.press(&action, agreed_to));

        if let Err(SessionError::NotAgreedTo(question)) = sent {
            return Ok(Pressed::Asks {
                question: question.into(),
            });
        }

        let press = Press {
            label: action.label(),
            action: Some(action),
            tuned,
        };

        Ok(self.keep(run.as_deref(), press, sent))
    }

    pub fn send_typed(&self, text: &str) -> Pressed {
        let run = self.run();
        let sent = run
            .as_ref()
            .ok_or(SessionError::NotConnected)
            .and_then(|run| run.link.send_typed(text));
        let press = Press {
            label: Notice::label_of_typed(text),
            action: None,
            tuned: None,
        };

        self.keep(run.as_deref(), press, sent)
    }

    pub fn offer(&self, action: &Action) -> Offer {
        self.look(|view| view.session.offer(action))
    }

    pub fn notices(&self) -> Vec<ShownNotice> {
        self.notices.lock().told().iter().map(Into::into).collect()
    }

    pub fn dismiss(&self, notice: u32) {
        self.notices.lock().dismiss(notice);
        self.bell.nudge();
    }

    pub fn settle(&self, run: &Run, call: CallId, problem: Option<&CallError>) {
        let answered = run
            .desk
            .lock()
            .answered(call, problem.is_none(), since_the_epoch());

        if let Some((press, problem)) = answered.zip(problem) {
            self.tell(Notice::of_a_problem(&press.label, problem));
        }
    }

    fn keep(
        &self,
        run: Option<&Run>,
        press: Press,
        sent: Result<Ticket<Acknowledged>, SessionError>,
    ) -> Pressed {
        let ticket = match sent {
            Ok(ticket) => ticket,

            Err(problem) => {
                let notice = Notice::not_sent(&press.label, &problem);
                let reason = notice.words.clone();

                self.tell(notice);

                return Pressed::Refused { reason };
            }
        };

        if let Some(run) = run {
            run.desk.lock().sent(ticket.id(), press);

            if let Some(outcome) = ticket.outcome() {
                self.settle(run, ticket.id(), outcome.as_ref().err());
            }
        }

        self.bell.nudge();
        Pressed::Sent
    }

    fn tell(&self, notice: Notice) {
        self.notices.lock().tell(notice);
        self.bell.nudge();
    }

    fn run(&self) -> Option<Arc<Run>> {
        self.line.lock().as_ref().map(|line| Arc::clone(&line.run))
    }

    fn shut(&self) -> Option<Arc<Run>> {
        let mut line = self.line.lock();

        self.bell.shut();

        line.as_mut().map(|line| {
            line.is_open = false;
            Arc::clone(&line.run)
        })
    }
}
