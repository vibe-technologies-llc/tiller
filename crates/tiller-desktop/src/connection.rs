mod feed;
mod watch;

use std::collections::HashMap;

use async_channel::{Receiver, Sender};
use gpui::{Context, EventEmitter, Task};
use tiller_client::{
    Action, CallError, CallId, Changes, CloudflarePass, CommandLine, Credential, Depth, Editor,
    EditorWork, FilePath, FilmProbe, LightsEdit, LightsSubject, Likeness, Notice, Place,
    PriceChange, Question, Reach, Session, SessionError, SessionOptions, SetupHint, Stranger,
    Ticket,
};
use tiller_link::{
    Address, Authorities, Link, LinkError, LinkOptions, PassNews, Standing, Updates, Vouching,
};
use tiller_protocol::{
    Call, Secret,
    calls::{macros::SetupStep, printer::Acknowledged, server::ClientKind},
};

pub use self::{feed::Feed, watch::Watch};
use crate::preferences::SavedPrinter;

pub struct Connection {
    address: Address,
    at_home: Option<Address>,
    outside: Option<Address>,
    vouching: Vouching,
    link: Link,
    standing: Standing,
    pressed: HashMap<CallId, Pressed>,
    asked: HashMap<CallId, Sender<()>>,
    _following: Task<()>,
}

pub struct Heard(pub Changes);

pub struct News(pub Notice);

pub struct Moved;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Refused,
}

pub type Answer = Receiver<Outcome>;

pub enum Press {
    Sent(Answer),
    Asks(Question),
    Refused,
}

pub struct Asked<R> {
    ticket: Ticket<R>,
    answered: Receiver<()>,
}

struct Pressed {
    label: String,
    told: Sender<Outcome>,
}

impl<R: Clone> Asked<R> {
    pub async fn answer(self) -> Result<R, CallError> {
        let _a_link_that_is_gone_answers_nothing = self.answered.recv().await;

        self.ticket
            .outcome()
            .cloned()
            .unwrap_or(Err(CallError::Lost))
    }
}

impl EventEmitter<Heard> for Connection {}

impl EventEmitter<Moved> for Connection {}

impl EventEmitter<PassNews> for Connection {}

impl EventEmitter<Notice> for Connection {}

impl EventEmitter<News> for Connection {}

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
            vouching: printer.at_home().map_or_else(Vouching::default, |home| {
                Vouching::at_home(home.clone(), printer.authorities().unwrap_or_default())
            }),
            standing: link.standing(),
            link,
            pressed: HashMap::new(),
            asked: HashMap::new(),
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

    pub fn vouching(&self) -> Vouching {
        self.vouching.clone()
    }

    pub fn pass(&self) -> Option<CloudflarePass> {
        self.link.pass()
    }

    pub fn take_pass(&self, pass: Option<CloudflarePass>) {
        self.link.take_pass(pass);
    }

    pub fn likeness(&self) -> Option<Likeness> {
        self.link.likeness()
    }

    pub fn take_likeness(&self, likeness: Likeness) {
        self.link.take_likeness(likeness);
    }

    pub fn stranger(&self) -> Option<(&Address, &Stranger)> {
        self.standing.problem().and_then(LinkError::stranger)
    }

    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    pub fn read<T>(&self, look: impl FnOnce(&Session) -> T) -> T {
        self.link.read(look)
    }

    pub fn press(&mut self, action: &Action, cx: &mut Context<Self>) -> Option<Answer> {
        let sent = self.link.press(action, None);

        self.await_the_answer(action.label(), sent, cx)
    }

    pub fn press_as_agreed(
        &mut self,
        action: &Action,
        agreed_to: Option<&Question>,
        cx: &mut Context<Self>,
    ) -> Press {
        match self.link.press(action, agreed_to) {
            Err(SessionError::NotAgreedTo(question)) => Press::Asks(question),

            sent => self
                .await_the_answer(action.label(), sent, cx)
                .map_or(Press::Refused, Press::Sent),
        }
    }

    pub fn send_typed(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let sent = self.link.send_typed(text);

        if let Err(problem) = &sent {
            cx.emit(Notice::not_sent(CommandLine::LABEL, problem));
        }

        sent.is_ok()
    }

    pub fn credential(&self) -> Option<Credential> {
        self.read(|session| session.credential().cloned())
    }

    pub fn ask<C: Call>(&mut self, call: &C) -> Result<Asked<C::Reply>, SessionError>
    where
        C::Reply: Send + Sync + 'static,
    {
        let ticket = self.link.call(call)?;

        Ok(self.note(ticket))
    }

    pub fn press_and_listen(
        &mut self,
        action: &Action,
        agreed_to: Option<&Question>,
        cx: &mut Context<Self>,
    ) -> Result<Asked<Acknowledged>, SessionError> {
        let sent = self.link.press(action, agreed_to);

        self.listen(action.label(), sent, cx)
    }

    pub fn send_typed_and_listen(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<Asked<Acknowledged>, SessionError> {
        let sent = self.link.send_typed(text);

        self.listen(Notice::label_of_typed(text), sent, cx)
    }

    fn listen(
        &mut self,
        label: String,
        sent: Result<Ticket<Acknowledged>, SessionError>,
        cx: &mut Context<Self>,
    ) -> Result<Asked<Acknowledged>, SessionError> {
        let ticket = sent?;

        self.await_the_answer(label, Ok(ticket.clone()), cx);

        Ok(self.note(ticket))
    }

    fn note<R>(&mut self, ticket: Ticket<R>) -> Asked<R> {
        let (told, answered) = async_channel::bounded(1);

        self.asked.insert(ticket.id(), told);

        Asked { ticket, answered }
    }

    pub fn stop_and_listen(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<Asked<Acknowledged>, SessionError> {
        let sent = self.link.emergency_stop();

        self.listen(Action::EmergencyStop.label(), sent, cx)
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

    pub fn read_everything(&self) {
        self.link.read_everything();
    }

    pub fn read_the_overview_only(&self) {
        self.link.read_the_overview_only();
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

    pub fn read_files(&self, folder: &FilePath, depth: Depth) {
        self.link.read_files(folder, depth);
    }

    pub fn look_into_folder(&self, folder: &FilePath, depth: Depth) {
        self.link.look_into_folder(folder, depth);
    }

    pub fn read_files_again(&self) {
        self.link.read_files_again();
    }

    pub fn go_on_editing(&self, editor: &mut Editor) -> EditorWork {
        self.link.go_on_editing(editor)
    }

    pub fn read_check(&self, file: &FilePath) {
        self.link.read_check(file);
    }

    pub fn read_queue(&self) {
        self.link.read_queue();
    }

    pub fn read_queue_again(&self) {
        self.link.read_queue_again();
    }

    pub fn read_setup(&self) {
        self.link.read_setup();
    }

    pub fn read_setup_again(&self) {
        self.link.read_setup_again();
    }

    pub fn read_computer(&self) {
        self.link.read_computer();
    }

    pub fn read_computer_again(&self) {
        self.link.read_computer_again();
    }

    pub fn look_for_devices_again(&self) {
        self.link.look_for_devices_again();
    }

    pub fn tick_a_step(&self, step: &SetupStep, is_on: bool) {
        self.link.tick_a_step(step, is_on);
    }

    pub fn put_the_setup_aside(&mut self, cx: &mut Context<Self>) -> Option<Answer> {
        let sent = self.link.put_the_setup_aside();

        self.await_the_answer(SetupHint::PUTTING_ASIDE.to_owned(), sent, cx)
    }

    pub fn read_cameras(&self) {
        self.link.read_cameras();
    }

    pub fn read_for_the_switcher(&self) {
        self.link.read_for_the_switcher();
    }

    pub fn read_cameras_again(&self) {
        self.link.read_cameras_again();
    }

    pub fn read_lights(&self) {
        self.link.read_lights();
    }

    pub fn read_lights_again(&self) {
        self.link.read_lights_again();
    }

    pub fn open_the_lights(&self, subject: &LightsSubject) {
        self.link.open_the_lights(subject);
    }

    pub fn edit_the_lights(&self, edit: LightsEdit) {
        self.link.edit_the_lights(edit);
    }

    pub fn close_the_lights(&self) {
        self.link.close_the_lights();
    }

    pub fn leave_the_lights(&self) {
        self.link.leave_the_lights();
    }

    pub fn read_spools(&self) {
        self.link.read_spools();
    }

    pub fn read_spools_again(&self) {
        self.link.read_spools_again();
    }

    pub fn open_the_spool_list(&self) {
        self.link.open_the_spool_list();
    }

    pub fn close_the_spool_list(&self) {
        self.link.close_the_spool_list();
    }

    pub fn set_up_a_camera(&self, uid: &str) {
        self.link.set_up_a_camera(uid);
    }

    pub fn leave_the_camera_settings(&self) {
        self.link.leave_the_camera_settings();
    }

    pub fn try_the_encoders_again(&self) {
        self.link.try_the_encoders_again();
    }

    pub fn read_timelapse(&self) {
        self.link.read_timelapse();
    }

    pub fn read_timelapse_again(&self) {
        self.link.read_timelapse_again();
    }

    pub fn read_updates(&self) {
        self.link.read_updates();
    }

    pub fn read_updates_again(&self) {
        self.link.read_updates_again();
    }

    pub fn film_was_measured(&self, probe: FilmProbe) {
        self.link.film_was_measured(probe);
    }

    pub fn read_receivers(&self) {
        self.link.read_receivers();
    }

    pub fn read_receivers_again(&self) {
        self.link.read_receivers_again();
    }

    pub fn forget_the_code(&self) {
        self.link.forget_the_code();
    }

    pub fn read_settings(&self) {
        self.link.read_settings();
    }

    pub fn look_for_presets_elsewhere(&self) {
        self.link.look_for_presets_elsewhere();
    }

    pub fn read_prices(&self) {
        self.link.read_prices();
    }

    pub fn change_prices(
        &mut self,
        change: &PriceChange,
        cx: &mut Context<Self>,
    ) -> Option<Answer> {
        let sent = self.link.change_prices(change);

        self.await_the_answer(change.label(), sent, cx)
    }

    pub fn check_now(&self) {
        self.link.check_now();
        self.link.read_prices();
        self.link.read_settings();
        self.link.look_at_the_queue_again();
        self.link.look_at_the_setup_again();
        self.link.look_at_the_computer_again();
        self.link.look_at_the_timelapse_again();
        self.link.look_at_the_updates_again();
        self.link.look_at_the_cameras_again();
        self.link.look_at_the_spools_again();
        self.link.look_at_the_lights_again();
    }

    pub fn close(&self) {
        self.link.close();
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
            if let Some(told) = self.asked.remove(&answer.call) {
                let _nobody_may_be_waiting = told.try_send(());
            }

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

        for news in &changes.told {
            cx.emit(News(news.clone()));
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
    pub dashboard: Option<String>,
    pub authorities: Authorities,
}

impl Destination {
    pub fn at(address: Address) -> Self {
        Self {
            address,
            outside: None,
            pass: None,
            likeness: None,
            credential: None,
            dashboard: None,
            authorities: Authorities::default(),
        }
    }

    pub fn of(printer: &SavedPrinter) -> Self {
        let address = printer.at_home().unwrap_or(&printer.address.0);

        Self {
            outside: printer.outside().cloned(),
            likeness: printer.likeness.clone(),
            dashboard: printer.dashboard.clone(),
            authorities: printer.authorities().unwrap_or_default(),
            ..Self::at(address.clone())
        }
    }

    pub fn open(self) -> Result<(Link, Updates), LinkError> {
        self.connect(false)
    }

    pub fn watch(self) -> Result<(Link, Updates), LinkError> {
        self.connect(true)
    }

    fn connect(self, overview_only: bool) -> Result<(Link, Updates), LinkError> {
        let mut session =
            SessionOptions::new("tiller", env!("CARGO_PKG_VERSION"), ClientKind::Desktop);

        session.credential = self.credential;
        session.learns_the_ways = true;
        session.overview_only = overview_only;
        session.reads_the_settings = !overview_only;
        session.dashboard_as_seen = self.dashboard;

        Link::start(LinkOptions {
            away: self.outside,
            pass: self.pass,
            likeness: self.likeness,
            authorities: self.authorities,
            ..LinkOptions::new(self.address, session)
        })
    }
}
