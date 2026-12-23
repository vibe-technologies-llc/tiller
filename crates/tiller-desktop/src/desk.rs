use std::{
    collections::{HashMap, HashSet},
    future::ready,
    mem,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Subscription, Task};
use tiller_client::{Credential, Notice, Page, SigningIn, Topic, format};
use tiller_link::{Address, LinkError};

use crate::{
    connection::{Connection, Heard, open_a_link},
    error::{DesktopError, tell},
    memory::Memory,
    preferences::{SavedAddress, SavedPrinter, WindowSize},
    vault::{Errand, Vault},
};

const SAVED_AFTER: Duration = Duration::from_millis(400);
const NOT_REMEMBERED: &str = "Changes made now are forgotten when tiller closes.";

const KEPT_UNTIL_CLOSING: &str = "tiller uses the key until it closes, and asks for it again after \
                                  a restart.";

pub struct Desk {
    memory: Memory,
    vault: Rc<dyn Vault>,
    keys: HashMap<Address, Credential>,
    refused_keys: HashSet<Address>,
    search: Search,
    errands: Task<()>,
    connection: Option<Entity<Connection>>,
    problem: Option<Arc<LinkError>>,
    untold: Vec<Notice>,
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

impl EventEmitter<Notice> for Desk {}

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

        let mut desk = Self {
            memory,
            vault,
            keys: HashMap::new(),
            refused_keys: HashSet::new(),
            search: Search::default(),
            errands: Task::ready(()),
            connection: None,
            problem: None,
            untold: unread.iter().map(settings_problem).collect(),
            saving: Task::ready(()),
            _quitting: quitting,
        };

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
        self.memory.preferences.printer_at(address)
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

    pub fn window(&self) -> Option<WindowSize> {
        self.memory.preferences.window
    }

    pub fn take_untold(&mut self) -> Vec<Notice> {
        mem::take(&mut self.untold)
    }

    pub fn add(
        &mut self,
        name: String,
        address: Address,
        credential: Option<Credential>,
        cx: &mut Context<Self>,
    ) {
        if self.is_known(&address).is_none() {
            self.memory.preferences.printers.push(SavedPrinter {
                name,
                address: SavedAddress(address.clone()),
                has_key: false,
            });
        }

        if let Some(credential) = credential {
            self.keep(&address, credential, cx);
        }

        self.show(address, cx);
    }

    pub fn show(&mut self, address: Address, cx: &mut Context<Self>) {
        self.memory.preferences.shown = Some(SavedAddress(address));
        self.save(cx);
        self.connect(cx);
    }

    pub fn rename(&mut self, address: &Address, name: String, cx: &mut Context<Self>) {
        let Some(printer) = self.memory.preferences.printer_at_mut(address) else {
            return;
        };

        printer.name.clone_from(&name);

        if printer.has_key {
            let address = address.clone();

            self.run_an_errand(
                move |vault, cx| vault.rename(&address, &name, cx),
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
        self.forget_the_key(address, cx);
        self.memory
            .preferences
            .printers
            .retain(|printer| printer.address.0 != *address);
        self.save(cx);
        self.connect(cx);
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

    pub fn look_for_the_key(&mut self, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let address = connection.read(cx).address().clone();

        self.search = Search::UnderWay;
        self.run_an_errand(
            move |vault, cx| vault.read(&address, cx),
            move |desk, found, cx| {
                if desk.connection.as_ref() == Some(&connection) {
                    desk.took_from_the_vault(&connection, found, cx);
                }
            },
            cx,
        );
        cx.notify();
    }

    pub fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page() != page {
            self.memory.preferences.page = page;
            self.save(cx);
        }

        cx.notify();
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
        let address = self.shown().map(|printer| printer.address.0.clone());
        let connected_to = self
            .connection
            .as_ref()
            .map(|connection| connection.read(cx).address().clone());

        if address.is_none() || address != connected_to {
            self.connection = None;
            self.problem = None;
            self.search = Search::default();

            if let Some(address) = address {
                match open_a_link(&address, self.keys.get(&address).cloned()) {
                    Ok(opened) => {
                        let connection = cx.new(|cx| Connection::new(opened, address, cx));

                        cx.subscribe(&connection, |desk, connection, Heard(changes), cx| {
                            if changes.is_about(Topic::Phase) {
                                desk.mind_the_key(&connection, cx);
                            }
                        })
                        .detach();
                        self.connection = Some(connection);
                    }

                    Err(problem) => self.problem = Some(Arc::new(problem)),
                }
            }
        }

        cx.notify();
    }

    fn connect_anew(&mut self, cx: &mut Context<Self>) {
        self.connection = None;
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
            && self.search == Search::NotBegun
            && !self.refused_keys.contains(&address)
            && self.is_known(&address).is_some_and(|known| known.has_key)
        {
            self.look_for_the_key(cx);
        }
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
            .is_known(address)
            .map_or_default(|known| known.name.clone());
        let secret = credential.to_be_kept();
        let address = address.clone();

        self.refused_keys.remove(&address);
        self.keys.insert(address.clone(), credential);

        if let Some(secret) = secret {
            let at = address.clone();

            self.run_an_errand(
                move |vault, cx| vault.write(&at, &name, secret, cx),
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
            let entry = self.vault.entry(address, &printer.name);
            let (address, forgotten_at) = (address.clone(), address.clone());

            self.run_an_errand(
                move |vault, cx| vault.forget(&address, cx),
                move |desk, forgotten, cx| {
                    desk.has_forgotten(&forgotten_at, cx);

                    if let Err(problem) = forgotten
                        && was_kept
                    {
                        tell(&problem);
                        cx.emit(Notice {
                            title: "The key was not deleted".to_owned(),
                            words: format!(
                                "{} The key may still be there, as “{entry}”.",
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
        if let Some(connection) = &self.connection {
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
