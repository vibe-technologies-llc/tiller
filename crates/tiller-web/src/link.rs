mod door;
mod feeds;
mod keeper;
mod pass;
mod remote;
mod socket;

use std::{collections::HashMap, time::Duration};

use leptos::{prelude::*, task::spawn_local};
use tiller_client::{
    Action, Answer, CallId, CommandLine, Credential, Depth, Editor, EditorWork, FilePath,
    FilmProbe, LightsEdit, LightsSubject, LoginWall, Notice, Phase, PriceChange, Question, Reach,
    Session, SessionError, SessionOptions, SetupHint, SigningIn, Switcher, Ticket, Topic, Units,
};
use tiller_protocol::{
    Call, Secret, WEBSOCKET_PATH,
    calls::{
        access::GetOneShotToken,
        macros::SetupStep,
        printer::Acknowledged,
        server::{ClientKind, GetServerInfo},
    },
};

pub(crate) use self::remote::saved_identity;
pub use self::{door::Answer as DoorAnswer, feeds::Feed, keeper::Standing, pass::Lasts};
use self::{
    door::Remedy,
    feeds::{Feeds, announce},
    keeper::{Duty, Keeper},
    pass::{Elsewhere, Pass},
    remote::Remote,
    socket::{Socket, SocketEvent},
};
use crate::{
    browser::{
        ask_at_the_door, dashboard_as_kept, forget_loading_again, has_loaded_again,
        keep_the_dashboard, load_again, remember_loading_again, roll, since_the_epoch, socket_url,
        uptime, wake_after,
    },
    error::LinkError,
    parts::toast::Toasts,
};

const NAME: &str = "tiller";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOOK_AT_THE_BUFFER_AGAIN: Duration = Duration::from_millis(10);
const SHORTEST_NAP: Duration = Duration::from_millis(1);
const RETURNING: [&str; 4] = ["focus", "online", "pageshow", "visibilitychange"];

pub type Sent = Ticket<Acknowledged>;

pub enum Press {
    Sent(Sent),
    Asks(Question),
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    Waiting,
    Done,
    Refused,
}

#[derive(Clone, Copy)]
pub struct Link {
    line: StoredValue<Line, LocalStorage>,
    standing: RwSignal<Standing>,
    units: RwSignal<Units>,
    toasts: Toasts,
}

pub fn expect_link() -> Link {
    expect_context()
}

struct Line {
    remote: Option<Remote>,
    session: Session,
    keeper: Keeper,
    socket: Option<Socket>,
    feeds: Feeds,
    pressed: HashMap<CallId, String>,
    timer: Option<TimeoutHandle>,
    may_load_again: bool,
    pass: Pass,
    wall: LoginWall,
    asks_for_a_login: RwSignal<bool>,
    server_asks_for_a_login: Option<bool>,
    got_in: bool,
    opens_sockets: bool,
}

pub(crate) fn options_of_the_page() -> SessionOptions {
    let mut options = SessionOptions::new(NAME, VERSION, ClientKind::Web);

    options.learns_the_ways = true;
    options.reads_the_settings = true;
    options.dashboard_as_seen = dashboard_as_kept();
    options
}

pub(crate) fn for_another_printer() -> (SessionOptions, Pass) {
    let mut options = SessionOptions::new(NAME, VERSION, ClientKind::Web);

    options.overview_only = true;
    (options, Pass::default())
}

impl Link {
    pub fn start(toasts: Toasts) -> Self {
        let pass = Pass::as_kept();
        let mut options = options_of_the_page();

        options.credential = pass.credential();

        Self::begin(options, pass, None, toasts)
    }

    pub(crate) fn watch(address: &str, toasts: Toasts) -> Self {
        let (options, pass) = for_another_printer();

        Self::begin(options, pass, Some(Remote::at(address)), toasts)
    }

    fn begin(options: SessionOptions, pass: Pass, remote: Option<Remote>, toasts: Toasts) -> Self {
        let at_home = remote.is_none();
        let idle = Line {
            remote,
            session: Session::new(options),
            keeper: Keeper::new(),
            socket: None,
            feeds: Feeds::default(),
            pressed: HashMap::new(),
            timer: None,
            may_load_again: !at_home,
            pass,
            wall: LoginWall::default(),
            asks_for_a_login: RwSignal::new(false),
            server_asks_for_a_login: None,
            got_in: false,
            opens_sockets: true,
        };

        let link = Self {
            standing: RwSignal::new(idle.keeper.standing()),
            units: RwSignal::new(idle.session.units()),
            line: StoredValue::new_local(idle),
            toasts,
        };

        for event in RETURNING {
            let listener = window_event_listener_untyped(event, move |_| {
                if !document().hidden() {
                    link.check_now();
                }
            });

            on_cleanup(move || listener.remove());
        }

        if at_home {
            let elsewhere = window_event_listener_untyped("storage", move |_| {
                link.follow_the_other_tabs();
            });

            on_cleanup(move || elsewhere.remove());
        }

        on_cleanup(move || {
            link.line.try_update_value(Line::close);
        });

        link.turn(|_| ());
        link
    }

    pub fn is_old(self) -> Memo<bool> {
        self.follow(Feed::Printer, |session| session.known().old_since.is_some())
    }

    pub fn standing(self) -> Signal<Standing> {
        self.standing.into()
    }

    pub fn units(self) -> Signal<Units> {
        self.units.into()
    }

    pub fn asks_for_a_login(self) -> Signal<bool> {
        self.line.with_value(|line| line.asks_for_a_login).into()
    }

    pub fn sign_in(self, credential: Credential, lasts: Lasts) {
        self.turn(|line| {
            line.pass.start_anew(lasts);
            line.sign_in(credential);
        });
    }

    pub fn sign_out(self) {
        let refused = self.turn(|line| line.sign_out().err());

        if let Some(problem) = refused {
            self.toasts
                .show(Notice::not_sent(SigningIn::SIGN_OUT, &problem));
        }
    }

    pub fn follow_the_other_tabs(self) {
        self.turn(|line| match line.pass.changed_elsewhere() {
            Elsewhere::SignedOut => {
                line.start_over();
                line.session.forget_credential(since_the_epoch());
            }

            Elsewhere::SignedIn(credential) => {
                if line.session.credential().is_none() && !line.got_in {
                    line.sign_in(credential);
                }
            }

            Elsewhere::Nothing => {}
        });
    }

    pub fn follow<T>(
        self,
        feed: Feed,
        read: impl Fn(&Session) -> T + Send + Sync + 'static,
    ) -> Memo<T>
    where
        T: PartialEq + Send + Sync + 'static,
    {
        let trigger = self
            .line
            .try_update_value(|line| line.feeds.trigger(feed))
            .unwrap_or_default();

        Memo::new(move |_| {
            trigger.track();
            self.read(&read)
        })
    }

    pub fn outcome(self, sent: Signal<Option<Sent>>) -> Memo<Outcome> {
        self.follow(Feed::Answers, move |_| {
            sent.with(|sent| match sent.as_ref().map(Ticket::outcome) {
                None => Outcome::Nothing,
                Some(None) => Outcome::Waiting,
                Some(Some(Ok(_))) => Outcome::Done,
                Some(Some(Err(_))) => Outcome::Refused,
            })
        })
    }

    pub fn wakes(self, feed: Feed) {
        let trigger = self
            .line
            .try_update_value(|line| line.feeds.trigger(feed))
            .unwrap_or_default();

        trigger.track();
    }

    pub fn go_on_editing(self, editor: &mut Editor) -> EditorWork {
        self.turn(|line| editor.go_on(&mut line.session, since_the_epoch()))
    }

    pub fn read<T>(self, look: impl FnOnce(&Session) -> T) -> T {
        self.line.with_value(|line| look(&line.session))
    }

    pub fn press(self, action: &Action) -> Option<Sent> {
        self.turn(|line| {
            let sent = line.session.press(since_the_epoch(), action, None);

            line.remember(action.label(), sent)
        })
        .map_err(|notice| self.toasts.show(notice))
        .ok()
    }

    pub fn press_as_agreed(self, action: &Action, agreed_to: Option<&Question>) -> Press {
        self.turn(
            |line| match line.session.press(since_the_epoch(), action, agreed_to) {
                Err(SessionError::NotAgreedTo(question)) => Ok(Press::Asks(question)),
                sent => line.remember(action.label(), sent).map(Press::Sent),
            },
        )
        .unwrap_or_else(|notice| {
            self.toasts.show(notice);
            Press::Refused
        })
    }

    pub fn send_typed(self, text: &str) -> Option<Sent> {
        let sent = self.turn(|line| {
            let sent = line.session.send_typed(since_the_epoch(), text);

            if sent.is_ok() && Session::asks_for_a_stop(text) {
                line.write_one_past_the_buffer();
            }

            sent
        });

        sent.map_err(|error| {
            self.toasts
                .show(Notice::not_sent(CommandLine::LABEL, &error));
        })
        .ok()
    }

    pub fn emergency_stop(self) -> Option<Sent> {
        self.stop_named(Action::EmergencyStop.label())
    }

    pub(crate) fn stop_named(self, label: String) -> Option<Sent> {
        self.turn(|line| {
            let stopped = line.session.emergency_stop();

            if stopped.is_ok() {
                line.write_one_past_the_buffer();
            }

            line.remember(label, stopped)
        })
        .map_err(|notice| self.toasts.show(notice))
        .ok()
    }

    pub fn ask<C: Call>(self, call: &C) -> Result<Ticket<C::Reply>, SessionError>
    where
        C::Reply: Send + Sync + 'static,
    {
        self.turn(|line| line.session.call(call))
    }

    pub fn ask_for_a_token(self) -> Option<Ticket<Secret>> {
        self.turn(|line| line.session.call(&GetOneShotToken {}).ok())
    }

    pub fn read_prints(self, reach: Reach) {
        self.turn(|line| line.session.read_prints(reach));
    }

    pub fn read_prints_again(self) {
        self.turn(|line| line.session.read_prints_again());
    }

    pub fn look_up_print(self, id: &str) {
        self.turn(|line| line.session.look_up_print(id));
    }

    pub fn read_files(self, folder: &FilePath, depth: Depth) {
        self.turn(|line| line.session.read_files(folder, depth));
    }

    pub fn look_into_folder(self, folder: &FilePath, depth: Depth) {
        self.turn(|line| line.session.look_into_folder(folder, depth));
    }

    pub fn read_for_the_switcher(self) {
        self.turn(|line| Switcher::ask_for_what_it_lists(&mut line.session));
    }

    pub fn read_files_again(self) {
        self.turn(|line| line.session.read_files_again());
    }

    pub fn read_check(self, file: &FilePath) {
        self.turn(|line| line.session.read_check(file));
    }

    pub fn read_queue(self) {
        self.turn(|line| line.session.read_queue());
    }

    pub fn read_queue_again(self) {
        self.turn(|line| line.session.read_queue_again());
    }

    pub fn read_setup(self) {
        self.turn(|line| line.session.read_setup());
    }

    pub fn read_setup_again(self) {
        self.turn(|line| line.session.read_setup_again());
    }

    pub fn read_computer(self) {
        self.turn(|line| line.session.read_computer());
    }

    pub fn read_computer_again(self) {
        self.turn(|line| line.session.read_computer_again());
    }

    pub fn look_for_devices_again(self) {
        self.turn(|line| line.session.look_for_devices_again());
    }

    pub fn tick_a_step(self, step: &SetupStep, is_on: bool) {
        self.turn(|line| line.session.tick_a_step(step, is_on));
    }

    pub fn put_the_setup_aside(self) -> Option<Sent> {
        self.turn(|line| {
            let sent = line.session.put_the_setup_aside();

            line.remember(SetupHint::PUTTING_ASIDE.to_owned(), sent)
        })
        .map_err(|notice| self.toasts.show(notice))
        .ok()
    }
    pub fn read_timelapse(self) {
        self.turn(|line| line.session.read_timelapse());
    }

    pub fn read_timelapse_again(self) {
        self.turn(|line| line.session.read_timelapse_again());
    }

    pub fn read_cameras(self) {
        self.turn(|line| line.session.read_cameras());
    }

    pub fn read_cameras_again(self) {
        self.turn(|line| line.session.read_cameras_again());
    }

    pub fn read_lights(self) {
        self.turn(|line| line.session.read_lights());
    }

    pub fn read_lights_again(self) {
        self.turn(|line| line.session.read_lights_again());
    }

    pub fn open_the_lights(self, subject: &LightsSubject) {
        self.turn(|line| line.session.open_the_lights(subject));
    }

    pub fn edit_the_lights(self, edit: LightsEdit) {
        self.turn(|line| line.session.edit_the_lights(edit));
    }

    pub fn close_the_lights(self) {
        self.turn(|line| line.session.close_the_lights());
    }

    pub fn leave_the_lights(self) {
        self.turn(|line| line.session.leave_the_lights());
    }

    pub fn read_spools(self) {
        self.turn(|line| line.session.read_spools());
    }

    pub fn read_spools_again(self) {
        self.turn(|line| line.session.read_spools_again());
    }

    pub fn open_the_spool_list(self) {
        self.turn(|line| line.session.open_the_spool_list());
    }

    pub fn close_the_spool_list(self) {
        self.turn(|line| line.session.close_the_spool_list());
    }

    pub fn set_up_a_camera(self, uid: &str) {
        self.turn(|line| line.session.set_up_a_camera(uid));
    }

    pub fn leave_the_camera_settings(self) {
        self.turn(|line| line.session.leave_the_camera_settings());
    }

    pub fn try_the_encoders_again(self) {
        self.turn(|line| line.session.try_the_encoders_again());
    }

    pub fn read_updates(self) {
        self.turn(|line| line.session.read_updates());
    }

    pub fn read_updates_again(self) {
        self.turn(|line| line.session.read_updates_again());
    }

    pub fn film_was_measured(self, probe: FilmProbe) {
        self.turn(|line| line.session.film_was_measured(probe));
    }

    pub fn read_receivers(self) {
        self.turn(|line| line.session.read_receivers());
    }

    pub fn read_receivers_again(self) {
        self.turn(|line| line.session.read_receivers_again());
    }

    pub fn forget_the_code(self) {
        self.turn(|line| line.session.forget_the_code());
    }

    pub fn read_settings(self) {
        self.turn(|line| line.session.read_settings());
    }

    pub fn look_for_presets_elsewhere(self) {
        self.turn(|line| line.session.look_for_presets_elsewhere());
    }

    pub fn read_prices(self) {
        self.turn(|line| line.session.read_prices());
    }

    pub fn change_prices(self, change: &PriceChange) -> Option<Sent> {
        self.turn(|line| {
            let sent = line.session.change_prices(change);

            line.remember(change.label(), sent)
        })
        .map_err(|notice| self.toasts.show(notice))
        .ok()
    }

    pub fn tell(self, notice: Notice) {
        self.toasts.show(notice);
    }

    pub fn check_now(self) {
        self.turn(|line| {
            if line.remote.is_some() {
                if line.keeper.doubted(uptime()) == Some(Duty::Probe) {
                    line.probe();
                }

                return;
            }

            line.session.read_prices();
            line.session.read_settings();
            line.session.look_at_the_queue_again();
            line.session.look_at_the_setup_again();
            line.session.look_at_the_computer_again();
            line.session.look_at_the_timelapse_again();
            line.session.look_at_the_updates_again();
            line.session.look_at_the_cameras_again();
            line.session.look_at_the_spools_again();
            line.session.look_at_the_lights_again();

            if line.keeper.doubted(uptime()) == Some(Duty::Probe) {
                line.probe();
            }
        });
    }

    #[cfg(test)]
    pub fn over(session: Session) -> Self {
        let mut keeper = Keeper::new();

        keeper.opened(uptime());

        let mut pass = Pass::as_kept();

        pass.follow(&session);

        Self {
            standing: RwSignal::new(keeper.standing()),
            units: RwSignal::new(session.units()),
            line: StoredValue::new_local(Line {
                remote: None,
                session,
                keeper,
                socket: None,
                feeds: Feeds::default(),
                pressed: HashMap::new(),
                timer: None,
                may_load_again: true,
                pass,
                wall: LoginWall::default(),
                asks_for_a_login: RwSignal::new(false),
                server_asks_for_a_login: None,
                got_in: false,
                opens_sockets: false,
            }),
            toasts: Toasts::default(),
        }
    }

    #[cfg(test)]
    pub fn told_quietly(self) -> Vec<String> {
        self.toasts.quiet_ones()
    }

    #[cfg(test)]
    pub fn change<T>(self, change: impl FnOnce(&mut Session) -> T) -> T {
        self.turn(|line| change(&mut line.session))
    }

    fn turn<T>(self, change: impl FnOnce(&mut Line) -> T) -> T {
        let mut line = self.line.write_value();

        let result = change(&mut line);

        line.go_on(self);

        let changes = line.session.take_changes();
        let touched = line.feeds.touched_by(&changes);
        let refusals = line.refusals(&changes.answers);
        let standing = line.keeper.standing();
        let units = line.session.units();
        let is_asked = line.look_at_who_is_in();
        let asks_for_a_login = line.asks_for_a_login;

        if line.remote.is_none() && changes.is_about(Topic::Settings) {
            keep_the_dashboard(line.session.settings().dashboard_as_seen().as_deref());
        }

        drop(line);

        if asks_for_a_login.get_untracked() != is_asked {
            asks_for_a_login.set(is_asked);
        }

        if self.units.get_untracked() != units {
            self.units.set(units);
        }

        if self.standing.get_untracked() != standing {
            self.standing.set(standing);
        }

        for refusal in refusals {
            self.toasts.show(refusal);
        }

        for news in changes.told {
            self.toasts.show_quietly(news);
        }

        announce(touched);
        result
    }

    fn ask_whether_a_login_is_wanted(self) {
        spawn_local(async move {
            let said = ask_at_the_door()
                .await
                .and_then(|(_, words)| LoginWall::asked_for_by(&words));

            self.turn(|line| line.server_asks_for_a_login = said);
        });
    }

    fn ask_why(self) {
        spawn_local(async move {
            let Some((answer, _)) = ask_at_the_door().await else {
                return;
            };

            match answer.remedy(has_loaded_again()) {
                Remedy::LoadAgain => {
                    if remember_loading_again() {
                        load_again();
                    }
                }

                Remedy::Tell(problem) => self.turn(|line| line.keeper.explained(problem)),
                Remedy::Nothing => {}
            }
        });
    }

    fn told(self, event: SocketEvent) {
        let is_refused = matches!(event, SocketEvent::Ended(_))
            && self.read(|session| session.phase() == Phase::Offline);

        if is_refused && self.line.with_value(|line| line.remote.is_none()) {
            self.ask_why();
        }

        self.turn(|line| match event {
            SocketEvent::Opened => {
                if let Some(remote) = &mut line.remote {
                    if let Err(problem) = remote.ask(line.socket.as_ref()) {
                        line.end(problem);
                    }
                } else {
                    line.opened();
                }
            }

            SocketEvent::Heard(text) => {
                if let Some(remote) = &mut line.remote
                    && remote.is_checking()
                {
                    match remote.heard(&text) {
                        Ok(true) => line.opened(),
                        Ok(false) => {}
                        Err(problem) => line.end(problem),
                    }

                    return;
                }

                line.keeper.heard(uptime());

                let _what_cannot_be_read_changes_nothing =
                    line.session.received(since_the_epoch(), &text);
            }

            SocketEvent::Ended(problem) => {
                line.end(if line.session.phase() == Phase::Offline {
                    LinkError::Unreachable
                } else {
                    problem
                });
            }
        });
    }
}

impl Line {
    fn opened(&mut self) {
        self.got_in = false;
        self.keeper.opened(uptime());
        self.session.opened(since_the_epoch());
    }

    fn close(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }

        self.socket = None;
        self.session.closed();
    }

    fn go_on(&mut self, link: Link) {
        while let Some(duty) = self.keeper.take_duty(uptime()) {
            match duty {
                Duty::Connect => self.connect(link),

                Duty::Probe => self.probe(),
                Duty::GiveUp(problem) => self.end(problem),
            }
        }

        let now = since_the_epoch();

        if self.session.next_tick().is_some_and(|due| due <= now) {
            self.session.tick(now);
        }

        if !self.may_load_again && self.keeper.is_settled(uptime()) {
            self.may_load_again = true;
            forget_loading_again();
        }

        let is_all_gone = self.write();

        self.keeper.wrote(uptime(), is_all_gone);
        self.sleep(link, is_all_gone);
    }

    fn connect(&mut self, link: Link) {
        if !self.opens_sockets {
            return;
        }

        let url = if let Some(remote) = &self.remote {
            remote.socket_url()
        } else {
            link.ask_whether_a_login_is_wanted();
            socket_url(WEBSOCKET_PATH)
        };

        match Socket::open(&url, move |event| link.told(event)) {
            Ok(socket) => self.socket = Some(socket),
            Err(problem) => self.end(problem),
        }
    }

    fn start_over(&mut self) {
        self.socket = None;
        self.session.closed();
        self.keeper.start_over();
        self.got_in = false;
    }

    fn sign_in(&mut self, credential: Credential) {
        if self.got_in {
            self.start_over();
        }

        self.session.sign_in(since_the_epoch(), credential);
    }

    fn sign_out(&mut self) -> Result<(), SessionError> {
        if self.session.phase() == Phase::Offline {
            return Err(SessionError::NotConnected);
        }

        let is_a_user = self.session.signed_in_as().is_some();

        if !is_a_user {
            self.start_over();
        }

        self.session.sign_out(since_the_epoch())?;
        self.pass.forget();

        Ok(())
    }

    fn look_at_who_is_in(&mut self) -> bool {
        self.got_in |= matches!(self.session.phase(), Phase::Waiting | Phase::Live);

        if let Some(remote) = &mut self.remote {
            if self.got_in {
                remote.remember();
            }
        } else {
            self.pass.follow(&self.session);
        }

        self.wall.look(&self.session, self.server_asks_for_a_login)
    }

    fn probe(&mut self) {
        let _nobody_waits_for_this_answer = self.session.call(&GetServerInfo {});
    }

    fn write(&mut self) -> bool {
        let Some(socket) = self.socket.as_ref().filter(|socket| socket.is_open()) else {
            return true;
        };

        while socket.has_sent_everything() {
            let Some(frame) = self.session.next_frame() else {
                return true;
            };

            if let Err(problem) = socket.send(&frame) {
                self.end(problem);
                return true;
            }
        }

        false
    }

    fn write_one_past_the_buffer(&mut self) {
        let Some(socket) = self.socket.as_ref().filter(|socket| socket.is_open()) else {
            return;
        };

        if let Some(frame) = self.session.next_frame()
            && let Err(problem) = socket.send(&frame)
        {
            self.end(problem);
        }
    }

    fn end(&mut self, problem: LinkError) {
        self.socket = None;
        self.session.closed();
        self.keeper.ended(uptime(), problem, roll());
    }

    fn sleep(&mut self, link: Link, is_all_gone: bool) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }

        let until_duty = self.keeper.next_duty().saturating_sub(uptime());
        let until_tick = self
            .session
            .next_tick()
            .map(|due| due.saturating_sub(since_the_epoch()));
        let until_written = (!is_all_gone).then_some(LOOK_AT_THE_BUFFER_AGAIN);

        let nap = [Some(until_duty), until_tick, until_written]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(until_duty)
            .max(SHORTEST_NAP);

        self.timer = wake_after(nap, move || link.turn(|_| ()));
    }

    fn remember(
        &mut self,
        label: String,
        sent: Result<Sent, SessionError>,
    ) -> Result<Sent, Notice> {
        match sent {
            Ok(ticket) => {
                self.pressed.insert(ticket.id(), label);

                Ok(ticket)
            }

            Err(error) => Err(Notice::not_sent(&label, &error)),
        }
    }

    fn refusals(&mut self, answers: &[Answer]) -> Vec<Notice> {
        answers
            .iter()
            .filter_map(|answer| {
                let pressed = self.pressed.remove(&answer.call)?;
                let problem = answer.problem.as_ref()?;

                Some(Notice::of_a_problem(&pressed, problem))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
