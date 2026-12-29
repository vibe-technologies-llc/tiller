use std::{
    sync::{Arc, Weak, atomic::Ordering},
    time::Duration,
};

use parking_lot::Mutex;
use tiller_client::{
    Action, CallError, CallId, CloudflarePass, ConsoleFilter, Credential, Depth, FilePath,
    Likeness, Notice, Notices, Offer, Onlooker, Place, PriceChange, Question, Session,
    SessionError, SessionOptions, Ticket, UsersCard, Viewer, ViewerGrip, ViewerRoom,
};
use tiller_link::{
    Address, Authorities, Link, LinkError, LinkOptions, PassNews, Standing, Vouching, pass_header,
};
use tiller_protocol::{Call, Secret, calls::printer::Acknowledged};

use super::{
    api_key::Holder,
    bell::Bell,
    camera_watch::Slot,
    clock::since_the_epoch,
    desk::{Desk, Press},
    painter::Painter,
    run::Run,
    stir::Stir,
    view::View,
    wishes::Wishes,
};
use crate::{
    MobileError, Pressed, PrinterAction, PrinterArea, PrinterHeader, ShownNotice, zone::Zone,
};

pub struct Core {
    pub name: String,
    pub address: Address,
    pub away: Option<Address>,
    pub bell: Bell,
    likeness: Option<Likeness>,
    authorities: Mutex<Authorities>,
    options: SessionOptions,
    opening: Mutex<()>,
    line: Mutex<Option<Line>>,
    pub stir: Stir,
    notices: Mutex<Notices>,
    credential: Mutex<Option<Credential>>,
    pass: Mutex<Option<CloudflarePass>>,
    waiting: Mutex<Option<Waiting>>,
    wishes: Mutex<Wishes>,
    zone: Mutex<Arc<Zone>>,
    keys: Mutex<Vec<Holder>>,
    watches: Mutex<Vec<(String, Weak<Slot>)>>,
    pub viewer: Mutex<ViewerDesk>,
    pub painter: Painter,
}

pub struct ViewerDesk {
    pub viewer: Viewer,
    pub load: u64,
    pub turns: u64,
    pub grip: ViewerGrip,
}

struct Waiting {
    password: Credential,
    source: Option<String>,
}

struct Line {
    run: Arc<Run>,
    is_open: bool,
}

impl Core {
    pub fn new(
        name: String,
        address: Address,
        away: Option<Address>,
        pass: Option<CloudflarePass>,
        likeness: Option<Likeness>,
        options: SessionOptions,
    ) -> Self {
        Self {
            name,
            address,
            away,
            likeness,
            authorities: Mutex::default(),
            credential: Mutex::new(options.credential.clone()),
            pass: Mutex::new(pass),
            waiting: Mutex::default(),
            options,
            bell: Bell::default(),
            wishes: Mutex::default(),
            zone: Mutex::default(),
            keys: Mutex::default(),
            watches: Mutex::default(),
            viewer: Mutex::new(ViewerDesk {
                viewer: Viewer::within(ViewerRoom::Phone),
                load: 0,
                turns: 0,
                grip: ViewerGrip::default(),
            }),
            painter: Painter::default(),
            opening: Mutex::default(),
            line: Mutex::default(),
            stir: Stir::default(),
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
            credential: self.credential.lock().clone(),
            ..self.options.clone()
        };
        let started = Link::start(LinkOptions {
            away: self.away.clone(),
            pass: self.pass.lock().clone(),
            likeness: self.likeness(),
            authorities: self.authorities.lock().clone(),
            ..LinkOptions::new(self.address.clone(), session)
        })
        .map_err(MobileError::LinkNotStarted)?;
        let draft = self
            .run()
            .and_then(|before| before.link.read(Session::carried_lights_draft));
        let run = Run::follow(self, started)?;

        if let Some(draft) = draft {
            run.link.take_up_the_lights_draft(draft);
        }

        self.wishes.lock().read_again(&run.link);

        if let Some(Waiting { password, source }) = self.waiting.lock().take() {
            run.link.sign_in_at(password, source);
        }

        let mut line = self.line.lock();

        *line = Some(Line { run, is_open: true });
        self.bell.open();
        drop(line);
        self.stir_the_watches();
        self.stir.news();

        Ok(())
    }

    pub fn disconnect(&self) {
        let run = {
            let _not_while_connecting = self.opening.lock();

            *self.waiting.lock() = None;
            self.shut()
        };

        self.let_go_of_the_keys();
        self.painter.let_go_and_wait();

        if let Some(run) = run {
            run.link.leave_the_lights();
            run.close_and_wait();
            run.link.forget_the_code();
            forget_a_password(&run.link);
        }

        self.stir_the_watches();

        self.bell.wait_until_silent();
    }

    pub fn leave(&self) {
        if let Some(run) = self.shut() {
            run.link.leave_the_lights();
            run.link.close();
        }

        self.stir_the_watches();
        self.painter.be_gone();
        self.bell.end();
        self.stir.over();
    }

    pub fn look_at_one_camera_alone(&self, uid: &str, slot: &Arc<Slot>) {
        let mut watches = self.watches.lock();

        watches.retain(|(_, watch)| watch.strong_count() > 0);

        for (watched, other) in watches.iter() {
            let other = other.upgrade().filter(|other| !Arc::ptr_eq(other, slot));

            if let Some(other) = other.filter(|_| watched == uid) {
                other.stop();
            }
        }

        watches.retain(|(_, watch)| !std::ptr::eq(watch.as_ptr(), Arc::as_ptr(slot)));
        watches.push((uid.to_owned(), Arc::downgrade(slot)));
    }

    pub fn stir_the_watches(&self) {
        for watch in self
            .watches
            .lock()
            .iter()
            .filter_map(|(_, watch)| watch.upgrade())
        {
            watch.stir();
        }
    }

    pub fn is_answering_at(&self) -> (Address, Option<Secret>) {
        let standing = self
            .run()
            .map(|run| (run.link.standing().place(), run.link.pass()));

        match (standing, &self.away) {
            (Some((Some(Place::Away), pass)), Some(away)) => {
                let pass = pass
                    .filter(|_| away.is_protected_on_the_way())
                    .map(|pass| pass.token().clone());

                (away.clone(), pass)
            }

            _ => (self.address.clone(), None),
        }
    }

    pub fn headers_for_url(&self, url: &str) -> Vec<PrinterHeader> {
        let (address, Some(pass)) = self.is_answering_at() else {
            return Vec::new();
        };

        if !address.is_same_origin_as(url) {
            return Vec::new();
        }

        let (name, value) = pass_header(&pass);

        vec![PrinterHeader {
            name: name.to_owned(),
            value,
        }]
    }

    pub fn onlooker(&self) -> Onlooker {
        let (address, _) = self.is_answering_at();

        Onlooker {
            host: address.host().to_owned(),
            is_protected: address.is_secure(),
            ..Onlooker::default()
        }
    }

    pub fn vouching(&self) -> Vouching {
        if self.away.as_ref() == Some(&self.address) {
            Vouching::default()
        } else {
            Vouching::at_home(self.address.clone(), self.authorities.lock().clone())
        }
    }

    pub fn ask<C: Call>(&self, call: &C) -> Option<Ticket<C::Reply>>
    where
        C::Reply: Send + Sync + 'static,
    {
        self.run()?.link.call(call).ok()
    }

    pub fn look_after(&self, key: Holder) {
        let mut keys = self.keys.lock();

        keys.retain(|held| held.strong_count() > 0);
        keys.push(key);
    }

    pub fn read_users(&self) {
        if let Some(run) = self.run() {
            run.desk.lock().users_are_there(false);
            self.follow_the_users(&run);
        }
    }

    pub fn follow_the_users(&self, run: &Run) {
        let is_wanted = self
            .wishes
            .lock()
            .times_asked_for(PrinterArea::Users)
            .is_some();

        if !is_wanted {
            return;
        }

        let is_there = run.link.read(UsersCard::available);

        if run.desk.lock().users_are_there(is_there) {
            let _not_offered_is_read_later = run.link.press(&UsersCard::read(), None);
        }
    }

    pub fn tell_news(&self, news: Vec<Notice>) {
        for notice in news {
            self.notices.lock().tell_quietly(notice);
            self.bell.nudge();
        }
    }

    fn let_go_of_the_keys(&self) {
        for held in self.keys.lock().iter().filter_map(Weak::upgrade) {
            held.lock().let_go();
        }
    }

    pub fn likeness(&self) -> Option<Likeness> {
        match self.run() {
            Some(run) => run.link.likeness(),
            None => self.likeness.clone(),
        }
    }

    pub fn trust_the_authorities(&self, authorities: Authorities) {
        *self.authorities.lock() = authorities;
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

    pub fn wish(
        &self,
        area: PrinterArea,
        change: impl FnOnce(&mut Wishes),
        read: impl FnOnce(&Link),
    ) {
        let mut wishes = self.wishes.lock();

        change(&mut wishes);
        wishes.ask_for(area);
        drop(wishes);

        if let Some(run) = self.run() {
            read(&run.link);
        }

        self.bell.nudge();
    }

    pub fn look_into_folder(&self, folder: &FilePath, depth: Depth) {
        if let Some(run) = self.run() {
            run.link.look_into_folder(folder, depth);
        }
    }

    pub fn wishes(&self) -> Wishes {
        self.wishes.lock().clone()
    }

    pub fn keep_the_time_of(&self, zone: Zone) {
        *self.zone.lock() = Arc::new(zone);
        self.bell.nudge();
    }

    pub fn credential(&self) -> Option<Credential> {
        self.credential.lock().clone()
    }

    pub fn pass(&self) -> Option<CloudflarePass> {
        self.pass.lock().clone()
    }

    pub fn take_pass(self: &Arc<Self>, pass: Option<CloudflarePass>) {
        let is_forgetting = pass.is_none();

        (*self.pass.lock()).clone_from(&pass);

        let open = self.open_run();

        if let Some(run) = self.run() {
            run.link.take_pass(pass);
        }

        if is_forgetting
            && let Some(run) = open
            && matches!(
                run.link.standing(),
                Standing::Connected(Place::Away) | Standing::Connecting { .. }
            )
        {
            let _a_new_link_reports_any_trouble_on_its_own = self.connect_anew();
        }

        self.bell.nudge();
    }

    pub fn heard_of_the_pass(&self, run: &Run, news: PassNews) {
        let is_the_latest = self
            .run()
            .is_some_and(|latest| std::ptr::eq(Arc::as_ptr(&latest), run));

        if !is_the_latest {
            return;
        }

        let mut kept = self.pass.lock();

        match news {
            PassNews::Renewed(pass) => {
                let matches_link = run
                    .link
                    .pass()
                    .as_ref()
                    .is_some_and(|held| held.token().reveal() == pass.token().reveal());

                if kept.is_some() && matches_link {
                    *kept = Some(pass);
                }
            }

            PassNews::Over => *kept = None,
        }
    }

    pub fn heard_of_the_credential(&self, run: &Run, credential: Option<Credential>) {
        let mut kept = self.credential.lock();

        if !run.is_signed_out.load(Ordering::Relaxed) {
            *kept = credential.filter(|credential| !is_a_password(credential));
        }
    }

    pub fn sign_in(&self, password: Credential, source: Option<String>) {
        let _not_while_connecting = self.opening.lock();
        let open = self
            .line
            .lock()
            .as_ref()
            .filter(|line| line.is_open)
            .map(|line| Arc::clone(&line.run));

        *self.credential.lock() = None;

        match open {
            Some(run) => run.link.sign_in_at(password, source),
            None => *self.waiting.lock() = Some(Waiting { password, source }),
        }

        self.bell.nudge();
    }

    pub fn sign_out(self: &Arc<Self>) -> Pressed {
        let is_only_a_key = self.open_run().is_some_and(|run| {
            run.link
                .read(|session| session.signed_in_as().is_none() && session.credential().is_some())
        });
        let told = if is_only_a_key {
            Ok(())
        } else {
            self.run().map_or(Ok(()), |run| run.link.sign_out())
        };

        if is_only_a_key && let Some(run) = self.open_run() {
            run.is_signed_out.store(true, Ordering::Relaxed);
        }

        *self.credential.lock() = None;
        *self.waiting.lock() = None;
        self.bell.nudge();

        if let Err(problem) = told {
            return Pressed::Refused {
                reason: problem.to_string(),
            };
        }

        match is_only_a_key.then(|| self.connect_anew()) {
            Some(Err(problem)) => Pressed::Refused {
                reason: problem.to_string(),
            },
            _ => Pressed::Sent,
        }
    }

    fn connect_anew(self: &Arc<Self>) -> Result<(), MobileError> {
        self.let_go_of_the_keys();

        if let Some(run) = self.shut() {
            run.link.leave_the_lights();
            run.link.close();
        }

        self.connect()
    }

    pub fn change_the_viewer<T>(self: &Arc<Self>, change: impl FnOnce(&mut ViewerDesk) -> T) -> T {
        let mut desk = self.viewer.lock();

        let changed = change(&mut desk);

        desk.turns += 1;
        drop(desk);

        self.stir_the_painter_if_it_can();
        self.bell.nudge();

        changed
    }

    pub fn stir_the_painter_if_it_can(self: &Arc<Self>) {
        let _a_thread_that_cannot_start_is_told_by_show_picture = self.painter.stir(self);
    }

    pub fn follow_the_viewer(self: &Arc<Self>) -> u64 {
        let is_wanted = self
            .wishes
            .lock()
            .times_asked_for(PrinterArea::Viewer)
            .is_some();

        if !is_wanted {
            return 0;
        }

        let has_moved = self.run().is_some_and(|run| {
            run.link.read(|session| {
                let mut desk = self.viewer.lock();

                let has_moved = desk.viewer.hear(session);

                if has_moved {
                    desk.turns += 1;
                }

                has_moved
            })
        });

        if has_moved {
            self.stir_the_painter_if_it_can();
        }

        self.viewer.lock().turns
    }

    pub fn check_now(&self) {
        if let Some(run) = self.run() {
            run.link.check_now();
        }
    }

    pub fn network_changed(&self) {
        if let Some(run) = self.run() {
            run.link.network_changed();
        }
    }

    pub fn look<T>(&self, look: impl FnOnce(&View) -> T) -> T {
        let now = since_the_epoch();
        let wishes = self.wishes();
        let zone = Arc::clone(&self.zone.lock());
        let pass = self.pass();

        let Some(run) = self.run() else {
            return look(&View {
                session: &Session::new(self.options.clone()),
                standing: &Standing::Closed,
                name: &self.name,
                address: &self.address,
                has_away: self.away.is_some(),
                pass: pass.as_ref(),
                now,
                desk: &Desk::default(),
                wishes: &wishes,
                zone: &zone,
            });
        };
        let mut desk = run.desk.lock();

        run.link.read_with_standing(|session, standing| {
            desk.look_at_the_wall(session);

            look(&View {
                session,
                standing,
                name: &self.name,
                address: &self.address,
                has_away: self.away.is_some(),
                pass: pass.as_ref(),
                now,
                desk: &desk,
                wishes: &wishes,
                zone: &zone,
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
        if let PrinterAction::HeldBack { label, words } = &pressed {
            self.tell(Notice::held_back(label, words));

            return Ok(Pressed::Refused {
                reason: words.clone(),
            });
        }

        let tuned = pressed.tuned();
        let action = self.look(|view| pressed.into_action(view.session))?;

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

    pub fn press_made_here(&self, action: Action) -> (Pressed, Option<Ticket<Acknowledged>>) {
        self.press_here(action, true)
    }

    pub fn press_without_keeping(&self, action: Action) -> (Pressed, Option<Ticket<Acknowledged>>) {
        self.press_here(action, false)
    }

    fn press_here(&self, action: Action, is_kept: bool) -> (Pressed, Option<Ticket<Acknowledged>>) {
        let run = self.run();
        let sent = run
            .as_ref()
            .ok_or(SessionError::NotConnected)
            .and_then(|run| run.link.press(&action, None));
        let ticket = sent.as_ref().ok().cloned();
        let press = Press {
            label: action.label(),
            action: is_kept.then_some(action),
            tuned: None,
        };

        (self.keep(run.as_deref(), press, sent), ticket)
    }

    pub fn change_prices(&self, change: &PriceChange) -> (Pressed, Option<Ticket<Acknowledged>>) {
        let run = self.run();
        let sent = run
            .as_ref()
            .ok_or(SessionError::NotConnected)
            .and_then(|run| run.link.change_prices(change));
        let ticket = sent.as_ref().ok().cloned();
        let press = Press {
            label: change.label(),
            action: None,
            tuned: None,
        };

        (self.keep(run.as_deref(), press, sent), ticket)
    }

    pub fn turn_console_filter(&self, filter: ConsoleFilter, is_on: bool) {
        self.wishes.lock().console_filters.turn(filter, is_on);
        self.bell.nudge();
    }

    pub fn forget_the_code(&self) {
        if let Some(run) = self.run() {
            run.link.forget_the_code();
        }

        self.bell.nudge();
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

    pub(crate) fn run(&self) -> Option<Arc<Run>> {
        self.line.lock().as_ref().map(|line| Arc::clone(&line.run))
    }

    pub(crate) fn open_run(&self) -> Option<Arc<Run>> {
        let line = self.line.lock();

        line.as_ref()
            .filter(|line| line.is_open)
            .map(|line| Arc::clone(&line.run))
    }

    fn shut(&self) -> Option<Arc<Run>> {
        let mut line = self.line.lock();

        self.bell.shut();
        self.stir.closing();

        line.as_mut().map(|line| {
            line.is_open = false;
            Arc::clone(&line.run)
        })
    }
}

fn is_a_password(credential: &Credential) -> bool {
    matches!(credential, Credential::Password { .. })
}

fn forget_a_password(link: &Link) {
    if link.read(|session| session.credential().is_some_and(is_a_password)) {
        let _nothing_is_sent_on_a_closed_link = link.sign_out();
    }
}
