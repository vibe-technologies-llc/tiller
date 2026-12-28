use std::{path::Path, sync::Arc, time::SystemTime};

use tiller_config::{Config, ConfigFile};
use tiller_firmware::Firmware;
use tiller_machine::Machine;
use tiller_protocol::Notification;

use crate::{
    Access, Connection, Connections, Host, Limits, PrintWatch, RecentLog, ServerError, StoreWork,
    Visitor,
    access::Purpose,
    agents::Agents,
    cameras::{CameraWork, streamers::refuse_unfit_paths},
    checks::Checks,
    cloudflare::CloudflareDoor,
    components::{self, Packs, PutOff},
    data_store::DataStore,
    files::{FileWork, KlippersPlaces},
    gcodes::GcodeWork,
    job_queue::{self, JobQueue},
    lights::Lights,
    mqtt::Mqtt,
    notices::Notices,
    power::Power,
    printer_cfg::PrinterCfg,
    registry::Registry,
    restart::{Ended, InUse, Restart},
    runs_the_printer::{Klippy, RunsThePrinter},
    sensors::Sensors,
    spoolman::Spoolman,
    store,
    timelapse::Timelapse,
    updates::Updates,
};

const DEFAULT_KLIPPY_SOCKET: &str = "/tmp/klippy_uds";

pub const MOONRAKER_VERSION: &str = concat!("tiller-", env!("CARGO_PKG_VERSION"));

#[derive(Clone)]
pub struct App(Arc<Shared>);

struct Shared {
    file: ConfigFile,
    limits: Limits,
    registry: Registry,
    access: Access,
    cloudflare_door: Option<CloudflareDoor>,
    connections: Arc<Connections>,
    agents: Agents,
    files: FileWork,
    gcodes: GcodeWork,
    checks: Checks,
    store: StoreWork,
    data_store: DataStore,
    host: Host,
    cameras: CameraWork,
    printer: RunsThePrinter,
    print: Arc<PrintWatch>,
    job_queue: JobQueue,
    put_off: PutOff,
    packs: Packs,
    printer_cfg: PrinterCfg,
    mqtt: Arc<Mqtt>,
    power: Power,
    sensors: Sensors,
    lights: Lights,
    spoolman: Option<Spoolman>,
    notices: Notices,
    timelapse: Timelapse,
    updates: Updates,
    restart: Restart,
    dropped_last: InUse,
}

impl App {
    pub fn new(file: impl Into<ConfigFile>, log: RecentLog) -> Result<Self, ServerError> {
        let file = file.into();
        let host = Host::this_computer(&file.config.machine).with_log(log);

        Self::assemble_on(host, file, Registry::default(), Limits::default())
    }

    pub fn assemble(
        file: impl Into<ConfigFile>,
        registry: Registry,
        limits: Limits,
    ) -> Result<Self, ServerError> {
        Self::assemble_on(Host::new(Machine::absent()), file, registry, limits)
    }

    pub fn assemble_on(
        host: Host,
        file: impl Into<ConfigFile>,
        registry: Registry,
        limits: Limits,
    ) -> Result<Self, ServerError> {
        Self::assemble_around(None, host, file.into(), registry, limits)
    }

    pub fn assemble_without_klipper(
        firmware: Arc<dyn Firmware>,
        host: Host,
        file: impl Into<ConfigFile>,
        registry: Registry,
        limits: Limits,
    ) -> Result<Self, ServerError> {
        Self::assemble_around(Some(firmware), host, file.into(), registry, limits)
    }

    fn assemble_around(
        firmware: Option<Arc<dyn Firmware>>,
        host: Host,
        file: ConfigFile,
        mut registry: Registry,
        limits: Limits,
    ) -> Result<Self, ServerError> {
        components::register(&mut registry)?;

        refuse_unfit_paths(&file.config, &registry)?;

        let store = store::open(&file.config.files, limits.store)?;

        let access = Access::open(file.config.access.clone(), &store, &limits)?;
        let cloudflare_door = file
            .config
            .cloudflare
            .clone()
            .map(|section| CloudflareDoor::new(section, host.way_out().clone(), &limits));

        let printer = if let Some(firmware) = firmware {
            RunsThePrinter::other_than_klipper(firmware)
        } else {
            let socket = file.config.klippy.socket.as_deref();

            RunsThePrinter::klipper_at(socket.unwrap_or(Path::new(DEFAULT_KLIPPY_SOCKET)))
        };
        let firmware = printer.firmware().as_ref();

        let print = Arc::new(PrintWatch::new(
            Arc::clone(printer.firmware()),
            store.last_print()?,
            limits.klipper_says_whether_it_prints,
        ));

        let spoolman = match &file.config.spoolman {
            Some(section) => Some(Spoolman::new(
                section,
                store.spool_use()?,
                host.way_out().clone(),
                firmware,
                &limits,
            )),
            None => None,
        };

        let mqtt = Arc::new(Mqtt::new(
            file.config.mqtt.clone(),
            host.way_out().clone(),
            &limits,
        ));

        Ok(Self(Arc::new(Shared {
            power: Power::new(&file.config.power, &host, firmware, &mqtt, &limits),
            sensors: Sensors::new(&file.config.sensor, &mqtt),
            lights: Lights::open(&store, &file.config.wled, &host, &limits),
            mqtt,
            spoolman,
            printer,
            files: FileWork::new(
                &file,
                host.home(),
                KlippersPlaces::remembered(&store),
                &limits,
                print.clone(),
            )?,
            cameras: CameraWork::new(&file.config.cameras, &host, &store, &limits)?,
            updates: Updates::open(&host, &store)?,
            host,
            gcodes: GcodeWork::new(&limits),
            checks: Checks::open(&limits, &store),
            print,
            job_queue: JobQueue::new(
                &file.config.job_queue,
                limits.queued_jobs,
                job_queue::jobs_kept_in(&store)?,
            ),
            put_off: PutOff::default(),
            packs: Packs::new(&limits),
            printer_cfg: PrinterCfg::default(),
            notices: Notices::open(&store),
            timelapse: Timelapse::open(&store),
            store: StoreWork::new(store, &limits),
            data_store: DataStore::new(&file.config.data_store, limits.stored_line_bytes),
            file,
            registry,
            access,
            cloudflare_door,
            connections: Arc::new(Connections::new(limits.clone())),
            agents: Agents::default(),
            restart: Restart::default(),
            dropped_last: InUse::default(),
            limits,
        })))
    }

    pub fn config(&self) -> &Config {
        &self.0.file.config
    }

    pub fn config_file(&self) -> &ConfigFile {
        &self.0.file
    }

    pub fn limits(&self) -> &Limits {
        &self.0.limits
    }

    pub fn registry(&self) -> &Registry {
        &self.0.registry
    }

    pub fn access(&self) -> &Access {
        &self.0.access
    }

    pub(crate) fn cloudflare_door(&self) -> Option<&CloudflareDoor> {
        self.0.cloudflare_door.as_ref()
    }

    pub fn connections(&self) -> &Arc<Connections> {
        &self.0.connections
    }

    pub(crate) fn agents(&self) -> &Agents {
        &self.0.agents
    }

    pub fn files(&self) -> &FileWork {
        &self.0.files
    }

    pub fn gcodes(&self) -> &GcodeWork {
        &self.0.gcodes
    }

    pub(crate) fn printer_cfg(&self) -> &PrinterCfg {
        &self.0.printer_cfg
    }

    pub(crate) fn checks(&self) -> &Checks {
        &self.0.checks
    }

    pub fn store(&self) -> &StoreWork {
        &self.0.store
    }

    pub(crate) fn data_store(&self) -> &DataStore {
        &self.0.data_store
    }

    pub fn host(&self) -> &Host {
        &self.0.host
    }

    pub(crate) fn cameras(&self) -> &CameraWork {
        &self.0.cameras
    }

    pub fn firmware(&self) -> &dyn Firmware {
        self.0.printer.firmware().as_ref()
    }

    pub(crate) fn klipper(&self) -> Option<&Klippy> {
        self.0.printer.klipper()
    }

    pub fn print(&self) -> &PrintWatch {
        &self.0.print
    }

    pub(crate) fn job_queue(&self) -> &JobQueue {
        &self.0.job_queue
    }

    pub(crate) fn packs(&self) -> &Packs {
        &self.0.packs
    }

    pub(crate) fn put_off(&self) -> &PutOff {
        &self.0.put_off
    }

    pub(crate) fn mqtt(&self) -> &Arc<Mqtt> {
        &self.0.mqtt
    }

    pub(crate) fn power(&self) -> &Power {
        &self.0.power
    }

    pub(crate) fn sensors(&self) -> &Sensors {
        &self.0.sensors
    }

    pub(crate) fn lights(&self) -> &Lights {
        &self.0.lights
    }

    pub(crate) fn spoolman(&self) -> Option<&Spoolman> {
        self.0.spoolman.as_ref()
    }

    pub(crate) fn notices(&self) -> &Notices {
        &self.0.notices
    }

    pub(crate) fn timelapse(&self) -> &Timelapse {
        &self.0.timelapse
    }

    pub(crate) fn updates(&self) -> &Updates {
        &self.0.updates
    }

    pub(crate) fn restart(&self) -> &Restart {
        &self.0.restart
    }

    pub(crate) fn how_it_ended(&self) -> Ended {
        self.restart().how_it_ended(&self.0.dropped_last)
    }

    pub(crate) fn tell_console(&self, line: String) {
        self.data_store()
            .console
            .lock()
            .response(&line, SystemTime::now());
        self.notify(&Notification::GcodeResponse { line });
    }

    pub fn notify(&self, notification: &Notification) {
        self.connections().notify(notification, |visitor| {
            self.access().admit(visitor, Purpose::Listen).is_ok()
        });
    }

    pub(crate) fn notify_each(&self, notification_for: impl Fn(&Visitor) -> Option<Notification>) {
        for connection in self.connections().all() {
            let visitor = connection.visitor();

            if self.access().admit(&visitor, Purpose::Listen).is_ok()
                && let Some(notification) = notification_for(&visitor)
            {
                connection.notify(&notification);
            }
        }
    }

    pub(crate) fn notify_others(&self, connection: &Connection, notification: &Notification) {
        self.connections()
            .notify_all_but(Some(connection.id()), notification, |visitor| {
                self.access().admit(visitor, Purpose::Listen).is_ok()
            });
    }
}
