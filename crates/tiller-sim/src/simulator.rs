use std::{
    future::poll_fn,
    path::{Path, PathBuf},
    pin::pin,
    sync::Arc,
    task::Poll,
    time::Duration,
};

use parking_lot::Mutex;
use serde_json::{Map, Value};
use tiller_protocol::{StatusTree, calls::printer::ObjectSelection};
use tokio::{runtime::Handle, sync::Notify, task::JoinHandle};

use crate::{
    error::SimError,
    include::IncludedMacro,
    mesh::Dent,
    printer::{Arrival, Installation, SimulatedPrinter},
    socket::Socket,
};

const LOOK_EVERY: Duration = Duration::from_millis(250);

#[derive(Debug)]
struct Shared {
    socket: Mutex<Socket>,
    changed: Notify,
}

#[derive(Debug)]
pub struct Simulator {
    shared: Arc<Shared>,
    runtime: Handle,
    driver: JoinHandle<()>,
}

impl Simulator {
    pub fn start(
        socket: impl Into<PathBuf>,
        gcodes: impl Into<PathBuf>,
        arrival: Arrival,
    ) -> Result<Self, SimError> {
        let runtime = Handle::try_current()?;
        let shared = Arc::new(Shared {
            socket: Mutex::new(Socket::open(socket.into(), gcodes.into(), arrival)?),
            changed: Notify::new(),
        });

        let driver = runtime.spawn(drive(Arc::clone(&shared)));

        Ok(Self {
            shared,
            runtime,
            driver,
        })
    }

    pub fn path(&self) -> PathBuf {
        self.read(|socket| Path::to_owned(socket.path()))
    }

    pub fn now(&self) -> Duration {
        self.read(|socket| socket.printer.now())
    }

    pub fn status(&self) -> StatusTree {
        self.read(|socket| socket.printer.status())
    }

    pub fn scripts(&self) -> Vec<String> {
        self.read(|socket| socket.printer.scripts().to_vec())
    }

    pub fn subscriptions(&self) -> Vec<ObjectSelection> {
        self.read(|socket| socket.printer.subscriptions())
    }

    pub fn connection_count(&self) -> usize {
        self.read(Socket::connection_count)
    }

    pub async fn until(&self, holds: impl Fn(&Self) -> bool) {
        loop {
            let mut changed = pin!(self.shared.changed.notified());

            changed.as_mut().enable();

            if holds(self) {
                return;
            }

            changed.await;
        }
    }

    pub fn advance(&self, elapsed: Duration) -> Result<(), SimError> {
        self.act(|printer| printer.advance(elapsed))
    }

    pub fn advance_until(
        &self,
        longest: Duration,
        holds: impl Fn(&StatusTree) -> bool,
    ) -> Result<bool, SimError> {
        let end = self.now() + longest;

        loop {
            if holds(&self.status()) {
                return Ok(true);
            }

            let left = end.saturating_sub(self.now());

            if left.is_zero() {
                return Ok(false);
            }

            self.advance(left.min(LOOK_EVERY))?;
        }
    }

    pub fn shut_down(&self, reason: &str) -> Result<(), SimError> {
        self.act(|printer| printer.shut_down(reason))
    }

    pub fn finish_startup(&self) -> Result<(), SimError> {
        self.act(|printer| printer.finish_startup(Arrival::Ready))
    }

    pub fn fail_startup(&self, reason: &str) -> Result<(), SimError> {
        self.act(|printer| printer.finish_startup(Arrival::Failed(reason.to_owned())))
    }

    pub fn install(&self, installation: Installation) -> Result<(), SimError> {
        self.act(|printer| printer.install(installation))
    }

    pub fn include(&self, config: &str) -> Result<(), SimError> {
        let macros = IncludedMacro::read_all(config)?;

        self.act(|printer| printer.include(macros))
    }

    pub fn read_config(&self, file: impl Into<PathBuf>) -> Result<(), SimError> {
        self.act(|printer| printer.read_config(file.into()))
    }

    pub fn allow_extrusions_of(&self, millimetres: f64) -> Result<(), SimError> {
        self.act(|printer| printer.allow_extrusions_of(millimetres))
    }

    pub fn round_the_bed(&self, radius: f64) -> Result<(), SimError> {
        self.act(|printer| printer.round_the_bed(radius))
    }

    pub fn with_cartographer(&self) -> Result<(), SimError> {
        self.act(SimulatedPrinter::with_cartographer)
    }

    pub fn fail_cartographer_touch(&self) -> Result<(), SimError> {
        self.act(SimulatedPrinter::fail_cartographer_touch)
    }

    pub fn allow_cartographer_touch(&self) -> Result<(), SimError> {
        self.act(SimulatedPrinter::allow_cartographer_touch)
    }

    pub fn without_probe(&self) -> Result<(), SimError> {
        self.act(SimulatedPrinter::without_probe)
    }

    pub fn dent_the_bed(&self, at: [f64; 2], depth: f64) -> Result<(), SimError> {
        self.act(|printer| printer.dent_the_bed(Dent { at, depth }))
    }

    pub fn protect_config(&self) -> Result<(), SimError> {
        self.act(SimulatedPrinter::protect_config)
    }

    pub fn run_out_of_filament(&self) -> Result<(), SimError> {
        self.act(|printer| printer.set_filament(false))
    }

    pub fn insert_filament(&self) -> Result<(), SimError> {
        self.act(|printer| printer.set_filament(true))
    }

    pub fn drop_connections(&self) {
        self.write(Socket::drop_connections);
    }

    pub fn fall_silent(&self) {
        self.write(Socket::fall_silent);
    }

    pub fn speak_again(&self) {
        self.write(Socket::speak_again);
    }

    pub fn vanish(&self) -> Result<(), SimError> {
        self.act(SimulatedPrinter::vanish)
    }

    pub fn come_back(&self, arrival: Arrival) -> Result<(), SimError> {
        self.act(|printer| printer.appear(arrival))
    }

    pub fn call_remote_method(
        &self,
        method: &str,
        params: &Map<String, Value>,
    ) -> Result<(), SimError> {
        let mut has_listener = false;

        self.act(|printer| has_listener = printer.call_remote_method(method, params))?;

        if has_listener {
            Ok(())
        } else {
            Err(SimError::RemoteMethodNotRegistered {
                method: method.to_owned(),
            })
        }
    }

    fn act(&self, change: impl FnOnce(&mut SimulatedPrinter)) -> Result<(), SimError> {
        self.write(|socket| {
            change(&mut socket.printer);
            socket.apply()
        })
    }

    fn write<T>(&self, change: impl FnOnce(&mut Socket) -> T) -> T {
        let _runtime = self.runtime.enter();
        let mut socket = self.shared.socket.lock();

        socket.catch_up();

        let result = change(&mut socket);

        drop(socket);
        self.shared.changed.notify_waiters();
        result
    }

    fn read<T>(&self, look: impl FnOnce(&Socket) -> T) -> T {
        let _runtime = self.runtime.enter();
        let mut socket = self.shared.socket.lock();

        socket.catch_up();
        look(&socket)
    }
}

impl Drop for Simulator {
    fn drop(&mut self) {
        self.driver.abort();
        self.shared.socket.lock().close();
    }
}

async fn drive(shared: Arc<Shared>) {
    poll_fn::<(), _>(|context| {
        if shared.socket.lock().poll(context) {
            shared.changed.notify_waiters();
        }

        Poll::Pending
    })
    .await;
}
