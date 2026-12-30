mod cameras;
mod checking;
mod computer;
mod extent;
mod introduction;
mod keeping;
mod lights;
mod lights_asked;
mod own_deeds;
mod pending;
mod receivers;
mod sensing;
mod setting_up;
mod spools;
mod timelapse;
mod turns;
mod updating;
mod users;

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    fmt, mem,
    time::Duration,
};

use serde::de::DeserializeOwned;
use serde_json::Value;
use tiller_protocol::{
    Call, ErrorCode, Id, Incoming, KlippyState, Notification, Request, Response, RpcError,
    StatusTree,
    calls::{
        access::{LogIn, RefreshToken},
        checks::CheckFile,
        database::GetItem,
        files::{FileChange, GetDirectory, GetMetadata, ListRoots},
        history::{DeleteJob, GetJob, GetJobTotals, ListJobs},
        job_queue::{GetJobQueue, GetQueuePeople, JobQueueStatus, PauseJobQueue, StartJobQueue},
        machine::{GetSystemInfo, SystemInfoReply},
        power::{CallOffPower, GetWaitingPower, WaitingPower},
        printer::{
            Acknowledged, CancelPrint, EmergencyStop, GetGcodeHelp, GetPrinterInfo, ListObjects,
            ObjectSelection, PausePrint, PrinterInfo, RestartFirmware, RestartKlipper, ResumePrint,
            RunGcode, SaveConfig, StartPrint, SubscribeObjects,
        },
        server::{
            GetFileMetadata, GetGcodeStore, GetServerConfig, GetServerInfo, GetTemperatureStore,
            ServerInfo, StoredGcode,
        },
    },
    objects,
};

use self::{
    extent::Extent,
    introduction::Introduction,
    lights_asked::LightsAsked,
    pending::{Pending, PendingCalls, Step},
    turns::{Subject, Turns, Waiting},
};
pub(crate) use self::{introduction::is_about_who_we_are, own_deeds::OwnDeeds};
use crate::{
    Action, Answer, ByHandDeed, CallError, CallId, Cameras, Changes, Computer, Console, Depth,
    FilePath, Files, KlipperSetup, Klippy, Light, Lights, Likeness, Notice, Offer, PriceChange,
    PrintHistory, PrintQueue, Printer, Question, QueueReason, QueueWork, Reach, Reason, Receivers,
    Sensors, SessionError, SessionOptions, Settings, Spools, TemperatureHistory, Ticket, Timelapse,
    Topic, Updates, Ways,
    action::Order,
    console::Origin,
    file_check::{AskedCheck, FollowedCheck},
    files::{Batch, FileReading, Task},
    kept::Drawer,
    mesh::{CartographerTrack, Elsewhere, Measurement, Probe, Sight, touch_temperature_problem},
    prices::Prices,
    queue::{Halted, QueueErrand, QueueReading, QueueTask},
    reply::Reply,
    ticket::{Settle, issue},
    users::Accounts,
    ways::Port,
};

const POLL: Duration = Duration::from_secs(2);
const LONGEST_STEP: Duration = Duration::from_secs(30);
const STOP_AS_GCODE: &str = "M112";
const HISTORY: &str = "history";
const JOB_QUEUE: &str = "job_queue";
const TILLER: &str = "tiller";
const KLIPPER_LEFT: &str = "Klippy Disconnected";
const UNKNOWN_SHAPE: &str = "The server answered in a shape this app does not know.";

const USUAL_OBJECTS: [&str; 18] = [
    objects::WEBHOOKS,
    objects::CONFIGFILE,
    objects::TOOLHEAD,
    objects::GCODE_MOVE,
    objects::MOTION_REPORT,
    objects::HEATERS,
    objects::EXTRUDER,
    objects::HEATER_BED,
    objects::FAN,
    objects::PRINT_STATS,
    objects::VIRTUAL_SDCARD,
    objects::DISPLAY_STATUS,
    objects::PAUSE_RESUME,
    objects::EXCLUDE_OBJECT,
    objects::BED_MESH,
    objects::CARTOGRAPHER,
    objects::MANUAL_PROBE,
    "idle_timeout",
];

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Offline,
    Opening,
    Refused,
    Waiting,
    Live,
}

pub struct Session {
    options: SessionOptions,
    introduction: Introduction,
    phase: Phase,
    now: Duration,
    retry: Option<Retry>,
    outgoing: VecDeque<String>,
    pending: PendingCalls,
    turns: Turns<Subject, Waiting>,
    changes: Changes,
    server: Option<ServerInfo>,
    host: Option<PrinterInfo>,
    refusal: Option<RpcError>,
    printer: Printer,
    lights_asked: LightsAsked,
    own_deeds: OwnDeeds,
    remembered: Option<Remembered>,
    hostname: Option<String>,
    likeness: Option<Likeness>,
    public_key: Option<String>,
    expects_no_key: bool,
    ways: Ways,
    port: Port,
    asked_about: Option<AskedFile>,
    temperatures: TemperatureHistory,
    console: Console,
    prints: PrintHistory,
    files: Files,
    file_work: Vec<Batch>,
    queue: PrintQueue,
    setup: KlipperSetup,
    computer: Computer,
    timelapse: Timelapse,
    cameras: Cameras,
    spools: Spools,
    lights: Lights,
    sensors: Sensors,
    receivers: Receivers,
    pub(crate) accounts: Accounts,
    settings: Settings,
    updates: Updates,
    typed: HashMap<i64, u64>,
    help: BTreeMap<String, String>,
    serves_no_checks: bool,
    serves_no_trying_out: bool,
    followed_check: Option<FollowedCheck>,
    measurement: Option<Measurement>,
    manual_mesh: Option<crate::mesh::ManualMesh>,
    cartographer: CartographerTrack,
    elsewhere: Elsewhere,
    known: Extent,
}

#[derive(Clone, Copy, Debug)]
pub struct Known<'a> {
    pub printer: &'a Printer,
    pub old_since: Option<Duration>,
}

#[derive(Clone)]
pub struct Remembered {
    printer: Printer,
    since: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Retry {
    since: Duration,
    after: Duration,
}

struct AskedFile {
    name: String,
    was_active: bool,
}

enum Heard<T> {
    Told(T),
    NotServed,
    Refused(RpcError),
}

impl Phase {
    pub fn headline(self) -> &'static str {
        match self {
            Self::Offline => "Not connected",
            Self::Opening => "Reading the printer",
            Self::Refused => "The server refuses to answer",
            Self::Waiting => "Waiting for Klipper",
            Self::Live => "Connected",
        }
    }
}

impl Remembered {
    fn its_units(&self) -> Printer {
        let mut printer = Printer::default();

        printer.measure_in(self.printer.units());
        printer
    }
}

impl Retry {
    fn is_due(self, now: Duration) -> bool {
        now < self.since || now >= self.since + self.after
    }
}

impl fmt::Debug for Remembered {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Remembered")
            .field("since", &self.since)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Session")
            .field("phase", &self.phase)
            .field("klippy", self.printer.klippy())
            .finish_non_exhaustive()
    }
}

impl Session {
    pub fn new(mut options: SessionOptions) -> Self {
        Self {
            introduction: Introduction::with(options.credential.take()),
            phase: Phase::default(),
            now: Duration::ZERO,
            retry: None,
            outgoing: VecDeque::new(),
            pending: PendingCalls::default(),
            turns: Turns::default(),
            changes: Changes::default(),
            server: None,
            host: None,
            refusal: None,
            printer: options
                .remembered
                .as_ref()
                .map_or_default(Remembered::its_units),
            lights_asked: LightsAsked::default(),
            own_deeds: OwnDeeds::default(),
            remembered: options.remembered.take(),
            hostname: None,
            likeness: None,
            public_key: None,
            expects_no_key: false,
            ways: Ways::default(),
            port: Port::default(),
            asked_about: None,
            temperatures: TemperatureHistory::new(options.history),
            console: Console::new(options.console_entries),
            prints: PrintHistory::default(),
            files: Files::default(),
            file_work: Vec::new(),
            queue: PrintQueue::default(),
            setup: KlipperSetup::default(),
            computer: Computer::default(),
            timelapse: Timelapse::default(),
            cameras: Cameras::default(),
            spools: Spools::default(),
            lights: Lights::default(),
            sensors: Sensors::new(options.history),
            receivers: Receivers::default(),
            accounts: Accounts::default(),
            settings: Settings::before_reading(options.dashboard_as_seen.take().as_deref()),
            updates: Updates::default(),
            typed: HashMap::new(),
            help: BTreeMap::new(),
            serves_no_checks: false,
            serves_no_trying_out: false,
            followed_check: None,
            measurement: None,
            manual_mesh: None,
            cartographer: CartographerTrack::default(),
            elsewhere: Elsewhere::default(),
            known: Extent::Overview,
            options,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn printer(&self) -> &Printer {
        &self.printer
    }

    pub fn known(&self) -> Known<'_> {
        match &self.remembered {
            Some(remembered) => Known {
                printer: &remembered.printer,
                old_since: Some(remembered.since),
            },

            None => Known {
                printer: &self.printer,
                old_since: None,
            },
        }
    }

    pub fn remember(&self) -> Option<Remembered> {
        let known = self.known();

        known.printer.has_something_to_show().then(|| Remembered {
            printer: known.printer.clone(),
            since: known.old_since.unwrap_or(self.now),
        })
    }

    pub fn light_as_asked(&self, object: &str) -> Option<&Light> {
        self.lights_asked
            .get(object)
            .or_else(|| self.printer.light(object))
    }

    pub(crate) fn measurement(&self) -> Option<&Measurement> {
        self.measurement.as_ref()
    }

    pub(crate) fn manual_mesh_point(&self) -> Option<crate::MeshPoint> {
        self.manual_mesh
            .as_ref()
            .and_then(crate::mesh::ManualMesh::point)
    }

    pub(crate) fn is_between_mesh_points(&self) -> bool {
        self.manual_mesh
            .as_ref()
            .is_some_and(crate::mesh::ManualMesh::is_between_points)
    }

    pub(crate) fn is_cartographer_calibrating(&self) -> bool {
        self.cartographer.is_active()
    }

    pub(crate) fn cartographer_track(&self) -> &CartographerTrack {
        &self.cartographer
    }

    pub(crate) fn measurement_elsewhere(&self) -> Option<Sight> {
        self.elsewhere
            .sight()
            .filter(|_| self.printer.klippy().state == KlippyState::Ready)
            .filter(|_| !self.printer.bed_mesh().is_loaded())
    }

    pub(crate) fn now(&self) -> Duration {
        self.now
    }

    pub fn hostname(&self) -> Option<&str> {
        self.hostname.as_deref()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn ask_for_proof(&mut self, number: [u8; 32]) {
        let asked = tiller_protocol::calls::access::ProveIdentity::new(number);

        self.ask(&asked, Step::PrinterProof(asked.clone()));
    }

    pub fn recognised_by(&mut self, key: Option<String>) {
        self.public_key = key;
        self.note_identity();
    }

    fn note_identity(&mut self) {
        if self.server.is_some() && self.public_key.is_some() {
            self.likeness = Some(Likeness {
                public_key: self.public_key.clone(),
                needs_no_key: !self.has_shown_its_key(),
                ..Likeness::default()
            });
            self.changes.note(Topic::Ways);
        }
    }

    pub fn take_likeness(&mut self) -> Option<Likeness> {
        self.likeness.take()
    }

    pub fn expects_no_key(&mut self, is_expected: bool) {
        self.expects_no_key = is_expected;
    }

    pub fn ways(&self) -> &Ways {
        &self.ways
    }

    pub fn temperatures(&self) -> &TemperatureHistory {
        &self.temperatures
    }

    pub fn console(&self) -> &Console {
        &self.console
    }

    pub fn prints(&self) -> &PrintHistory {
        &self.prints
    }

    pub fn read_prints(&mut self, reach: Reach) {
        if self.prints.want(reach) {
            self.read_the_history();
        }
    }

    pub fn read_prints_again(&mut self) {
        self.change_prints(PrintHistory::try_again);
        self.read_the_history();
    }

    pub fn look_up_print(&mut self, id: &str) {
        if self.prints.look_up(id) {
            self.read_the_history();
        }
    }

    pub fn files(&self) -> &Files {
        &self.files
    }

    pub fn read_files(&mut self, folder: &FilePath, depth: Depth) {
        self.files.want(folder, depth);
        self.read_the_files();
    }

    pub fn look_into_folder(&mut self, folder: &FilePath, depth: Depth) {
        self.files.want_also(folder, depth);
        self.read_the_files();
    }

    pub fn read_files_again(&mut self) {
        self.change_files(Files::try_again);
        self.read_the_files();
    }

    pub fn queue(&self) -> &PrintQueue {
        &self.queue
    }

    pub fn read_queue(&mut self) {
        self.change_queue(PrintQueue::want);
        self.read_the_queue();
    }

    pub fn read_queue_again(&mut self) {
        self.change_queue(PrintQueue::try_again);
        self.read_the_queue();
    }

    pub fn read_prices(&mut self) {
        self.prints.look_at_the_prices_again();
        self.read_the_history();
    }

    pub fn refuses_new_prices(&self) -> Option<Reason> {
        (self.phase == Phase::Offline).then_some(Reason::NotConnected)
    }

    pub fn change_prices(
        &mut self,
        change: &PriceChange,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        if self.phase == Phase::Offline {
            return Err(SessionError::NotConnected);
        }

        self.keep_a_price(change.clone())
    }

    pub(crate) fn help(&self) -> &BTreeMap<String, String> {
        &self.help
    }

    pub fn refuses_what_is_typed(&self) -> Option<Reason> {
        (self.phase == Phase::Offline).then_some(Reason::NotConnected)
    }

    pub fn server(&self) -> Option<&ServerInfo> {
        self.server.as_ref()
    }

    pub fn host(&self) -> Option<&PrinterInfo> {
        self.host.as_ref()
    }

    pub fn refusal(&self) -> Option<&RpcError> {
        self.refusal.as_ref()
    }

    pub fn has_component(&self, component: &str) -> bool {
        self.server
            .as_ref()
            .is_some_and(|server| server.components.iter().any(|known| known == component))
    }

    pub fn opened(&mut self, now: Duration) {
        self.closed();
        self.change_the_computer(Computer::is_back);
        self.now = now;
        self.enter(Phase::Opening);
        self.introduce();
    }

    pub fn opened_without_showing_a_key(&mut self, now: Duration) {
        self.closed();
        self.change_the_computer(Computer::is_back);
        self.introduction.waits_to_be_asked();
        self.now = now;
        self.enter(Phase::Opening);
        self.introduce();
    }

    pub fn has_unsent(&self) -> bool {
        !self.outgoing.is_empty()
    }

    pub fn closed(&mut self) {
        self.outgoing.clear();
        self.introduction.start_over();
        self.retry = None;

        if self
            .server
            .take()
            .is_some_and(|server| how_much_it_warns(&server) > 0)
        {
            self.changes.note(Topic::Machine);
        }

        self.host = None;
        self.likeness = None;
        self.public_key = None;
        self.expects_no_key = false;
        self.refusal = None;
        self.serves_no_checks = false;
        self.serves_no_trying_out = false;

        for (id, pending) in self.pending.take_all() {
            match pending {
                Pending::User { caller, .. } => {
                    self.lost_user_answer(id, caller);
                }

                Pending::Machine { deed, caller } => {
                    let answer = self.a_machine_deed_was_cut_short(&deed);

                    self.settle(id, caller, answer);
                }

                Pending::Caller(caller)
                | Pending::ConfigSave { caller }
                | Pending::Deletion { caller, .. }
                | Pending::SetUp { caller }
                | Pending::PutAside { caller }
                | Pending::Camera { caller, .. }
                | Pending::Update { caller, .. }
                | Pending::Spool { caller } => {
                    self.settle(id, caller, Err(CallError::Lost));
                }

                Pending::Timelapse { ticket, caller }
                | Pending::Lights { ticket, caller, .. }
                | Pending::QueueTask { ticket, caller, .. } => {
                    self.settle(ticket, caller, Err(CallError::Lost));
                }

                Pending::TimelapseSettings(callers) => {
                    for waiting in callers {
                        self.settle(waiting.id, waiting.caller, Err(CallError::Lost));
                    }
                }

                Pending::Receiver {
                    ticket,
                    deed,
                    caller,
                    ..
                } => {
                    self.a_receiver_deed_was_cut_short(deed);
                    self.settle(ticket, caller, Err(CallError::Lost));
                }

                Pending::Keeping(keeping) => {
                    let (ticket, caller) = keeping.cut_short();

                    self.settle(ticket, caller, Err(CallError::Lost));
                }

                Pending::Own(_)
                | Pending::FileTask { .. }
                | Pending::LightsPreview
                | Pending::CameraErrand => {}
            }
        }

        self.lose_waiting();

        for batch in mem::take(&mut self.file_work) {
            self.settle(batch.id, batch.caller, Err(CallError::Lost));
        }

        self.follow_the_check(FollowedCheck::lost);
        self.change_prints(PrintHistory::lost);
        self.change_files(Files::lost);
        self.change_queue(PrintQueue::lost);
        self.change_setup(KlipperSetup::lost);
        self.change_the_computer(Computer::lost);
        self.lose_the_timelapse();
        self.lose_the_cameras();
        self.change_spools(Spools::lost);
        self.change_lights(Lights::lost);
        self.change_sensors(Sensors::lost);
        self.change_receivers(Receivers::lost);
        self.settings.lost();
        self.accounts = Accounts::default();
        self.change_updates(Updates::lost);

        if self.manual_mesh.take().is_some() {
            self.changes.note(Topic::Mesh);
        }

        if self.cartographer.link_dropped() {
            self.changes.note(Topic::Mesh);
        }

        self.enter(Phase::Offline);
        self.lose_klipper();
    }

    pub fn received(&mut self, now: Duration, text: &str) -> Result<(), SessionError> {
        self.advance(now);

        let incoming = Incoming::parse(text)?;
        let was_read = self.has_read_everything();

        match incoming {
            Incoming::Notification(notification) => self.notified(notification),
            Incoming::Response(response) => self.answered(response),
        }

        self.tell_once_everything_is_read(was_read);

        Ok(())
    }

    pub fn tick(&mut self, now: Duration) {
        self.advance(now);

        if self.retry.is_some_and(|retry| retry.is_due(now)) {
            self.look_again();
        }

        if self.elsewhere.falls_quiet(now) || self.cartographer.falls_quiet(now) {
            self.changes.note(Topic::Mesh);
        }

        self.follow_the_check(|followed| followed.look_again_if_time(now));
        self.follow_what_is_unknown_about_the_updates();
        self.look_at_what_has_settled_in_a_camera();
        self.look_at_what_has_settled_in_spoolman();
        self.look_whether_the_preview_lasts();
    }

    pub fn next_tick(&self) -> Option<Duration> {
        let retry = self.retry.map(|retry| retry.since + retry.after);

        if self.options.overview_only {
            return retry;
        }

        let reading = match self.phase {
            Phase::Live => self.temperatures.next_due(),
            _ => None,
        };

        let (updates, cameras, spools, lights) = match self.phase {
            Phase::Waiting | Phase::Live => (
                self.updates.next_look(),
                self.cameras.next_look(),
                self.spools.next_look(),
                self.lights.next_look(),
            ),

            _ => (None, None, None, None),
        };

        retry
            .into_iter()
            .chain(reading)
            .chain(updates)
            .chain(self.next_look_at_the_check())
            .chain(cameras)
            .chain(spools)
            .chain(lights)
            .chain(self.elsewhere.quiet_at())
            .chain(self.cartographer.quiet_at())
            .min()
    }

    pub fn next_frame(&mut self) -> Option<String> {
        self.outgoing.pop_front()
    }

    pub fn take_changes(&mut self) -> Changes {
        mem::take(&mut self.changes)
    }

    pub fn call<C: Call>(&mut self, call: &C) -> Result<Ticket<C::Reply>, SessionError>
    where
        C::Reply: Send + Sync + 'static,
    {
        if self.phase == Phase::Offline {
            return Err(SessionError::NotConnected);
        }

        let id = self.send(call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(id), C::METHOD);

        self.pending.insert(id, Pending::Caller(caller));

        Ok(ticket)
    }

    pub fn emergency_stop(&mut self) -> Result<Ticket<Acknowledged>, SessionError> {
        let ticket = self.call(&EmergencyStop {})?;

        self.note_our_stop(self.now, &ticket);

        Ok(ticket)
    }

    pub fn offer(&self, action: &Action) -> Offer {
        match action {
            Action::Files(work) => work.offer(self),
            Action::Queue(work) => work.offer(self),
            Action::SetUp(work) => work.offer(self),
            Action::Machine(deed) => deed.offer(self),
            Action::Timelapse(deed) => deed.offer(self),
            Action::Camera(deed) => deed.offer(self),
            Action::Users(deed) => deed.offer(self),
            Action::Spool(deed) => deed.offer(self),
            Action::Lights(deed) => deed.offer(self),
            Action::Receiver(deed) => deed.offer(self),
            Action::Settings(deed) => deed.offer(self),
            Action::Update(deed) => deed.offer(self),
            Action::Cartographer(deed) => deed.offer(self),
            _ => action.offer(self.phase, &self.printer),
        }
    }

    pub fn press(
        &mut self,
        now: Duration,
        action: &Action,
        agreed_to: Option<&Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        match self.offer(action) {
            Offer::Refused(reason) => return Err(SessionError::NotOffered(reason)),

            Offer::Ask(question) if agreed_to != Some(&question) => {
                self.look_up_the_check(action);
                self.ask_what_is_lost(action);

                let question = self.offer(action).question().cloned().unwrap_or(question);

                return Err(SessionError::NotAgreedTo(question));
            }

            Offer::Ask(_) | Offer::Ready => {}
        }

        if let Some(reason) = self.refuses_a_yes(action) {
            return Err(SessionError::NotOffered(reason));
        }

        match action
            .order(&self.printer)
            .map_err(SessionError::NotOffered)?
        {
            Order::EmergencyStop => self.emergency_stop(),

            Order::Gcode(script) => {
                let ticket = self.run(now, script, Origin::Pressed)?;

                self.note_the_light(action, &ticket);
                self.note_the_measurement(action, &ticket);
                self.note_the_cartographer(action, &ticket);

                Ok(ticket)
            }

            Order::Move { script, put_back } => {
                let ticket = self.run(now, script, Origin::Pressed)?;

                self.ask(&RunGcode { script: put_back }, Step::PutBack);

                Ok(ticket)
            }

            Order::Pause => {
                let ticket = self.call(&PausePrint {})?;

                self.note_our_pause(now, &ticket);

                Ok(ticket)
            }

            Order::Resume => self.call(&ResumePrint {}),
            Order::Cancel => self.call(&CancelPrint {}),
            Order::Start { file } => self.call(&StartPrint { filename: file }),
            Order::DeletePrint { id } => self.delete_print(id),

            Order::Files(work) => {
                let tasks = work.tasks(self).map_err(SessionError::NotOffered)?;

                Ok(self.work_on_files(tasks))
            }

            Order::Queue(work) => {
                let errand = work.errand(self).map_err(SessionError::NotOffered)?;

                self.work_on_the_queue(errand)
            }

            Order::SetUp(work) => self.set_up_klipper(work),
            Order::Machine(deed) => self.work_on_the_machine(deed),
            Order::Timelapse(deed) => self.work_on_the_timelapse(deed, agreed_to.cloned()),
            Order::Camera(deed) => self.work_on_the_cameras(deed),
            Order::Users(deed) => self.manage_users(deed),
            Order::Spool(deed) => self.choose_a_spool(&deed),
            Order::Lights(deed) => self.work_on_the_lights(deed, agreed_to.cloned()),
            Order::Receiver(deed) => self.work_on_the_receivers(deed, agreed_to.cloned()),
            Order::Settings(deed) => self.keep_a_setting(deed, agreed_to.cloned()),

            Order::Update(deed) => self.work_on_the_updates(deed),

            Order::RestartKlipper => {
                let ticket = self.call(&RestartKlipper {})?;

                self.note_our_stop(now, &ticket);

                Ok(ticket)
            }

            Order::RestartFirmware => {
                let ticket = self.call(&RestartFirmware {})?;

                self.note_our_stop(now, &ticket);

                Ok(ticket)
            }

            Order::SaveConfig(save) if self.has_component(TILLER) => self.call(&save),
            Order::SaveConfig(save) => self.save_by_script(now, save),
            Order::CallOffPower => self.call(&CallOffPower {}),
        }
    }

    fn look_up_the_check(&mut self, action: &Action) {
        if !self.checks_files() {
            return;
        }

        let starts = match action {
            Action::Start { file } => Some(file),
            Action::Queue(QueueWork::Start) => self.queue.jobs().first().map(|job| &job.filename),
            _ => None,
        };

        let Some(file) = starts else {
            return;
        };

        let asked = self.printer.asked_check_mut();

        if asked.as_ref().is_none_or(|asked| !asked.is_about(file)) {
            *asked = Some(AskedCheck::about(file));
        }

        self.ask_for_the_check();
    }

    fn ask_for_the_check(&mut self) {
        let Some(asked) = self.printer.asked_check_mut() else {
            return;
        };

        asked.is_asked_for();

        let file = asked.file().to_owned();
        let call = CheckFile {
            filename: file.clone(),
        };

        self.ask(&call, Step::FileCheck { file });
        self.changes.note(Topic::Checks);
    }

    fn took_the_check(&mut self, file: &str, answer: Result<Value, RpcError>) {
        let answer = match reply_to::<CheckFile>(answer) {
            Reply::Told(check) => Ok(check),
            Reply::Failed(words) => Err(words),

            Reply::NotServed => {
                *self.printer.asked_check_mut() = None;
                self.serves_no_checks = true;
                self.follow_the_check(FollowedCheck::starts_over);
                self.changes.note(Topic::Checks);
                return;
            }
        };

        self.the_followed_check_took(file, &answer);

        if let Some(asked) = self.printer.asked_check_mut()
            && asked.is_about(file)
        {
            asked.took(answer);
            self.changes.note(Topic::Checks);
        }
    }

    fn note_the_light(&mut self, action: &Action, ticket: &Ticket<Acknowledged>) {
        if let Action::SetLight { object, led, color } = action
            && let Some(light) = self.light_as_asked(object)
        {
            let light = light.clone().set_to(*led, *color);

            self.lights_asked.ask(light, ticket.clone());
        }
    }

    fn note_the_measurement(&mut self, action: &Action, ticket: &Ticket<Acknowledged>) {
        if matches!(action, Action::ByHand(ByHandDeed::Accept))
            && let Some(mesh) = self.manual_mesh.as_mut()
        {
            mesh.accepted(ticket.id());
        }

        if matches!(action, Action::Mesh(deed) if deed.measures()) {
            let probe = crate::mesh::Probe::of(&self.printer);
            let is_a_scan = probe.scans_by_default();

            self.measurement = Some(Measurement::asked_for(ticket.id(), is_a_scan));

            if probe.contact() == crate::mesh::BedContact::Manual {
                let settings: tiller_protocol::objects::BedMeshSettings = self
                    .printer
                    .status()
                    .setting(objects::BED_MESH)
                    .unwrap_or_default();

                self.manual_mesh = Some(crate::mesh::ManualMesh::started(
                    ticket.id(),
                    settings.point_count(),
                ));
            } else {
                self.manual_mesh = None;
            }

            self.changes.note(Topic::Mesh);
        }
    }

    fn note_the_cartographer(&mut self, action: &Action, ticket: &Ticket<Acknowledged>) {
        match action {
            Action::Cartographer(crate::CartographerDeed::CalibrateScanByHand { model }) => {
                self.cartographer.started(
                    crate::CartographerStepKind::ScanByHand,
                    model.trim().to_ascii_lowercase(),
                    ticket.id(),
                );
                self.changes.note(Topic::Mesh);
            }

            Action::Cartographer(crate::CartographerDeed::CalibrateTouch { model, .. }) => {
                self.cartographer.started(
                    crate::CartographerStepKind::Touch,
                    model.trim().to_ascii_lowercase(),
                    ticket.id(),
                );
                self.changes.note(Topic::Mesh);
            }

            Action::Cartographer(crate::CartographerDeed::CalibrateScanByTouch { model }) => {
                self.cartographer.started(
                    crate::CartographerStepKind::ScanByTouch,
                    model.trim().to_ascii_lowercase(),
                    ticket.id(),
                );
                self.changes.note(Topic::Mesh);
            }

            Action::ByHand(ByHandDeed::Accept) => {
                if self.cartographer.accepted_by_hand(ticket.id()) {
                    self.changes.note(Topic::Mesh);
                }
            }

            Action::ByHand(ByHandDeed::Abort) => {
                if self.cartographer.aborted_by_hand() {
                    self.changes.note(Topic::Mesh);
                }
            }

            _ => {}
        }
    }

    pub fn asks_for_a_stop(text: &str) -> bool {
        text.lines().any(|line| {
            let command = line.split(';').next().unwrap_or_default().trim();

            command
                .split_whitespace()
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case(STOP_AS_GCODE))
        })
    }

    pub fn send_typed(
        &mut self,
        now: Duration,
        text: &str,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        if !Self::asks_for_a_stop(text) {
            return self.run(now, text.to_owned(), Origin::Typed);
        }

        let ticket = self.emergency_stop()?;

        self.note_a_command(now, ticket.id(), text, Origin::Typed);

        Ok(ticket)
    }

    fn run(
        &mut self,
        now: Duration,
        script: String,
        origin: Origin,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let call = RunGcode { script };
        let ticket = self.call(&call)?;

        self.note_a_command(now, ticket.id(), &call.script, origin);
        self.note_what_a_script_does(now, &call.script, &ticket);

        Ok(ticket)
    }

    fn save_by_script(
        &mut self,
        now: Duration,
        save: SaveConfig,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let call = RunGcode {
            script: save.script().to_owned(),
        };
        let number = self.send(&call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), RunGcode::METHOD);

        self.pending.insert(number, Pending::ConfigSave { caller });
        self.note_a_command(now, ticket.id(), &call.script, Origin::Pressed);

        Ok(ticket)
    }

    fn delete_print(&mut self, id: String) -> Result<Ticket<Acknowledged>, SessionError> {
        let call = DeleteJob {
            uid: Some(id.clone()),
            all: false,
        };
        let number = self.send(&call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), DeleteJob::METHOD);

        self.pending
            .insert(number, Pending::Deletion { id, caller });

        Ok(ticket)
    }

    fn work_on_files(&mut self, tasks: Vec<Task>) -> Ticket<Acknowledged> {
        let id = self.pending.next_id();
        let method = tasks.first().map_or("", Task::method);

        let (ticket, caller) = issue(CallId(id), method);

        self.file_work.push(Batch::new(id, caller, tasks));
        self.go_on_with_the_files(id);
        ticket
    }

    fn go_on_with_the_files(&mut self, id: i64) {
        let Some(index) = self.file_work.iter().position(|batch| batch.id == id) else {
            return;
        };

        while let Some(task) = self.file_work[index].next() {
            let about = task.about();
            let sent = match task {
                Task::DeleteFile(call) => self.send(&call),
                Task::DeleteDirectory(call) => self.send(&call),
                Task::Move(call) => self.send(&call),
                Task::NewFolder(call) => self.send(&call),
                Task::Enqueue(call) => self.send(&call),
            };

            match sent {
                Ok(number) => {
                    self.pending
                        .insert(number, Pending::FileTask { batch: id, about });
                }

                Err(unwritable) => self.file_work[index].answered(
                    about,
                    Err(RpcError {
                        code: ErrorCode::INTERNAL,
                        message: unwritable.to_string(),
                    }),
                ),
            }
        }

        if self.file_work[index].is_done() {
            let (id, caller, answer) = self.file_work.swap_remove(index).end();

            self.settle(id, caller, answer.map_err(CallError::Refused));
        }
    }

    fn a_file_task_was_answered(
        &mut self,
        id: i64,
        about: String,
        answer: Result<Value, RpcError>,
    ) {
        if let Some(batch) = self.file_work.iter_mut().find(|batch| batch.id == id) {
            batch.answered(about, answer);
        }

        self.go_on_with_the_files(id);
    }

    fn work_on_the_queue(
        &mut self,
        mut errand: QueueErrand,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let ticket = self.pending.next_id();
        let first = errand
            .next()
            .ok_or(SessionError::NotOffered(QueueReason::Empty.into()))?;

        let (told, caller) = issue(CallId(ticket), first.method());

        self.send_to_the_queue(&first)
            .map(|number| {
                self.pending.insert(
                    number,
                    Pending::QueueTask {
                        ticket,
                        errand,
                        caller,
                    },
                );
                told
            })
            .map_err(SessionError::Unwritable)
    }

    fn send_to_the_queue(&mut self, task: &QueueTask) -> Result<i64, serde_json::Error> {
        match task {
            QueueTask::Order(call) => self.send(call),
            QueueTask::Jump(call) => self.send(call),
            QueueTask::Add(call) => self.send(call),
            QueueTask::Remove(call) => self.send(call),
            QueueTask::Pause => self.send(&PauseJobQueue {}),
            QueueTask::Start => self.send(&StartJobQueue {}),
        }
    }

    fn a_queue_task_was_answered(
        &mut self,
        ticket: i64,
        mut errand: QueueErrand,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        let settled = match answer {
            Ok(value) => {
                errand.was_done(
                    serde_json::from_value::<JobQueueStatus>(value)
                        .ok()
                        .as_ref(),
                );

                match errand.next().map(|next| self.send_to_the_queue(&next)) {
                    Some(Ok(number)) => {
                        self.pending.insert(
                            number,
                            Pending::QueueTask {
                                ticket,
                                errand,
                                caller,
                            },
                        );
                        return;
                    }

                    Some(Err(unwritable)) => Err(RpcError {
                        code: ErrorCode::INTERNAL,
                        message: unwritable.to_string(),
                    }),

                    None => Ok(serde_json::json!("ok")),
                }
            }

            Err(refusal) => Err(refusal),
        };

        if settled.is_err() || !self.has_component(TILLER) {
            self.look_at_the_queue_again();
        }

        self.settle(ticket, caller, settled.map_err(CallError::Refused));
    }

    fn note_a_command(&mut self, now: Duration, id: CallId, text: &str, origin: Origin) {
        let serial = self.console.command(now, text, origin);

        if origin == Origin::Typed {
            self.typed.insert(id.0, serial);
        }

        self.changes.note(Topic::Console);
    }

    fn send<C: Call>(&mut self, call: &C) -> Result<i64, serde_json::Error> {
        let id = self.pending.next_id();
        let frame = serde_json::to_string(&Request::of(call, Id::Number(id))?)?;

        if C::METHOD == EmergencyStop::METHOD {
            self.outgoing.push_front(frame);
        } else {
            self.outgoing.push_back(frame);
        }

        Ok(id)
    }

    fn ask<C: Call>(&mut self, call: &C, step: Step) {
        if let Ok(id) = self.send(call) {
            self.pending.insert(id, Pending::Own(step));
        }
    }

    fn advance(&mut self, now: Duration) {
        self.now = now;

        if self.options.overview_only {
            return;
        }

        if self.phase == Phase::Live {
            if self.temperatures.record(now, || self.printer.readings()) {
                self.changes.note(Topic::Temperatures);
            }

            if self.sensors.record(now) {
                self.changes.note(Topic::Sensors);
            }
        }

        if self.phase != Phase::Offline {
            self.change_the_computer(|computer| computer.is_still_there(now));
        }
    }

    fn enter(&mut self, phase: Phase) {
        if self.phase != phase {
            self.changes.note(Topic::Phase);
        }

        self.phase = phase;
        self.retry = match phase {
            Phase::Offline | Phase::Live => None,
            Phase::Opening => Some(self.retry_after(LONGEST_STEP)),
            Phase::Waiting | Phase::Refused => Some(self.retry_after(POLL)),
        };

        if self.options.overview_only {
            return;
        }

        if phase == Phase::Live {
            self.follow_the_check(FollowedCheck::wants_an_answer);
            self.temperatures.resume(self.now);
            self.sensors.resume(self.now);
        } else {
            self.temperatures.interrupt();
            self.sensors.interrupt();
            self.sensors.leaves_live();
        }

        if phase == Phase::Refused {
            self.change_prints(PrintHistory::try_again);
            self.change_files(Files::try_again);
            self.change_queue(PrintQueue::try_again);
            self.change_setup(KlipperSetup::try_again);
            self.change_the_computer(Computer::try_again);
            self.change_timelapse(Timelapse::try_again);
            self.change_cameras(Cameras::try_again);
            self.change_spools(Spools::try_again);
            self.change_lights(Lights::try_again);
            self.change_sensors(Sensors::try_again);
            self.change_updates(Updates::try_again);
        }

        self.read_the_history();
        self.read_the_files();
        self.read_the_queue();
        self.read_the_setup();
        self.read_the_computer();
        self.read_the_timelapse();
        self.read_the_cameras();
        self.read_the_spools();
        self.read_the_lights();
        self.read_the_sensors();
        self.read_the_receivers();
        self.read_the_settings();
        self.read_the_updates();
        self.follow_the_check(|_| {});
    }

    fn change_files<T>(&mut self, change: impl FnOnce(&mut Files) -> T) -> T {
        let before = self.files.revision();
        let result = change(&mut self.files);

        if self.files.revision() != before {
            self.changes.note(Topic::Files);
        }

        result
    }

    fn read_the_files(&mut self) {
        if !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        match self.files.next_reading() {
            Some(FileReading::Roots) => {
                self.ask(&ListRoots {}, Step::Files(FileReading::Roots));
            }

            Some(FileReading::Folder(path)) => {
                let call = GetDirectory {
                    path: Some(path.to_string()),
                    extended: true,
                };

                self.ask(&call, Step::Files(FileReading::Folder(path)));
            }

            Some(FileReading::Details(path)) => {
                let call = GetMetadata {
                    filename: path.in_its_root().to_owned(),
                };

                self.ask(&call, Step::Files(FileReading::Details(path)));
            }

            None => {}
        }
    }

    fn took_files(&mut self, reading: &FileReading, answer: Result<Value, RpcError>) {
        self.change_files(|files| match reading {
            FileReading::Roots => files.took_the_roots(reply_to::<ListRoots>(answer)),

            FileReading::Folder(path) => {
                files.took_a_folder(path, reply_to::<GetDirectory>(answer));
            }

            FileReading::Details(path) => {
                files.took_the_details(path, reply_to::<GetMetadata>(answer));
            }
        });
        self.read_the_files();
    }

    fn change_queue<T>(&mut self, change: impl FnOnce(&mut PrintQueue) -> T) -> T {
        let before = self.queue.revision();
        let result = change(&mut self.queue);

        if self.queue.revision() != before {
            self.changes.note(Topic::Queue);
        }

        result
    }

    pub fn look_at_the_queue_again(&mut self) {
        self.change_queue(PrintQueue::look_again);
        self.read_the_queue();
    }

    fn read_the_queue(&mut self) {
        if !self.queue.is_used() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if self.server.is_some() && !self.has_component(JOB_QUEUE) {
            self.change_queue(PrintQueue::is_not_served);
            return;
        }

        let tells_who = self.has_component(TILLER);

        while let Some(reading) = self.queue.next_reading(tells_who) {
            let step = Step::Queue(reading.clone());

            match reading {
                QueueReading::Status => self.ask(&GetJobQueue {}, step),
                QueueReading::People => self.ask(&GetQueuePeople {}, step),
                QueueReading::Settings => self.ask(&GetServerConfig {}, step),
                QueueReading::Details(filename) => self.ask(&GetMetadata { filename }, step),
            }
        }
    }

    fn took_the_queue(&mut self, reading: &QueueReading, answer: Result<Value, RpcError>) {
        self.change_queue(|queue| match reading {
            QueueReading::Status => queue.took_the_status(reply_to::<GetJobQueue>(answer)),
            QueueReading::People => queue.took_the_people(reply_to::<GetQueuePeople>(answer)),
            QueueReading::Settings => queue.took_the_settings(reply_to::<GetServerConfig>(answer)),

            QueueReading::Details(file) => {
                queue.took_the_details(file, reply_to::<GetMetadata>(answer));
            }
        });
        self.learn_why_the_queue_waits();
        self.read_the_queue();
    }

    fn learn_why_the_queue_waits(&mut self) {
        let before = self.queue.revision();

        self.queue.learn_why(|| Halted::last_told_in(&self.console));

        if self.queue.revision() != before {
            self.changes.note(Topic::Queue);
        }
    }

    fn change_prints<T>(&mut self, change: impl FnOnce(&mut PrintHistory) -> T) -> T {
        let before = self.prints.revision();
        let result = change(&mut self.prints);

        if self.prints.revision() != before {
            self.changes.note(Topic::Prints);
        }

        result
    }

    fn read_the_history(&mut self) {
        if !self.prints.is_used() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if self.server.is_some() && !self.has_component(HISTORY) {
            if !self.prints.is_absent() {
                self.change_prints(PrintHistory::is_not_served);
            }

            return;
        }

        if let Some(page) = self.prints.next_page() {
            self.ask(&page, Step::Prints);
        }

        if self.prints.asks_for_totals() {
            self.ask(&GetJobTotals {}, Step::PrintTotals);
        }

        if let Some(one) = self.prints.asks_for_one() {
            self.ask(&one, Step::OnePrint);
        }

        if self.prints.asks_for_prices() {
            self.ask(&Drawer::Prices.everything_on_it(), Step::Prices);
        }
    }

    fn print_was_deleted(
        &mut self,
        id: &str,
        answer: Result<Value, RpcError>,
    ) -> Result<Value, CallError> {
        match answer {
            Ok(_) => {
                self.change_prints(|prints| prints.deleted(id));
                Ok(serde_json::json!("ok"))
            }

            Err(refusal) => {
                if refusal.code == ErrorCode::METHOD_NOT_FOUND {
                    self.change_prints(PrintHistory::begin_again);
                    self.read_the_history();
                }

                Err(CallError::Refused(refusal))
            }
        }
    }

    fn retry_after(&self, after: Duration) -> Retry {
        Retry {
            since: self.now,
            after,
        }
    }

    fn answered(&mut self, response: Response) {
        let Some(Id::Number(id)) = response.id else {
            return;
        };

        match self.pending.take(id) {
            Some(Pending::Caller(caller)) => {
                self.settle(
                    id,
                    caller,
                    response.into_result().map_err(CallError::Refused),
                );
            }

            Some(Pending::ConfigSave { caller }) => {
                self.settle(id, caller, unless_klipper_left(response.into_result()));
            }

            Some(Pending::Deletion { id: print, caller }) => {
                let answer = self.print_was_deleted(&print, response.into_result());

                self.settle(id, caller, answer);
            }

            Some(Pending::Keeping(keeping)) => {
                self.a_write_was_answered(keeping, response.into_result());
            }

            Some(Pending::FileTask { batch, about }) => {
                self.a_file_task_was_answered(batch, about, response.into_result());
            }

            Some(Pending::QueueTask {
                ticket,
                errand,
                caller,
            }) => {
                self.a_queue_task_was_answered(ticket, errand, caller, response.into_result());
            }

            Some(Pending::SetUp { caller }) => {
                let answer = self.klipper_was_set_up(response.into_result());

                self.settle(id, caller, answer);
            }

            Some(Pending::PutAside { caller }) => {
                let answer = self.setup_was_put_aside(response.into_result());

                self.settle(id, caller, answer);
            }

            Some(Pending::Machine { deed, caller }) => {
                let answer = self.a_machine_deed_was_answered(&deed, response.into_result());

                self.settle(id, caller, answer);
            }

            Some(Pending::TimelapseSettings(callers)) => {
                self.the_timelapse_settings_were_answered(callers, response.into_result());
            }

            Some(Pending::Timelapse { ticket, caller }) => {
                self.a_timelapse_deed_was_answered(ticket, caller, response.into_result());
            }

            Some(Pending::Camera { caller }) => {
                self.a_camera_deed_was_answered(id, caller, response.into_result());
            }

            Some(Pending::CameraErrand) => {
                self.a_camera_errand_was_answered(response.into_result());
            }

            Some(Pending::Update { deed, caller }) => {
                self.an_update_was_answered(id, &deed, caller, response.into_result());
            }

            Some(Pending::Receiver {
                ticket,
                deed,
                caller,
                subject,
            }) => {
                self.a_receiver_deed_was_answered(
                    ticket,
                    deed,
                    caller,
                    subject,
                    response.into_result(),
                );
            }

            Some(Pending::User { caller, show }) => {
                self.took_user_answer(id, caller, show, response.into_result());
            }

            Some(Pending::Spool { caller }) => {
                self.a_spool_was_chosen(id, caller, response.into_result());
            }

            Some(Pending::Lights {
                ticket,
                draft,
                caller,
            }) => {
                self.a_lights_deed_was_answered(ticket, draft, caller, response.into_result());
            }

            Some(Pending::LightsPreview) => {
                self.a_preview_was_answered(response.into_result());
            }

            Some(Pending::Own(step)) => self.took(step, response.into_result()),
            None => {}
        }
    }

    fn settle(&mut self, id: i64, caller: Box<dyn Settle>, answer: Result<Value, CallError>) {
        let method = caller.method();
        let problem = caller.settle(answer);

        if self
            .measurement
            .take_if(|measurement| measurement.ends_with(CallId(id)))
            .is_some()
        {
            self.elsewhere.has_ended();
            self.changes.note(Topic::Mesh);
        }

        if problem.is_some()
            && self
                .manual_mesh
                .take_if(|mesh| mesh.ends_with(CallId(id)))
                .is_some()
        {
            self.changes.note(Topic::Mesh);
        }

        if self
            .cartographer
            .settled(CallId(id), problem.as_ref(), &self.printer)
        {
            self.changes.note(Topic::Mesh);
        }

        if let Some(command) = self.typed.remove(&id)
            && let Some(problem) = &problem
        {
            let words = Notice::of_a_problem(method, problem).words;

            self.console.went_wrong(self.now, command, &words);
            self.changes.note(Topic::Console);
        }

        self.changes.answers.push(Answer {
            call: CallId(id),
            method,
            problem,
        });
    }

    fn klipper_said(&mut self, line: &str) {
        self.console.response(self.now, line);
        self.changes.note(Topic::Console);

        let halted = self.console.entries().next_back().and_then(Halted::told_in);

        if let Some(halted) = halted {
            self.change_queue(|queue| queue.heard_why(halted));
        }

        let is_told_elsewhere = self.elsewhere.heard(self.now, line, &self.printer);
        let is_told = self
            .measurement
            .as_mut()
            .map_or(is_told_elsewhere, |measurement| measurement.heard(line));
        let is_told_by_hand = self
            .manual_mesh
            .as_mut()
            .is_some_and(|mesh| mesh.heard(line));
        let is_told_cartographer = self.cartographer.heard(self.now, line, &self.printer);

        if is_told || is_told_by_hand || is_told_cartographer {
            self.changes.note(Topic::Mesh);
        }
    }

    fn notified(&mut self, notification: Notification) {
        match notification {
            Notification::KlippyReady | Notification::KlippyDisconnected
                if self.introduction.is_under_way() => {}

            Notification::KlippyReady => {
                self.enter(Phase::Opening);
                self.look_for_klipper();
            }

            Notification::KlippyShutdown => {
                let told = self.printer.webhooks();
                let message = told
                    .filter(|told| told.state == KlippyState::Shutdown)
                    .map(|told| told.message);

                self.set_klippy(KlippyState::Shutdown, message.unwrap_or_default());
                self.ask(&GetPrinterInfo {}, Step::ReasonKlipperIsNotReady);
            }

            Notification::KlippyDisconnected => {
                self.pending.forget_own();
                self.lose_klipper();
                self.enter(Phase::Waiting);
            }

            Notification::StatusUpdate { status, .. } => self.heard_of_the_status(status),

            Notification::UserLoggedOut { user } | Notification::UserDeleted { user } => {
                self.somebody_was_signed_out(&user.username);
                self.users_changed();
            }

            _ if self.options.overview_only => {}

            Notification::GcodeResponse { line } => self.klipper_said(&line),

            Notification::HistoryChanged { change } => {
                self.change_files(|files| files.heard_of_a_print(&change.job));
                self.change_prints(|prints| prints.heard_of(change.job));
                self.read_the_history();
                self.a_print_was_heard_of();
            }

            Notification::FileListChanged { change } => self.heard_of_the_files(&change),

            Notification::FileChecked { check } => {
                self.a_file_was_checked(&check.filename);

                if self
                    .printer
                    .asked_check()
                    .is_some_and(|asked| asked.is_about(&check.filename))
                {
                    self.ask_for_the_check();
                }
            }

            Notification::JobQueueChanged { change } => {
                self.change_queue(|queue| queue.heard_of(change));

                if self.has_component(TILLER) {
                    self.read_the_queue();
                } else {
                    self.look_at_the_queue_again();
                }
            }

            Notification::WaitingPowerChanged { now } => self.set_waiting_power(now),

            Notification::PowerChanged { device } => {
                self.change_the_computer(|computer| computer.power_changed(device));
            }

            Notification::ServiceStateChanged { services } => {
                self.change_the_computer(|computer| computer.services_changed(services));
            }

            Notification::CpuThrottled { state } => {
                self.change_the_computer(|computer| computer.is_throttled(state));
            }

            Notification::ProcStatUpdate { stats } => self.heard_of_the_load(&stats),

            Notification::Timelapse { event } => self.heard_of_the_timelapse(event),
            Notification::UpdateResponded { response } => self.heard_of_an_update(&response),
            Notification::UpdatesRefreshed { status } => self.heard_of_the_updates(*status),
            Notification::CamerasChanged { change } => self.heard_of_our_cameras(change.cameras),

            Notification::SettingsChanged { change } => {
                self.heard_of_new_writing(&change.namespace);
            }

            Notification::WebcamsChanged { list } => {
                self.heard_of_the_cameras(&list.webcams);
                self.heard_of_the_webcams(&list.webcams);
            }

            Notification::ActiveSpoolSet { now } => self.heard_of_the_active_spool(now),

            Notification::SpoolmanStatusChanged { now } => {
                self.heard_of_spoolman(now.spoolman_connected);
            }

            Notification::LightsChanged { now } => self.heard_of_the_lights(*now),

            Notification::SensorsChanged { changed } => self.heard_of_the_sensors(&changed),

            Notification::UserCreated { .. } => self.users_changed(),

            Notification::AgentEvent { .. }
            | Notification::AnnouncementsChanged { .. }
            | Notification::AnnouncementDismissed { .. }
            | Notification::AnnouncementWoke { .. }
            | Notification::Unrecognised { .. } => {}
        }
    }

    fn heard_of_the_files(&mut self, change: &FileChange) {
        self.change_prints(|prints| prints.follow_a_file(change));
        self.change_files(|files| files.follow(change));
        self.read_the_files();
        self.change_queue(|queue| queue.follow_a_file(change));
        self.read_the_queue();
        self.the_setup_follows_a_file(change);
        self.the_check_follows_a_file(change);

        if let Some(asked) = self.printer.asked_check_mut()
            && asked.is_touched_by(change)
        {
            asked.starts_over();
            self.ask_for_the_check();
        }
    }

    fn heard_of_the_status(&mut self, status: StatusTree) {
        self.changes
            .objects
            .extend(status.names().map(str::to_owned));

        let tells_of_klipper = status.raw(objects::WEBHOOKS).is_some();
        let tells_of_the_mesh = status.raw(objects::BED_MESH).is_some();
        let tells_of_cartographer = status.raw(objects::CARTOGRAPHER).is_some();
        let tells_of_config = status.raw(objects::CONFIGFILE).is_some();
        let tells_of_toolhead = status.raw(objects::TOOLHEAD).is_some();
        let tells_of_manual_probe = status.raw(objects::MANUAL_PROBE).is_some();

        let was_too_hot = touch_temperature_problem(&self.printer);
        let was_homed = self.printer.toolhead().homed_axes.clone();

        self.lights_asked.reported(&status);
        self.printer.merge(status);

        if tells_of_klipper {
            self.believe_webhooks();
        }

        if tells_of_the_mesh {
            self.follow_the_mesh();
        }

        if tells_of_manual_probe {
            self.follow_the_manual_probe();
        }

        let is_cartographer = Probe::of(&self.printer) == Probe::Cartographer;
        let cartographer_followed = self.cartographer.follow(self.now, &self.printer);

        let cartographer_changed = cartographer_followed
            || tells_of_cartographer
            || (is_cartographer
                && (tells_of_config
                    || touch_temperature_problem(&self.printer) != was_too_hot
                    || (tells_of_toolhead && self.printer.toolhead().homed_axes != was_homed)));

        if cartographer_changed {
            self.changes.note(Topic::Mesh);
        }

        if self.options.overview_only {
            return;
        }

        self.follow_the_file();
        self.follow_the_job_for_the_timelapse();
        self.follow_the_job_for_the_spools();
    }

    fn follow_the_mesh(&mut self) {
        if self.elsewhere.sight().is_none() {
            return;
        }

        if self.printer.bed_mesh().is_loaded() {
            self.elsewhere.has_ended();
        }

        self.changes.note(Topic::Mesh);
    }

    fn follow_the_manual_probe(&mut self) {
        let is_active = self.printer.manual_probe().is_active;

        if let Some(mesh) = self.manual_mesh.as_mut()
            && !mesh.follow(is_active)
        {
            self.manual_mesh = None;
        }

        self.changes.note(Topic::Mesh);
    }

    fn look_for_klipper(&mut self) {
        self.introduction.has_ended();
        self.pending.forget_own();
        self.retry = Some(self.retry_after(match self.phase {
            Phase::Opening => LONGEST_STEP,
            _ => POLL,
        }));
        self.ask(&GetServerInfo {}, Step::ServerInfo);
    }

    fn took_the_printer(
        &mut self,
        heard: Heard<<SubscribeObjects as Call>::Reply>,
        asked_for: Extent,
    ) {
        if matches!(heard, Heard::Told(_) | Heard::NotServed) {
            self.known = asked_for;
        }

        match heard {
            Heard::Told(subscribed) => {
                let known = self.printer.status().names().map(str::to_owned);

                self.changes.objects.extend(known);
                self.changes
                    .objects
                    .extend(subscribed.status.names().map(str::to_owned));
                self.asked_about = None;
                self.printer.replace(subscribed.status);
                self.believe_webhooks();
                self.go_live();
            }

            Heard::NotServed => self.go_live(),
            Heard::Refused(_) => self.enter(Phase::Waiting),
        }
    }

    fn took_a_page_of_prints(&mut self, answer: Result<Value, RpcError>) {
        let heard = match reply_to::<ListJobs>(answer) {
            Reply::Told(list) => Reply::Told(list.jobs),
            Reply::NotServed => Reply::NotServed,
            Reply::Failed(words) => Reply::Failed(words),
        };

        self.change_prints(|prints| prints.took_a_page(heard));
        self.read_the_history();
    }

    fn took_the_prices(&mut self, answer: Result<Value, RpcError>) {
        let prices = match reply_to::<GetItem>(answer) {
            Reply::Told(item) => Ok(Prices::kept(&item.value)),
            Reply::NotServed => Ok(Prices::default()),
            Reply::Failed(words) => Err(words),
        };

        self.change_prints(|prints| prints.took_the_prices(prices));
        self.read_the_history();
    }

    fn took(&mut self, step: Step, answer: Result<Value, RpcError>) {
        match step {
            Step::PutBack => {}
            Step::Files(reading) => self.took_files(&reading, answer),
            Step::Queue(reading) => self.took_the_queue(&reading, answer),
            Step::Setup(reading) => self.took_the_setup(reading, answer),
            Step::Computer(reading) => self.took_the_computer(reading, answer),
            Step::Timelapse(reading) => self.took_the_timelapse(reading, answer),
            Step::Updates(reading) => self.took_the_updates(&reading, answer),
            Step::Cameras(reading) => self.took_the_cameras(&reading, answer),
            Step::Users => self.took_users(answer),
            Step::Spools(reading) => self.took_the_spools(&reading, answer),
            Step::Lights => self.took_the_lights(answer),
            Step::Sensors(reading) => self.took_the_sensors(reading, answer),
            Step::Receivers => self.took_the_receivers(answer),

            Step::Prints => self.took_a_page_of_prints(answer),

            Step::PrintTotals => {
                if let Heard::Told(totals) = heard::<GetJobTotals>(answer) {
                    self.change_prints(|prints| prints.took_the_totals(totals.job_totals));
                }
            }

            Step::OnePrint => {
                let job = match heard::<GetJob>(answer) {
                    Heard::Told(found) => Some(found.job),
                    Heard::NotServed | Heard::Refused(_) => None,
                };

                self.change_prints(|prints| prints.took_the_looked_up(job));
            }

            Step::Prices => self.took_the_prices(answer),

            Step::Settings => self.took_the_settings(answer),
            Step::PresetsOf(app) => self.took_presets_of(app, answer),

            Step::WaitingPower => self.took_the_waiting_power(heard::<GetWaitingPower>(answer)),

            Step::FileCheck { file } => self.took_the_check(&file, answer),

            Step::LogIn => self.took_the_login(heard::<LogIn>(answer)),
            Step::Renew => self.took_a_new_token(heard::<RefreshToken>(answer)),
            Step::LogOut => self.introduce(),

            Step::Identify { shows_a_key } => {
                self.took_the_introduction(shows_a_key, answer.err().as_ref());
            }

            #[cfg(not(target_arch = "wasm32"))]
            Step::PrinterProof(asked) => {
                if let Heard::Told(proof) =
                    heard::<tiller_protocol::calls::access::ProveIdentity>(answer)
                {
                    self.recognised_by(crate::recognition::verified_key(&asked, proof));
                }
            }

            Step::ServerInfo => self.took_server_info(heard::<GetServerInfo>(answer)),
            Step::PrinterInfo => self.took_printer_info(heard::<GetPrinterInfo>(answer)),

            Step::ReasonKlipperIsNotReady => {
                if let Heard::Told(info) = heard::<GetPrinterInfo>(answer)
                    && info.state != KlippyState::Ready
                {
                    self.set_klippy(info.state, info.state_message.clone());
                    self.meet(info);
                }
            }

            Step::ListObjects => match heard::<ListObjects>(answer) {
                Heard::Told(list) => self.subscribe(list.objects),
                Heard::NotServed => self.subscribe(USUAL_OBJECTS.map(str::to_owned).into()),
                Heard::Refused(_) => self.enter(Phase::Waiting),
            },

            Step::Subscribe(asked_for) => {
                self.took_the_printer(heard::<SubscribeObjects>(answer), asked_for);
            }

            Step::ServerConfig => {
                if let Heard::Told(config) = heard::<GetServerConfig>(answer) {
                    self.port = self.ways.learn_the_one_away(&config);
                    self.changes.note(Topic::Ways);
                }
            }

            Step::SystemInfo => self.took_the_system_info(heard::<GetSystemInfo>(answer)),

            Step::GcodeHelp => {
                if let Heard::Told(help) = heard::<GetGcodeHelp>(answer) {
                    self.help = help;
                }
            }

            Step::TemperatureStore => {
                if let Heard::Told(store) = heard::<GetTemperatureStore>(answer) {
                    self.temperatures.seed(self.now, &store);
                    self.changes.note(Topic::Temperatures);
                }
            }

            Step::GcodeStore => {
                if let Heard::Told(store) = heard::<GetGcodeStore>(answer) {
                    self.took_the_console(store.gcode_store);
                }
            }

            Step::Metadata { file } => {
                if let Heard::Told(metadata) = heard::<GetFileMetadata>(answer)
                    && self.printer.job().file == file
                {
                    self.printer.set_metadata(Some(metadata));
                    self.changes.note(Topic::PrintedFile);
                }
            }
        }
    }

    fn took_the_console(&mut self, stored: Vec<StoredGcode>) {
        self.elsewhere = Elsewhere::read(self.now, &stored, &self.printer);

        let saw_cartographer = self
            .cartographer
            .read_history(self.now, &stored, &self.printer);

        if self.elsewhere.sight().is_some() || saw_cartographer {
            self.changes.note(Topic::Mesh);
        }

        self.console.seed(stored);
        self.changes.note(Topic::Console);
        self.learn_why_the_queue_waits();
    }

    fn took_server_info(&mut self, heard: Heard<ServerInfo>) {
        let info = match heard {
            Heard::Told(info) => info,

            Heard::NotServed => {
                self.read_the_printer();
                return;
            }

            Heard::Refused(refusal)
                if is_about_who_we_are(&refusal) && self.introduction.is_asked() =>
            {
                self.introduce();
                return;
            }

            Heard::Refused(refusal) => {
                self.refusal = Some(refusal);
                self.introduction.was_not_enough();
                self.enter(Phase::Refused);
                return;
            }
        };

        let state = info.klippy_state;
        let is_connected = info.klippy_connected;

        self.refusal = None;

        let warned_before = self.server.as_ref().map_or(0, how_much_it_warns);

        if warned_before != how_much_it_warns(&info) {
            self.changes.note(Topic::Machine);
        }

        self.server = Some(info);

        if !self.options.overview_only {
            self.learn_what_is_served();
        }

        self.note_identity();

        if matches!(state, KlippyState::Ready | KlippyState::Shutdown) {
            self.read_the_printer();
            return;
        }

        if state != self.printer.klippy().state {
            self.set_klippy(state, String::new());
        }

        self.enter(Phase::Waiting);

        if is_connected {
            self.ask(&GetPrinterInfo {}, Step::ReasonKlipperIsNotReady);
        }
    }

    fn read_the_printer(&mut self) {
        self.enter(Phase::Opening);
        self.ask(&GetPrinterInfo {}, Step::PrinterInfo);
    }

    fn took_printer_info(&mut self, heard: Heard<PrinterInfo>) {
        match heard {
            Heard::Told(info) => {
                let state = info.state;

                self.set_klippy(state, info.state_message.clone());
                self.meet(info);

                if matches!(state, KlippyState::Ready | KlippyState::Shutdown) {
                    self.ask_for_the_objects();
                } else {
                    self.enter(Phase::Waiting);
                }
            }

            Heard::NotServed => {
                let state = self
                    .server
                    .as_ref()
                    .map_or(KlippyState::Ready, |server| server.klippy_state);

                self.set_klippy(state, String::new());
                self.ask_for_the_objects();
            }

            Heard::Refused(_) => {
                self.lose_klipper();
                self.enter(Phase::Waiting);
            }
        }
    }

    fn ask_for_the_objects(&mut self) {
        self.ask(&ListObjects {}, Step::ListObjects);
    }

    fn subscribe(&mut self, names: Vec<String>) {
        let objects: ObjectSelection = if self.options.overview_only {
            names
                .into_iter()
                .filter_map(|name| {
                    let fields = crate::overview::fields(&name)?;

                    Some((name, Some(fields)))
                })
                .collect()
        } else {
            names.into_iter().map(|name| (name, None)).collect()
        };

        self.ask(
            &SubscribeObjects { objects },
            Step::Subscribe(self.wanted()),
        );
    }

    fn took_the_system_info(&mut self, heard: Heard<SystemInfoReply>) {
        let Heard::Told(reply) = heard else {
            return;
        };

        self.ways
            .learn_the_one_at_home(&reply.system_info, self.port);
        self.likeness = Some(Likeness {
            hostname: self
                .host
                .as_ref()
                .map(|host| host.hostname.clone())
                .filter(|hostname| !hostname.is_empty()),
            public_key: self.public_key.clone(),
            hardware: Likeness::hardware_of(&reply.system_info),
            needs_no_key: !self.has_shown_its_key(),
        });
        self.changes.note(Topic::Ways);
    }

    fn meet(&mut self, host: PrinterInfo) {
        if !host.hostname.is_empty() {
            self.hostname = Some(host.hostname.clone());
        }

        self.host = Some(host);
    }

    fn go_live(&mut self) {
        if let Some(Remembered { printer, .. }) = self.remembered.take() {
            let gone = printer.status().names().map(str::to_owned);

            self.changes.objects.extend(gone);
        }

        self.enter(Phase::Live);

        if self.known != self.wanted() {
            return self.ask_for_the_objects();
        }

        if self.options.overview_only {
            if self.options.learns_the_ways {
                self.ask(&GetSystemInfo {}, Step::SystemInfo);
            }

            return;
        }

        self.ask(&GetGcodeHelp {}, Step::GcodeHelp);
        self.ask(&GetTemperatureStore::default(), Step::TemperatureStore);

        if self.options.learns_the_ways {
            self.ask(&GetServerConfig {}, Step::ServerConfig);
            self.ask(&GetSystemInfo {}, Step::SystemInfo);
        }

        if self.has_component(TILLER) {
            self.ask(&GetWaitingPower {}, Step::WaitingPower);
        }

        self.console.store_asked();
        self.ask(
            &GetGcodeStore {
                count: Some(self.console.capacity()),
            },
            Step::GcodeStore,
        );

        self.advance(self.now);
        self.follow_the_file();
    }

    fn follow_the_file(&mut self) {
        let job = self.printer.job();
        let is_active = job.is_active();
        let name = job.file.clone();

        let is_another = self
            .asked_about
            .as_ref()
            .is_none_or(|asked| asked.name != name);
        let has_started = self
            .asked_about
            .as_mut()
            .is_some_and(|asked| !mem::replace(&mut asked.was_active, is_active) && is_active);

        if is_another && self.printer.metadata().is_some() {
            self.printer.set_metadata(None);
            self.changes.note(Topic::PrintedFile);
        }

        if self.phase != Phase::Live || name.is_empty() {
            self.asked_about = None;
        } else if is_another || has_started {
            self.asked_about = Some(AskedFile {
                name: name.clone(),
                was_active: is_active,
            });
            self.ask(
                &GetFileMetadata {
                    filename: name.clone(),
                },
                Step::Metadata { file: name },
            );
        }
    }

    fn took_the_waiting_power(&mut self, heard: Heard<WaitingPower>) {
        if let Heard::Told(power) = heard {
            self.set_waiting_power(power);
        }
    }

    fn set_waiting_power(&mut self, waiting: WaitingPower) {
        if self.printer.set_waiting_power(waiting) {
            self.changes.note(Topic::Power);
        }
    }

    fn believe_webhooks(&mut self) {
        if let Some(told) = self.printer.webhooks() {
            self.set_klippy(told.state, told.message);
        }
    }

    fn set_klippy(&mut self, state: KlippyState, message: String) {
        if self.printer.set_klippy(Klippy { state, message }) {
            self.changes.note(Topic::Klippy);

            if state != KlippyState::Ready {
                let had_points_by_hand = self.manual_mesh.take().is_some();
                let had_cartographer =
                    self.phase != Phase::Offline && self.cartographer.klipper_left(state);

                if self.elsewhere.forget() || had_points_by_hand || had_cartographer {
                    self.changes.note(Topic::Mesh);
                }
            }

            if !matches!(state, KlippyState::Disconnected | KlippyState::Startup) {
                self.the_setup_follows_klipper();
            }
        }
    }

    fn lose_klipper(&mut self) {
        let known = self.printer.status().names().map(str::to_owned);

        self.changes.objects.extend(known);

        if self.printer.metadata().is_some() {
            self.changes.note(Topic::PrintedFile);
        }

        self.asked_about = None;
        self.lights_asked = LightsAsked::default();
        self.change_the_computer(Computer::forget_the_endstops);

        let lost = self.printer.forget();

        if self.remembered.is_none() && lost.has_something_to_show() {
            self.remembered = Some(Remembered {
                printer: lost,
                since: self.now,
            });
        }

        self.set_klippy(KlippyState::Disconnected, String::new());
    }
}

fn how_much_it_warns(server: &ServerInfo) -> usize {
    server.warnings.len() + server.failed_components.len()
}

fn unless_klipper_left(answer: Result<Value, RpcError>) -> Result<Value, CallError> {
    match answer {
        Err(refusal) if refusal.message == KLIPPER_LEFT => Ok(serde_json::json!("ok")),
        answer => answer.map_err(CallError::Refused),
    }
}

fn heard<C: Call>(answer: Result<Value, RpcError>) -> Heard<C::Reply>
where
    C::Reply: DeserializeOwned,
{
    match answer {
        Ok(value) => serde_json::from_value(value).map_or(Heard::NotServed, Heard::Told),
        Err(error) if error.code == ErrorCode::METHOD_NOT_FOUND => Heard::NotServed,
        Err(error) => Heard::Refused(error),
    }
}

fn reply_to<C: Call>(answer: Result<Value, RpcError>) -> Reply<C::Reply>
where
    C::Reply: DeserializeOwned,
{
    match answer {
        Ok(value) => serde_json::from_value(value)
            .map_or_else(|_| Reply::Failed(UNKNOWN_SHAPE.to_owned()), Reply::Told),
        Err(error) if error.code == ErrorCode::METHOD_NOT_FOUND => Reply::NotServed,
        Err(error) => Reply::Failed(error.message),
    }
}

#[cfg(test)]
mod tests;
