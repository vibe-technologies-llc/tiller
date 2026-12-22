use std::{future::ready, sync::Arc, time::Duration};

use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Subscription, Task};
use tiller_client::{Notice, Page, format};
use tiller_link::{Address, LinkError};

use crate::{
    connection::{Connection, open_a_link},
    error::DesktopError,
    memory::Memory,
    preferences::{SavedAddress, SavedPrinter, WindowSize},
    ui::StopNow,
};

const SAVED_AFTER: Duration = Duration::from_millis(400);
const NOT_REMEMBERED: &str = "Changes made now are forgotten when tiller closes.";

pub struct Desk {
    memory: Memory,
    connection: Option<Entity<Connection>>,
    problem: Option<Arc<LinkError>>,
    untold: Vec<Notice>,
    saving: Task<()>,
    _quitting: Subscription,
}

impl EventEmitter<Notice> for Desk {}

impl Desk {
    pub fn new((memory, unread): (Memory, Option<DesktopError>), cx: &mut Context<Self>) -> Self {
        let quitting = cx.on_app_quit(|desk, cx| {
            desk.leave(cx);
            ready(())
        });

        let stopping = cx.weak_entity();

        App::on_action(cx, move |_: &StopNow, cx| {
            let _the_app_may_be_closing = stopping.update(cx, |desk, cx| desk.emergency_stop(cx));
        });

        let mut desk = Self {
            memory,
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

    pub fn page(&self) -> Page {
        self.memory.preferences.page
    }

    pub fn window(&self) -> Option<WindowSize> {
        self.memory.preferences.window
    }

    pub fn take_untold(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.untold)
    }

    pub fn add(&mut self, name: String, address: Address, cx: &mut Context<Self>) {
        if self.is_known(&address).is_none() {
            self.memory.preferences.printers.push(SavedPrinter {
                name,
                address: SavedAddress(address.clone()),
            });
        }

        self.show(address, cx);
    }

    pub fn show(&mut self, address: Address, cx: &mut Context<Self>) {
        self.memory.preferences.shown = Some(SavedAddress(address));
        self.save(cx);
        self.connect(cx);
    }

    pub fn rename(&mut self, address: &Address, name: String, cx: &mut Context<Self>) {
        let printers = &mut self.memory.preferences.printers;
        let renamed = printers
            .iter_mut()
            .find(|printer| printer.address.0 == *address);

        if let Some(printer) = renamed {
            printer.name = name;
            self.save(cx);
            cx.notify();
        }
    }

    pub fn remove(&mut self, address: &Address, cx: &mut Context<Self>) {
        self.memory
            .preferences
            .printers
            .retain(|printer| printer.address.0 != *address);
        self.save(cx);
        self.connect(cx);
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

            if let Some(address) = address {
                match open_a_link(&address) {
                    Ok(opened) => {
                        self.connection = Some(cx.new(|cx| Connection::new(opened, address, cx)));
                    }

                    Err(problem) => self.problem = Some(Arc::new(problem)),
                }
            }
        }

        cx.notify();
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
            eprintln!("tiller: {problem}");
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
