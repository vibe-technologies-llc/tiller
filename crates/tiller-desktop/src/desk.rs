use std::{
    collections::{HashMap, HashSet},
    future::ready,
    mem,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Subscription, Task, WeakEntity};
use tiller_client::{
    CloudflarePass, CloudflareSignIn, Credential, FileLayout, FilePath, Likeness, Look, Nearby,
    Notice, Page, Place, Relocation, Session, SigningIn, Staying, Subject, TheKey, Topic, Units,
    format,
};
use tiller_link::{Address, Authorities, LinkError, LookOver, PassNews, Seen, Standing};

use crate::{
    autostart::Autostart,
    connection::{Connection, Destination, Heard, Moved},
    editing::Editing,
    error::{DesktopError, tell},
    lookout::{Sighting, look_out},
    memory::Memory,
    preferences::{
        Allowed, Background, SavedAddress, SavedPrinter, Scrollbars, StopPress, WindowSize,
    },
    vault::{Entry, Errand, Kind, Vault, carry},
};

const SAVED_AFTER: Duration = Duration::from_millis(400);
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);
const NOT_REMEMBERED: &str = "Changes made now are forgotten when tiller closes.";

const KEPT_UNTIL_CLOSING: &str = "tiller uses the key until it closes, and asks for it again after \
                                  a restart.";
const PASS_KEPT_UNTIL_CLOSING: &str = "tiller uses the sign-in until it closes, and asks for it \
                                       again after a restart.";

#[allow(clippy::struct_excessive_bools)]
pub struct Desk {
    memory: Memory,
    autostart: Autostart,
    vault: Rc<dyn Vault>,
    keys: HashMap<Address, Credential>,
    refused_keys: HashSet<Address>,
    passes: HashMap<Address, CloudflarePass>,
    search: Search,
    pass_search: Search,
    errands: Task<()>,
    connection: Option<Entity<Connection>>,
    watched: HashMap<Address, Watched>,
    has_a_tray: bool,
    is_setting_klipper_up: bool,
    shows_parts: bool,
    overview: bool,
    editing: Option<Entity<Editing>>,
    camera_set_up: Option<String>,
    sought: Option<Sought>,
    problem: Option<Arc<LinkError>>,
    untold: Vec<Notice>,
    looking: Option<Looking>,
    moving: Option<Task<()>>,
    saving: Task<()>,
    _quitting: Subscription,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Search {
    #[default]
    NotBegun,
    UnderWay,
    Fruitless,
    Failed {
        words: String,
    },
}

pub struct NewPrinter {
    pub name: String,
    pub address: Address,
    pub is_outside: bool,
    pub credential: Option<Credential>,
    pub pass: Option<CloudflarePass>,
    pub authorities: Authorities,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherWay {
    pub address: Address,
    pub place: Place,
}

struct Watched {
    way: Way,
    connection: WeakEntity<Connection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    is_outside: bool,
    other: Option<SavedAddress>,
    authority: Option<String>,
}

struct Looking {
    nearby: Nearby,
    _task: Task<()>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovedPrinter {
    pub printer: Address,
    pub name: String,
    pub to: Address,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Departure {
    Page(Page),
    Overview,
    Setup,
    Camera(String),
    Printer(Address),
    Removal(Address),
    Closing,
    Quitting,
    Sought(Sought),
}

pub struct HeldBack(pub Departure);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sought {
    File(FilePath),
    Toolpaths(FilePath),
}

impl Way {
    pub fn to(printer: &SavedPrinter) -> Self {
        Self {
            is_outside: printer.is_outside,
            other: printer.other.clone(),
            authority: printer.authority.clone(),
        }
    }
}

impl EventEmitter<Notice> for Desk {}

impl EventEmitter<HeldBack> for Desk {}

impl Desk {
    pub fn new(
        (memory, unread): (Memory, Option<DesktopError>),
        vault: Rc<dyn Vault>,
        cx: &mut Context<Self>,
    ) -> Self {
        let quitting = cx.on_app_quit(|desk, cx| {
            desk.leave(cx);
            ready(())
        });
        #[cfg(not(test))]
        let autostart = Autostart::of_this_system();
        #[cfg(test)]
        let autostart = Autostart::in_test_folder(memory.folder());

        let mut desk = Self {
            memory,
            autostart,
            vault,
            keys: HashMap::new(),
            refused_keys: HashSet::new(),
            passes: HashMap::new(),
            search: Search::default(),
            pass_search: Search::default(),
            errands: Task::ready(()),
            connection: None,
            watched: HashMap::new(),
            has_a_tray: false,
            is_setting_klipper_up: false,
            shows_parts: false,
            overview: false,
            editing: None,
            camera_set_up: None,
            sought: None,
            problem: None,
            untold: unread.iter().map(settings_problem).collect(),
            looking: None,
            moving: None,
            saving: Task::ready(()),
            _quitting: quitting,
        };

        desk.scrollbars().apply(cx);
        desk.connect(cx);
        desk
    }

    pub fn connection(&self) -> Option<&Entity<Connection>> {
        self.connection.as_ref()
    }

    pub fn problem(&self) -> Option<&LinkError> {
        self.problem.as_deref()
    }

    pub fn printers(&self) -> &[SavedPrinter] {
        &self.memory.preferences.printers
    }

    pub fn shown(&self) -> Option<&SavedPrinter> {
        self.memory.preferences.shown_printer()
    }

    pub fn is_known(&self, address: &Address) -> Option<&SavedPrinter> {
        self.memory
            .preferences
            .printers
            .iter()
            .find(|printer| printer.is_at(address))
    }

    pub fn destination_of(&self, address: &Address) -> Destination {
        let known = self.memory.preferences.printer_at(address);

        Destination {
            credential: self.keys.get(address).cloned(),
            pass: self.passes.get(address).cloned(),
            ..known.map_or_else(|| Destination::at(address.clone()), Destination::of)
        }
    }

    pub fn follow(
        &mut self,
        printer: &SavedPrinter,
        cx: &mut Context<Self>,
    ) -> Result<Entity<Connection>, LinkError> {
        let address = &printer.address.0;
        let way = Way::to(printer);

        if let Some(shown) = self
            .connection
            .as_ref()
            .filter(|connection| connection.read(cx).address() == address)
        {
            return Ok(shown.clone());
        }

        if let Some(watched) = self.watched.get(address)
            && watched.way == way
            && let Some(connection) = watched.connection.upgrade()
        {
            return Ok(connection);
        }

        let opened = self.destination_of(address).watch()?;
        let connection = cx.new(|cx| Connection::new(opened, printer, cx));

        cx.subscribe(&connection, |desk, connection, news: &PassNews, cx| {
            let address = connection.read(cx).address().clone();

            if desk.is_known(&address).is_some() {
                desk.follow_the_pass(&address, news.clone(), cx);
            }
        })
        .detach();
        cx.subscribe(&connection, |desk, connection, Heard(changes), cx| {
            if changes.is_about(Topic::Ways) {
                desk.learn_from_a_watched_one(&connection, cx);
            }
        })
        .detach();

        self.watched
            .retain(|_, watched| watched.connection.upgrade().is_some());
        self.watched.insert(
            address.clone(),
            Watched {
                way,
                connection: connection.downgrade(),
            },
        );
        Ok(connection)
    }

    pub fn background(&self) -> &Background {
        &self.memory.preferences.background
    }

    pub fn autostart(&self) -> &Autostart {
        &self.autostart
    }

    #[cfg(all(test, target_os = "linux"))]
    pub fn set_autostart(&mut self, autostart: Autostart, cx: &mut Context<Self>) {
        self.autostart = autostart;
        cx.notify();
    }

    pub fn window_opened(&mut self, cx: &mut Context<Self>) {
        if let Some(connection) = self.connection.clone() {
            self.mind_the_key(&connection, cx);
            self.mind_the_pass(&connection, cx);
        }
    }

    pub fn change_the_background(
        &mut self,
        change: impl FnOnce(&mut Background),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.memory.preferences.background);
        self.save(cx);
        cx.notify();
    }

    pub fn scrollbars(&self) -> Scrollbars {
        self.memory.preferences.scrollbars
    }

    pub fn show_scrollbars(&mut self, scrollbars: Scrollbars, cx: &mut Context<Self>) {
        self.memory.preferences.scrollbars = scrollbars;
        scrollbars.apply(cx);
        self.save(cx);
        cx.notify();
    }

    pub fn stop_press(&self) -> StopPress {
        self.memory.preferences.emergency_stop
    }

    pub fn change_the_stop_press(&mut self, press: StopPress, cx: &mut Context<Self>) {
        self.memory.preferences.emergency_stop = press;
        self.save(cx);
        cx.notify();
    }

    pub fn has_a_tray(&self) -> bool {
        self.has_a_tray
    }

    pub fn learn_of_a_tray(&mut self, has_a_tray: bool, cx: &mut Context<Self>) {
        if self.has_a_tray != has_a_tray {
            self.has_a_tray = has_a_tray;
            cx.notify();
        }
    }

    pub fn has_a_pass_for(&self, printer: &SavedPrinter) -> bool {
        printer.has_pass || self.passes.contains_key(&printer.address.0)
    }

    pub fn pass_search(&self) -> &Search {
        &self.pass_search
    }

    pub fn offered_way(&self, cx: &App) -> Option<OtherWay> {
        let printer = self.shown().filter(|printer| printer.other.is_none())?;
        let connection = self.connection.as_ref()?.read(cx);
        let ways = connection.read(|session| session.ways().clone());

        let (offered, place) = if printer.is_outside {
            (ways.home?, Place::Home)
        } else {
            (ways.away?, Place::Away)
        };
        let address: Address = offered.parse().ok()?;

        let is_declined = printer
            .declined
            .as_ref()
            .is_some_and(|SavedAddress(declined)| *declined == address);

        (!is_declined && address != printer.address.0).then_some(OtherWay { address, place })
    }

    pub fn moved_printer(&self) -> Option<MovedPrinter> {
        let looking = self.looking.as_ref()?;

        self.where_now(self.shown()?, &looking.nearby)
    }

    pub fn where_now(&self, printer: &SavedPrinter, nearby: &Nearby) -> Option<MovedPrinter> {
        let from = printer.at_home()?.plain_socket()?;
        let found = nearby.moved(printer.uuid.as_deref()?, from)?;
        let to: Address = found.address.parse().ok()?;

        let is_declined = printer
            .declined_move
            .as_ref()
            .is_some_and(|SavedAddress(declined)| *declined == to);

        (!is_declined && self.is_known(&to).is_none()).then(|| MovedPrinter {
            printer: printer.address.0.clone(),
            name: printer.name.clone(),
            to,
        })
    }

    pub fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    pub fn learn_announced(&mut self, nearby: &Nearby, cx: &mut Context<Self>) {
        let answering_at_home = self.connection.as_ref().and_then(|connection| {
            let connection = connection.read(cx);

            matches!(connection.standing(), Standing::Connected(Place::Home))
                .then(|| connection.address().clone())
        });
        let taken_by_a_stranger = self.connection.as_ref().and_then(|connection| {
            let connection = connection.read(cx);

            connection.stranger().map(|_| connection.address().clone())
        });
        let mut has_learned = false;

        for printer in &mut self.memory.preferences.printers {
            let announced = printer
                .at_home()
                .and_then(Address::plain_socket)
                .and_then(|socket| nearby.uuid_at(socket));
            let may_replace = answering_at_home.as_ref() == Some(&printer.address.0);

            if taken_by_a_stranger.as_ref() != Some(&printer.address.0)
                && let Some(uuid) = announced
                && printer.uuid.as_deref() != Some(uuid)
                && (printer.uuid.is_none() || may_replace)
            {
                printer.uuid = Some(uuid.to_owned());
                has_learned = true;
            }
        }

        if has_learned {
            self.save(cx);
            cx.notify();
        }
    }

    pub fn use_the_new_address(&mut self, moved: MovedPrinter, cx: &mut Context<Self>) {
        let Some(printer) = self.memory.preferences.printer_at(&moved.printer) else {
            return;
        };
        let from = printer.at_home().cloned();
        let known = printer.likeness.clone().unwrap_or_default();

        let looking = LookOver::start(moved.to.clone(), known.clone(), ANSWERS_WITHIN);

        self.moving = Some(cx.spawn(async move |this, cx| {
            let seen = match looking {
                Ok(looking) => looking.finish().await,
                Err(problem) => Err(problem),
            };

            let _the_app_may_be_gone = this.update(cx, |desk, cx| {
                desk.looked_over(&moved, from.as_ref(), &known, seen, cx);
            });
        }));
        cx.notify();
    }

    pub fn it_is_the_same_printer(&mut self, seen: Likeness, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let connection = connection.read(cx);

        if let Some(printer) = self.memory.preferences.printer_at_mut(connection.address()) {
            printer.likeness = Some(seen.clone());
            connection.take_likeness(seen);
            self.save(cx);
            cx.notify();
        }
    }

    pub fn decline_the_new_address(&mut self, moved: MovedPrinter, cx: &mut Context<Self>) {
        if let Some(printer) = self.memory.preferences.printer_at_mut(&moved.printer) {
            printer.declined_move = Some(SavedAddress(moved.to));
            self.save(cx);
            cx.notify();
        }
    }

    fn looked_over(
        &mut self,
        moved: &MovedPrinter,
        from: Option<&Address>,
        known: &Likeness,
        seen: Result<Seen, LinkError>,
        cx: &mut Context<Self>,
    ) {
        self.moving = None;
        cx.notify();

        let still_there = self
            .memory
            .preferences
            .printer_at(&moved.printer)
            .filter(|printer| {
                printer.at_home() == from
                    && printer
                        .likeness
                        .as_ref()
                        .and_then(|seen| seen.public_key.as_ref())
                        == known.public_key.as_ref()
            });
        let Some(printer) = still_there else {
            return;
        };

        if self.is_known(&moved.to).is_some() {
            return;
        }

        let judged = match seen {
            Ok(Seen { verdict, is_proven }) => Relocation::judge(
                verdict,
                is_proven,
                self.has_a_key_for(printer),
                self.has_a_pass_for(printer),
            ),

            Err(problem) => {
                tell(&DesktopError::NewAddressNotReached(problem));
                Err(Staying::Unanswered)
            }
        };

        match judged {
            Ok(the_key) => self.relocate(moved, the_key, cx),

            Err(staying) => cx.emit(Notice {
                title: Relocation::NOT_CHANGED.to_owned(),
                words: staying.words(&moved.name, &moved.to.to_string()),
            }),
        }
    }

    fn relocate(&mut self, moved: &MovedPrinter, the_key: TheKey, cx: &mut Context<Self>) {
        let MovedPrinter {
            printer: old, to, ..
        } = moved;
        let Some(printer) = self.memory.preferences.printer_at(old) else {
            return;
        };
        let is_outside = printer.is_outside;
        let name = printer.name.clone();
        let kept = [
            (self.has_a_key_for(printer)).then_some(Kind::Key),
            (self.has_a_pass_for(printer)).then_some(Kind::Pass),
        ];

        let held = self.keys.remove(old);
        let new = if is_outside { old } else { to };

        if the_key == TheKey::AtOnce
            && let Some(credential) = held
        {
            self.keys.insert(new.clone(), credential);
        }

        if let Some(printer) = self.memory.preferences.printer_at_mut(old) {
            printer.declined_move = None;

            if is_outside {
                printer.other = Some(SavedAddress(to.clone()));
            } else {
                printer.address = SavedAddress(to.clone());
            }
        }

        if !is_outside {
            if self.memory.preferences.shown == Some(SavedAddress(old.clone())) {
                self.memory.preferences.shown = Some(SavedAddress(to.clone()));
            }

            if let Some(pass) = self.passes.remove(old) {
                self.passes.insert(to.clone(), pass);
            }

            self.refused_keys.remove(old);

            for kind in kept.into_iter().flatten() {
                self.carry_along(kind, old, to, name.clone(), cx);
            }
        }

        self.save(cx);
        self.connect_anew(cx);
    }

    fn carry_along(
        &mut self,
        kind: Kind,
        old: &Address,
        new: &Address,
        name: String,
        cx: &mut Context<Self>,
    ) {
        let entry = |address: &Address| Entry {
            address: address.clone(),
            kind,
        };
        let (from, to) = (entry(old), entry(new));
        let vault = Rc::clone(&self.vault);
        let new = new.clone();

        self.run_an_errand(
            move |_, cx| carry(vault, from, to, name, cx),
            move |desk, carried, cx| {
                let is_kept = matches!(carried, Ok(true));

                if let Some(printer) = desk.memory.preferences.printer_at_mut(&new) {
                    match kind {
                        Kind::Key => printer.has_key = is_kept,
                        Kind::Pass => printer.has_pass = is_kept,
                    }

                    desk.save(cx);
                    cx.notify();
                }

                if let Err(problem) = carried {
                    tell(&problem);

                    let title = match kind {
                        Kind::Key => Relocation::KEY_LEFT_BEHIND,
                        Kind::Pass => Relocation::PASS_LEFT_BEHIND,
                    };

                    cx.emit(Notice {
                        title: title.to_owned(),
                        words: Relocation::left_behind(&format::sentence(&problem.to_string())),
                    });
                }
            },
            cx,
        );
    }

    fn mind_the_lookout(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        if self.connection.as_ref() != Some(connection) {
            return;
        }

        match connection.read(cx).standing() {
            Standing::Waiting { .. } | Standing::Connected(Place::Away) => {
                let may_move = self.shown().is_some_and(|printer| {
                    printer.uuid.is_some()
                        && printer.at_home().and_then(Address::plain_socket).is_some()
                });

                if may_move && self.looking.is_none() {
                    self.looking = Some(Looking {
                        nearby: Nearby::default(),
                        _task: Self::listen_for_printers(cx),
                    });
                }
            }

            Standing::Connected(Place::Home) => {
                if self.looking.take().is_some() {
                    cx.notify();
                }
            }

            Standing::Connecting { .. } | Standing::Closed => {}
        }
    }

    fn listen_for_printers(cx: &mut Context<Self>) -> Task<()> {
        let starting = look_out(cx);

        cx.spawn(async move |this, cx| {
            let lookout = match starting.await {
                Ok(lookout) => lookout,
                Err(problem) => return tell(&problem),
            };

            while let Some(sighting) = lookout.next().await {
                let noted = this.update(cx, |desk, cx| desk.sees(&sighting, cx));

                if noted.is_err() {
                    return;
                }
            }
        })
    }

    fn sees(&mut self, sighting: &Sighting, cx: &mut Context<Self>) {
        let Some(looking) = &mut self.looking else {
            return;
        };

        match sighting {
            Sighting::Appears(announced) => looking.nearby.appears(announced),
            Sighting::Leaves(id) => looking.nearby.leaves(id),
        }

        let nearby = looking.nearby.clone();

        self.learn_announced(&nearby, cx);
        cx.notify();
    }

    pub fn has_a_key_for(&self, printer: &SavedPrinter) -> bool {
        printer.has_key || self.keys.contains_key(&printer.address.0)
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    pub fn page(&self) -> Page {
        self.memory.preferences.page
    }

    pub fn is_setting_klipper_up(&self) -> bool {
        self.is_setting_klipper_up
    }

    pub fn shows_parts(&self) -> bool {
        self.shows_parts
    }

    pub fn show_the_parts(&mut self, cx: &mut Context<Self>) {
        self.shows_parts = true;
        cx.notify();
    }

    pub fn camera_set_up(&self) -> Option<&str> {
        self.camera_set_up.as_deref()
    }

    pub fn window(&self) -> Option<WindowSize> {
        self.memory.preferences.window
    }

    pub fn lets_an_assistant_in(&self) -> bool {
        self.memory.preferences.assistant
    }

    pub fn let_an_assistant_in(&mut self, is_let_in: bool, cx: &mut Context<Self>) {
        self.memory.preferences.assistant = is_let_in;
        self.save(cx);
        cx.notify();
    }

    pub fn allow_an_assistant(
        &mut self,
        address: &Address,
        allowed: Allowed,
        cx: &mut Context<Self>,
    ) {
        if let Some(printer) = self.memory.preferences.printer_at_mut(address) {
            printer.assistant = allowed;
            printer.assistant_gcode &= allowed == Allowed::Asking;
            self.save(cx);
            cx.notify();
        }
    }

    pub fn allow_an_assistant_gcode(
        &mut self,
        address: &Address,
        is_allowed: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(printer) = self.memory.preferences.printer_at_mut(address)
            && printer.assistant == Allowed::Asking
        {
            printer.assistant_gcode = is_allowed;
            self.save(cx);
            cx.notify();
        }
    }

    pub fn name_in_full(&self, printer: &SavedPrinter, name: &str) -> String {
        let is_shared = self.printers().iter().any(|other| {
            other.address != printer.address
                && other.name.trim().to_lowercase() == printer.name.trim().to_lowercase()
        });

        if is_shared {
            format!("{name} · {}", printer.address.0)
        } else {
            name.to_owned()
        }
    }

    pub fn secrets(&self, cx: &App) -> Vec<String> {
        let connections: Vec<_> = self
            .watched
            .values()
            .filter_map(|watched| watched.connection.upgrade())
            .chain(self.connection.clone())
            .collect();
        let in_use = connections
            .iter()
            .filter_map(|connection| connection.read(cx).credential());

        let passes_in_use: Vec<_> = connections
            .iter()
            .filter_map(|connection| connection.read(cx).pass())
            .collect();
        let passes = self.passes.values().chain(&passes_in_use).flat_map(|pass| {
            pass.secrets()
                .map(|secret| secret.reveal().to_owned())
                .collect::<Vec<_>>()
        });

        self.keys
            .values()
            .cloned()
            .chain(in_use)
            .map(|credential| match credential {
                Credential::AccessToken(secret)
                | Credential::ApiKey(secret)
                | Credential::Password {
                    password: secret, ..
                }
                | Credential::RefreshToken { token: secret, .. } => secret,
            })
            .chain(passes)
            .collect()
    }

    pub fn take_untold(&mut self) -> Vec<Notice> {
        mem::take(&mut self.untold)
    }

    pub fn add(
        &mut self,
        NewPrinter {
            name,
            address,
            is_outside,
            credential,
            pass,
            authorities,
        }: NewPrinter,
        cx: &mut Context<Self>,
    ) {
        if self.is_known(&address).is_none() {
            self.memory.preferences.printers.push(SavedPrinter {
                is_outside,
                authority: (!authorities.is_empty()).then(|| authorities.to_pem()),
                ..SavedPrinter::new(name, address.clone())
            });
        }

        if let Some(pass) = pass {
            self.keep_the_pass(&address, pass, cx);
        }

        if let Some(credential) = credential {
            self.keep(&address, credential, cx);
        }

        self.show(address, cx);
    }

    pub fn show(&mut self, address: Address, cx: &mut Context<Self>) {
        let is_another = self
            .shown()
            .is_none_or(|printer| printer.address.0 != address);

        if is_another && !self.lets_go(Departure::Printer(address.clone()), cx) {
            return;
        }

        if self.overview {
            self.turn_to(Page::Dashboard, cx);
        }

        self.memory.preferences.shown = Some(SavedAddress(address));
        self.save(cx);
        self.connect(cx);
    }

    pub fn rename(&mut self, address: &Address, name: &str, cx: &mut Context<Self>) {
        let Some(printer) = self.memory.preferences.printer_at_mut(address) else {
            return;
        };

        name.clone_into(&mut printer.name);

        let kept = [
            printer.has_key.then(|| Entry::key_of(address)),
            printer.has_pass.then(|| Entry::pass_of(address)),
        ];

        for entry in kept.into_iter().flatten() {
            let name = name.to_owned();

            self.run_an_errand(
                move |vault, cx| vault.rename(&entry, &name, cx),
                |_, renamed, _| {
                    if let Err(problem) = renamed {
                        tell(&problem);
                    }
                },
                cx,
            );
        }

        self.save(cx);
        cx.notify();
    }

    pub fn remove(&mut self, address: &Address, cx: &mut Context<Self>) {
        let is_shown = self
            .shown()
            .is_some_and(|printer| printer.address.0 == *address);

        if is_shown && !self.lets_go(Departure::Removal(address.clone()), cx) {
            return;
        }

        self.forget_the_key(address, cx);
        self.forget_the_pass(address, cx);
        self.memory
            .preferences
            .printers
            .retain(|printer| printer.address.0 != *address);
        self.save(cx);
        self.connect(cx);
    }

    pub fn trust_the_authorities(
        &mut self,
        address: &Address,
        authorities: &Authorities,
        cx: &mut Context<Self>,
    ) {
        if let Some(printer) = self.memory.preferences.printer_at_mut(address) {
            printer.authority = (!authorities.is_empty()).then(|| authorities.to_pem());
            self.save(cx);

            if self
                .shown()
                .is_some_and(|shown| shown.address.0 == *address)
            {
                self.connect_anew(cx);
            }

            cx.notify();
        }
    }

    pub fn sign_in(&mut self, address: &Address, credential: Credential, cx: &mut Context<Self>) {
        self.keep(address, credential, cx);
        self.connect_anew(cx);
    }

    pub fn sign_out(&mut self, address: &Address, cx: &mut Context<Self>) {
        let told = self
            .connection
            .as_ref()
            .map(|connection| connection.read(cx))
            .filter(|connection| connection.address() == address)
            .map(Connection::sign_out);

        if let Some(Err(problem)) = told {
            cx.emit(Notice::not_sent(SigningIn::SIGN_OUT, &problem));
        }

        self.forget_the_key(address, cx);
        self.save(cx);
        self.connect_anew(cx);
    }

    pub fn take_the_other_way(
        &mut self,
        address: &Address,
        other: Option<Address>,
        cx: &mut Context<Self>,
    ) {
        if let Some(printer) = self.memory.preferences.printer_at_mut(address) {
            printer.other = other.map(SavedAddress);
            printer.declined = None;
            self.save(cx);
            self.connect_anew(cx);
        }
    }

    pub fn decline_the_other_way(
        &mut self,
        address: &Address,
        other: Address,
        cx: &mut Context<Self>,
    ) {
        if let Some(printer) = self.memory.preferences.printer_at_mut(address) {
            printer.declined = Some(SavedAddress(other));
            self.save(cx);
            cx.notify();
        }
    }

    pub fn sign_in_at_cloudflare(
        &mut self,
        address: &Address,
        pass: CloudflarePass,
        cx: &mut Context<Self>,
    ) {
        self.keep_the_pass(address, pass.clone(), cx);
        self.pass_search = Search::default();

        let leads_nowhere_else = self
            .memory
            .preferences
            .printer_at_mut(address)
            .filter(|printer| printer.outside().is_none());

        if let Some(printer) = leads_nowhere_else {
            printer.is_outside = true;
            self.save(cx);
            self.connect_anew(cx);
        } else if let Some(connection) = &self.connection
            && connection.read(cx).address() == address
        {
            connection.read(cx).take_pass(Some(pass));
        }

        cx.notify();
    }

    pub fn sign_out_at_cloudflare(&mut self, address: &Address, cx: &mut Context<Self>) {
        self.forget_the_pass(address, cx);
        self.save(cx);
        self.connect_anew(cx);
    }

    pub fn look_for_the_pass(&mut self, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let entry = Entry::pass_of(connection.read(cx).address());

        self.pass_search = Search::UnderWay;
        self.run_an_errand(
            move |vault, cx| vault.read(&entry, cx),
            move |desk, found, cx| {
                if desk.connection.as_ref() == Some(&connection) {
                    desk.took_the_pass_from_the_vault(&connection, found, cx);
                }
            },
            cx,
        );
        cx.notify();
    }

    pub fn look_for_the_key(&mut self, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let entry = Entry::key_of(connection.read(cx).address());

        self.search = Search::UnderWay;
        self.run_an_errand(
            move |vault, cx| vault.read(&entry, cx),
            move |desk, found, cx| {
                if desk.connection.as_ref() == Some(&connection) {
                    desk.took_from_the_vault(&connection, found, cx);
                }
            },
            cx,
        );
        cx.notify();
    }

    pub fn open_the_setup(&mut self, cx: &mut Context<Self>) {
        if self.lets_go(Departure::Setup, cx) {
            self.turn_to(Page::Machine, cx);
            self.is_setting_klipper_up = true;
        }
    }

    pub fn open_a_camera(&mut self, uid: &str, cx: &mut Context<Self>) {
        if self.lets_go(Departure::Camera(uid.to_owned()), cx) {
            self.turn_to(Page::Cameras, cx);
            self.camera_set_up = Some(uid.to_owned());
        }
    }

    pub fn overview(&self) -> bool {
        self.overview
    }

    pub fn seek(&mut self, sought: Sought, cx: &mut Context<Self>) {
        if self.lets_go(Departure::Sought(sought.clone()), cx) {
            let page = match sought {
                Sought::File(_) => Page::Files,
                Sought::Toolpaths(_) => Page::Viewer,
            };

            self.turn_to(page, cx);
            self.sought = Some(sought);
        }
    }

    pub fn take_what_is_sought(&mut self) -> Option<Sought> {
        self.sought.take()
    }

    pub fn open_overview(&mut self, cx: &mut Context<Self>) {
        if !self.printers().is_empty() && self.lets_go(Departure::Overview, cx) {
            self.overview = true;
            cx.notify();
        }
    }

    pub fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.lets_go(Departure::Page(page), cx) {
            self.turn_to(page, cx);
        }
    }

    pub fn editing(&self) -> Option<&Entity<Editing>> {
        self.editing.as_ref()
    }

    pub fn edit(&mut self, subject: Subject, cx: &mut Context<Self>) {
        if let (Some(connection), None) = (&self.connection, &self.editing) {
            self.editing = Some(cx.new(|cx| Editing::new(connection, subject, cx)));
            cx.notify();
        }
    }

    pub fn lets_go(&mut self, departure: Departure, cx: &mut Context<Self>) -> bool {
        let is_held_back = self
            .editing
            .as_ref()
            .is_some_and(|editing| editing.read(cx).is_unsaved());

        if is_held_back {
            cx.emit(HeldBack(departure));
        } else {
            self.put_the_text_away(cx);
        }

        !is_held_back
    }

    pub fn put_the_text_away(&mut self, cx: &mut Context<Self>) {
        if let Some(editing) = self.editing.take() {
            editing.update(cx, |editing, _| editing.put_away());
            cx.notify();
        }
    }

    pub fn depart(&mut self, departure: Departure, cx: &mut Context<Self>) {
        self.put_the_text_away(cx);

        match departure {
            Departure::Overview => self.open_overview(cx),
            Departure::Page(page) => self.open_page(page, cx),
            Departure::Setup => self.open_the_setup(cx),
            Departure::Camera(uid) => self.open_a_camera(&uid, cx),
            Departure::Sought(sought) => self.seek(sought, cx),
            Departure::Printer(address) => self.show(address, cx),
            Departure::Removal(address) => self.remove(&address, cx),
            Departure::Closing | Departure::Quitting => {}
        }
    }

    fn turn_to(&mut self, page: Page, cx: &mut Context<Self>) {
        self.overview = false;
        self.is_setting_klipper_up = false;
        self.shows_parts = false;
        self.camera_set_up = None;

        if self.page() != page {
            self.memory.preferences.page = page;
            self.save(cx);
        }

        cx.notify();
    }

    pub fn files_layout(&self) -> &FileLayout {
        &self.memory.preferences.files
    }

    pub fn change_the_files_layout(
        &mut self,
        change: impl FnOnce(&mut FileLayout),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.memory.preferences.files);
        self.save(cx);
        cx.notify();
    }

    pub fn units(&self, cx: &App) -> Units {
        self.connection
            .as_ref()
            .map_or_default(|connection| connection.read(cx).read(Session::units))
    }

    pub fn look(&self) -> &Look {
        &self.memory.preferences.look
    }

    pub fn take_the_look(&mut self, look: Look, cx: &mut Context<Self>) {
        if *self.look() != look {
            self.memory.preferences.look = look;
            self.save(cx);
            cx.notify();
        }
    }

    fn follow_the_settings(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let connection = connection.read(cx);
        let address = connection.address().clone();
        let mut look = self.look().clone();

        let dashboard = connection.read(|session| {
            look.follow(session.settings());
            session.settings().dashboard_as_seen()
        });

        self.take_the_look(look, cx);
        self.remember_the_dashboard(&address, dashboard, cx);
    }

    fn remember_the_dashboard(
        &mut self,
        address: &Address,
        dashboard: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(printer) = self.memory.preferences.printer_at_mut(address) else {
            return;
        };

        if printer.dashboard != dashboard {
            printer.dashboard = dashboard;
            self.save(cx);
        }
    }

    pub fn window_resized(&mut self, size: WindowSize, cx: &mut Context<Self>) {
        if self.window() != Some(size) {
            self.memory.preferences.window = Some(size);
            self.save(cx);
        }
    }

    pub fn emergency_stop(&self, cx: &mut Context<Self>) {
        if let Some(connection) = &self.connection {
            connection.update(cx, |connection, cx| {
                connection.emergency_stop(cx);
            });
        }
    }

    pub fn connect(&mut self, cx: &mut Context<Self>) {
        self.overview = false;

        let shown = self.shown().cloned();
        let address = shown.as_ref().map(|printer| &printer.address.0);
        let connected_to = self
            .connection
            .as_ref()
            .map(|connection| connection.read(cx).address().clone());

        if address.is_none() || address != connected_to.as_ref() {
            self.connection = None;
            self.problem = None;
            self.search = Search::default();
            self.pass_search = Search::default();
            self.looking = None;

            if let Some(printer) = shown {
                match self.destination_of(&printer.address.0).open() {
                    Ok(opened) => {
                        let connection = cx.new(|cx| Connection::new(opened, &printer, cx));

                        cx.subscribe(&connection, |desk, connection, Heard(changes), cx| {
                            if desk.connection.as_ref() != Some(&connection) {
                                return;
                            }

                            if changes.is_about(Topic::Phase) {
                                desk.mind_the_key(&connection, cx);
                            }

                            if changes.is_about(Topic::ApiKey) {
                                let connection = connection.read(cx);

                                if let Some(key @ Credential::ApiKey(_)) = connection.credential() {
                                    desk.keep(&connection.address().clone(), key, cx);
                                }
                            }

                            if changes.is_about(Topic::Settings) {
                                desk.follow_the_settings(&connection, cx);
                            }

                            if changes.is_about(Topic::Ways) || changes.is_about(Topic::Phase) {
                                desk.learn_of(&connection, cx);
                            }
                        })
                        .detach();
                        cx.subscribe(&connection, |desk, connection, _: &Moved, cx| {
                            desk.mind_the_pass(&connection, cx);
                            desk.mind_the_lookout(&connection, cx);
                        })
                        .detach();
                        cx.subscribe(&connection, |desk, connection, news: &PassNews, cx| {
                            if desk.connection.as_ref() != Some(&connection) {
                                return;
                            }

                            let address = connection.read(cx).address().clone();

                            desk.follow_the_pass(&address, news.clone(), cx);
                        })
                        .detach();

                        if let Some(editing) = &self.editing {
                            editing.update(cx, |editing, cx| editing.move_to(&connection, cx));
                        }

                        self.connection = Some(connection);
                    }

                    Err(problem) => self.problem = Some(Arc::new(problem)),
                }
            }
        }

        cx.notify();
    }

    fn connect_anew(&mut self, cx: &mut Context<Self>) {
        if let Some(connection) = self.connection.take() {
            connection.read(cx).close();
        }

        self.connect(cx);
    }

    fn mind_the_key(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        if self.connection.as_ref() != Some(connection) {
            return;
        }

        let connection = connection.read(cx);
        let address = connection.address().clone();
        let (wants_a_key, is_rejected) =
            connection.read(|session| (session.wants_a_key(), session.rejection().is_some()));

        if is_rejected {
            self.keys.remove(&address);

            if self.refused_keys.insert(address) {
                cx.notify();
            }
        } else if wants_a_key
            && !cx.windows().is_empty()
            && self.search == Search::NotBegun
            && !self.refused_keys.contains(&address)
            && self
                .memory
                .preferences
                .printer_at(&address)
                .is_some_and(|known| known.has_key)
        {
            self.look_for_the_key(cx);
        }
    }

    fn learn_of(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        if self.connection.as_ref() != Some(connection) {
            return;
        }

        let connection = connection.read(cx);
        let address = connection.address().clone();

        let likeness = connection.likeness();
        let is_the_one_outside = connection
            .read(|session| address.is_secure() && session.ways().leads_away(address.host()));

        let Some(printer) = self.memory.preferences.printer_at_mut(&address) else {
            return;
        };
        let has_changed = likeness.is_some() && likeness != printer.likeness;
        let was_taken_for_home = is_the_one_outside && !printer.is_outside;

        if has_changed {
            printer.likeness = likeness;
        }

        if was_taken_for_home {
            printer.is_outside = true;
            printer.other = None;
        }

        if has_changed || was_taken_for_home {
            self.save(cx);
        }

        if was_taken_for_home || self.offered_way(cx).is_some() {
            cx.notify();
        }
    }

    fn mind_the_pass(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        if self.connection.as_ref() != Some(connection) {
            return;
        }

        let connection = connection.read(cx);
        let address = connection.address();
        let wants_a_pass = connection
            .standing()
            .problem()
            .is_some_and(LinkError::is_answered_by_signing_in);
        let is_kept = self
            .memory
            .preferences
            .printer_at(address)
            .is_some_and(|known| known.has_pass);

        if wants_a_pass
            && is_kept
            && !cx.windows().is_empty()
            && self.pass_search == Search::NotBegun
            && !self.passes.contains_key(address)
        {
            self.look_for_the_pass(cx);
        }
    }

    fn learn_from_a_watched_one(
        &mut self,
        connection: &Entity<Connection>,
        cx: &mut Context<Self>,
    ) {
        let connection = connection.read(cx);

        if let Some(likeness) = connection.likeness()
            && let Some(printer) = self.memory.preferences.printer_at_mut(connection.address())
            && printer.likeness.as_ref() != Some(&likeness)
        {
            printer.likeness = Some(likeness);
            self.save(cx);
        }
    }

    pub fn follow_the_pass(&mut self, address: &Address, news: PassNews, cx: &mut Context<Self>) {
        match news {
            PassNews::Renewed(pass) => self.keep_the_pass(address, pass, cx),

            PassNews::Over => {
                self.forget_the_pass(address, cx);
                self.save(cx);
            }
        }

        cx.notify();
    }

    fn took_the_pass_from_the_vault(
        &mut self,
        connection: &Entity<Connection>,
        found: Result<Option<String>, DesktopError>,
        cx: &mut Context<Self>,
    ) {
        let found = found.and_then(|text| {
            text.map(|text| {
                CloudflarePass::from_what_was_kept(&text).ok_or(DesktopError::PassNotUnderstood)
            })
            .transpose()
        });

        self.pass_search = match found {
            Ok(None) => Search::Fruitless,

            Ok(Some(pass)) => {
                let connection = connection.read(cx);

                self.passes
                    .insert(connection.address().clone(), pass.clone());
                connection.take_pass(Some(pass));
                Search::NotBegun
            }

            Err(problem) => {
                tell(&problem);

                Search::Failed {
                    words: format::sentence(&problem.to_string()),
                }
            }
        };

        cx.notify();
    }

    fn keep_the_pass(&mut self, address: &Address, pass: CloudflarePass, cx: &mut Context<Self>) {
        let printer = self.memory.preferences.printer_at(address);
        let name = printer.map_or_default(|known| known.name.clone());
        let is_kept_already = printer.is_some_and(|known| known.has_pass);
        let secret = pass.to_be_kept();
        let (entry, address) = (Entry::pass_of(address), address.clone());

        self.passes.insert(address.clone(), pass);

        if let Some(secret) = secret {
            self.run_an_errand(
                move |vault, cx| vault.write(&entry, &name, secret, cx),
                move |desk, written, cx| match written {
                    Ok(()) => desk.pass_was_kept(&address, cx),
                    Err(problem) if is_kept_already => tell(&problem),

                    Err(problem) => {
                        tell(&problem);
                        cx.emit(Notice {
                            title: "The sign-in at Cloudflare is not kept".to_owned(),
                            words: format!(
                                "{} {PASS_KEPT_UNTIL_CLOSING}",
                                format::sentence(&problem.to_string())
                            ),
                        });
                    }
                },
                cx,
            );
        }
    }

    fn pass_was_kept(&mut self, address: &Address, cx: &mut Context<Self>) {
        let is_still_held = self.passes.contains_key(address);

        if let Some(printer) = self.memory.preferences.printer_at_mut(address)
            && is_still_held
            && !mem::replace(&mut printer.has_pass, true)
        {
            self.save(cx);
            cx.notify();
        }
    }

    fn forget_the_pass(&mut self, address: &Address, cx: &mut Context<Self>) {
        let was_held = self.passes.remove(address).is_some();
        let Some(printer) = self.memory.preferences.printer_at_mut(address) else {
            return;
        };
        let was_kept = mem::take(&mut printer.has_pass);

        if !was_held && !was_kept {
            return;
        }

        let entry = Entry::pass_of(address);
        let named = self.vault.named(&entry, &printer.name);

        self.run_an_errand(
            move |vault, cx| vault.forget(&entry, cx),
            move |_, forgotten, cx| {
                if let Err(problem) = forgotten
                    && was_kept
                {
                    tell(&problem);
                    cx.emit(Notice {
                        title: CloudflareSignIn::NOT_DELETED.to_owned(),
                        words: format!(
                            "{} The sign-in may still be there, as “{named}”.",
                            format::sentence(&problem.to_string())
                        ),
                    });
                }
            },
            cx,
        );
    }

    fn took_from_the_vault(
        &mut self,
        connection: &Entity<Connection>,
        found: Result<Option<String>, DesktopError>,
        cx: &mut Context<Self>,
    ) {
        let found = found.and_then(|text| {
            text.map(|text| {
                Credential::from_what_was_kept(&text).ok_or(DesktopError::KeyNotUnderstood)
            })
            .transpose()
        });

        self.search = match found {
            Ok(None) => Search::Fruitless,

            Ok(Some(credential)) => {
                let connection = connection.read(cx);

                self.keys
                    .insert(connection.address().clone(), credential.clone());
                connection.sign_in(credential);
                Search::NotBegun
            }

            Err(problem) => {
                tell(&problem);

                Search::Failed {
                    words: format::sentence(&problem.to_string()),
                }
            }
        };

        cx.notify();
    }

    fn keep(&mut self, address: &Address, credential: Credential, cx: &mut Context<Self>) {
        let name = self
            .memory
            .preferences
            .printer_at(address)
            .map_or_default(|known| known.name.clone());
        let secret = credential.to_be_kept();
        let address = address.clone();

        self.refused_keys.remove(&address);
        self.keys.insert(address.clone(), credential);

        if let Some(secret) = secret {
            let entry = Entry::key_of(&address);

            self.run_an_errand(
                move |vault, cx| vault.write(&entry, &name, secret, cx),
                move |desk, written, cx| desk.was_kept(&address, written, cx),
                cx,
            );
        }
    }

    fn was_kept(
        &mut self,
        address: &Address,
        written: Result<(), DesktopError>,
        cx: &mut Context<Self>,
    ) {
        if let Err(problem) = written {
            tell(&problem);
            cx.emit(Notice {
                title: "The key is not kept".to_owned(),
                words: format!(
                    "{} {KEPT_UNTIL_CLOSING}",
                    format::sentence(&problem.to_string())
                ),
            });
        } else if let Some(printer) = self.memory.preferences.printer_at_mut(address) {
            printer.has_key = true;
            self.save(cx);
            cx.notify();
        }
    }

    fn forget_the_key(&mut self, address: &Address, cx: &mut Context<Self>) {
        self.refused_keys.remove(address);

        let was_held = self.keys.remove(address).is_some();
        let Some(printer) = self.memory.preferences.printer_at_mut(address) else {
            return;
        };
        let was_kept = mem::take(&mut printer.has_key);

        if was_held || was_kept {
            let entry = Entry::key_of(address);
            let named = self.vault.named(&entry, &printer.name);
            let forgotten_at = address.clone();

            self.run_an_errand(
                move |vault, cx| vault.forget(&entry, cx),
                move |desk, forgotten, cx| {
                    desk.has_forgotten(&forgotten_at, cx);

                    if let Err(problem) = forgotten
                        && was_kept
                    {
                        tell(&problem);
                        cx.emit(Notice {
                            title: "The key was not deleted".to_owned(),
                            words: format!(
                                "{} The key may still be there, as “{named}”.",
                                format::sentence(&problem.to_string())
                            ),
                        });
                    }
                },
                cx,
            );
        }
    }

    fn has_forgotten(&mut self, address: &Address, cx: &mut Context<Self>) {
        let has_another = self.keys.contains_key(address);

        if let Some(printer) = self.memory.preferences.printer_at_mut(address)
            && printer.has_key
            && !has_another
        {
            printer.has_key = false;
            self.save(cx);
            cx.notify();
        }
    }

    fn run_an_errand<T: 'static>(
        &mut self,
        send: impl FnOnce(&dyn Vault, &App) -> Errand<T> + 'static,
        take: impl FnOnce(&mut Self, Result<T, DesktopError>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let vault = Rc::clone(&self.vault);
        let those_before = mem::replace(&mut self.errands, Task::ready(()));

        self.errands = cx.spawn(async move |this, cx| {
            those_before.await;

            let answer = cx.update(|cx| send(&*vault, cx)).await;

            let _the_app_may_be_gone = this.update(cx, |desk, cx| take(desk, answer, cx));
        });
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.memory.draft() else {
            return;
        };

        self.saving = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVED_AFTER).await;

            let saved = cx.background_spawn(async move { draft.save() }).await;

            if let Err(problem) = saved {
                let _the_app_may_be_gone =
                    this.update(cx, |_, cx| cx.emit(settings_problem(&problem)));
            }
        });
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        let watched = self
            .watched
            .values()
            .filter_map(|watched| watched.connection.upgrade());
        let open = self
            .connection
            .iter()
            .cloned()
            .chain(watched)
            .collect::<Vec<_>>();

        for connection in &open {
            connection.read(cx).close();
        }

        for connection in &open {
            connection.read(cx).close_and_wait();
        }

        if let Some(Err(problem)) = self.memory.draft().map(|draft| draft.save()) {
            tell(&problem);
        }
    }
}

fn settings_problem(problem: &DesktopError) -> Notice {
    Notice {
        title: "Settings are not remembered".to_owned(),
        words: format!(
            "{} {NOT_REMEMBERED}",
            format::sentence(&problem.to_string())
        ),
    }
}
