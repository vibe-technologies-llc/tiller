use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use parking_lot::Mutex;
use tiller_protocol::calls::{
    cameras::DeviceControl,
    machine::{
        CanNode, InstanceIds, ProcStats, SerialDevice, SudoInfo, SystemInfo, Throttled, UsbDevice,
        V4l2Device, Virtualization,
    },
};
use tokio::{
    sync,
    task::spawn_blocking,
    time::{sleep, timeout},
};

use crate::{
    AfterTheRun, AllowedServices, CaptureDevice, GpioLine, HostWarning, Kernel, Load, MachineError,
    MeasuredFile, PowerAction, Process, RunningKernel, RunningKlipper, Service, ServiceAction,
    ServiceKind, ServiceManager, ServiceRun, Sighting, Systemd, Unit, cpu, distribution, journal,
    kernel::NoKernel,
    klippers,
    manager::NoServiceManager,
    network, process,
    run::{is_stopped, is_stopped_or_stopping},
    sampler::Sampler,
    sd_card, serial,
    throttling::{Throttling, is_a_raspberry_pi},
    tree::Tree,
    usb, user, video, virtualization,
};

const LONGEST_READING: Duration = Duration::from_secs(5);
const BETWEEN_LOOKS_AT_A_STOPPING_SERVICE: Duration = Duration::from_millis(100);
const OLDEST_SAMPLE_TOLD: Duration = Duration::from_secs(2);
const USUAL_CAN_INTERFACE: &str = "can0";
const USUAL_KLIPPER: &str = "klipper";
const USUAL_NAME_OF_OURS: &str = "tillerd";
const HOST_NAME: &str = "proc/sys/kernel/hostname";
const MACHINE_ID: &str = "etc/machine-id";
const NOWHERE: &str = "/dev/null/nowhere";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub unix: f64,
    pub since_start: Duration,
}

impl Moment {
    pub fn now(start: Instant) -> Self {
        Self {
            unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64(),
            since_start: start.elapsed(),
        }
    }
}

#[derive(Clone)]
pub struct Machine(Arc<Shared>);

struct Shared {
    is_here: bool,
    tree: Tree,
    kernel: Box<dyn Kernel>,
    manager: Box<dyn ServiceManager>,
    allowed: AllowedServices,
    sampler: Mutex<Sampler>,
    klippers_unit: Mutex<Option<String>>,
    warnings: Mutex<Vec<HostWarning>>,
    asking_the_firmware: sync::Mutex<()>,
    asking_the_can_bus: sync::Mutex<()>,
    asking_the_journal: sync::Mutex<()>,
    acting_on_klippers_service: sync::Mutex<()>,
}

impl Machine {
    pub fn this_computer(named: Vec<String>, now: Moment) -> Self {
        Self::new("/", RunningKernel, Systemd::default(), named, now)
    }

    pub fn absent() -> Self {
        let never = Moment {
            unix: 0.0,
            since_start: Duration::ZERO,
        };

        Self::assemble(
            false,
            NOWHERE,
            NoKernel,
            NoServiceManager,
            Vec::new(),
            never,
        )
    }

    pub fn new(
        root: impl Into<PathBuf>,
        kernel: impl Kernel + 'static,
        manager: impl ServiceManager + 'static,
        named: Vec<String>,
        now: Moment,
    ) -> Self {
        Self::assemble(true, root, kernel, manager, named, now)
    }

    fn assemble(
        is_here: bool,
        root: impl Into<PathBuf>,
        kernel: impl Kernel + 'static,
        manager: impl ServiceManager + 'static,
        named: Vec<String>,
        now: Moment,
    ) -> Self {
        let tree = Tree::at(root);
        let ours = user::unit_of(&tree, "self").filter(|unit| is_ours(unit));

        Self(Arc::new(Shared {
            is_here,
            sampler: Mutex::new(Sampler::new(&tree, &kernel, now)),
            allowed: AllowedServices::new(ours, named),
            tree,
            kernel: Box::new(kernel),
            manager: Box::new(manager),
            klippers_unit: Mutex::default(),
            warnings: Mutex::default(),
            asking_the_firmware: sync::Mutex::default(),
            asking_the_can_bus: sync::Mutex::default(),
            asking_the_journal: sync::Mutex::default(),
            acting_on_klippers_service: sync::Mutex::default(),
        }))
    }

    pub fn root(&self) -> PathBuf {
        self.0.tree.path("")
    }

    pub fn is_here(&self) -> bool {
        self.0.is_here
    }

    pub async fn journal_of_ours(&self) -> Option<Vec<u8>> {
        let unit = self.0.allowed.ours()?;
        let _one_at_a_time = self.0.asking_the_journal.lock().await;

        journal::read(&self.0.tree, unit).await
    }

    pub async fn system_info(&self) -> Result<SystemInfo, MachineError> {
        let units = self.units().await;
        let virtualization = self.virtualization().await?;
        let instance_ids = InstanceIds {
            moonraker: self
                .0
                .allowed
                .ours()
                .unwrap_or(USUAL_NAME_OF_OURS)
                .to_owned(),
            klipper: self
                .klippers_unit()
                .unwrap_or_else(|| USUAL_KLIPPER.to_owned()),
        };

        self.blocking(move |shared| {
            let Shared { tree, kernel, .. } = shared;
            let provider = if units.is_ok() {
                "systemd_dbus"
            } else {
                "none"
            };
            let units = units.unwrap_or_default();

            SystemInfo {
                provider: provider.to_owned(),
                cpu_info: cpu::read(tree, &**kernel),
                sd_info: sd_card::read(tree),
                distribution: distribution::read(tree),
                virtualization,
                network: network::interfaces(tree, &**kernel),
                canbus: network::can_interfaces(tree, &**kernel),
                available_services: units.iter().map(|unit| unit.name.clone()).collect(),
                service_state: units
                    .into_iter()
                    .map(|unit| (unit.name, unit.state))
                    .collect(),
                instance_ids,
            }
        })
        .await
    }

    pub async fn sample(&self, now: Moment) -> Result<Load, MachineError> {
        self.blocking(move |shared| {
            shared
                .sampler
                .lock()
                .sample(&shared.tree, &*shared.kernel, now)
        })
        .await
    }

    pub async fn proc_stats(
        &self,
        now: Moment,
        websocket_connections: usize,
    ) -> Result<ProcStats, MachineError> {
        let throttled_state = self.throttled().await?;

        self.blocking(move |shared| {
            let Shared { tree, kernel, .. } = shared;
            let mut sampler = shared.sampler.lock();

            if sampler.is_empty() || sampler.age(now) > OLDEST_SAMPLE_TOLD {
                sampler.sample(tree, &**kernel, now);
            }

            let last = sampler.last().clone();

            ProcStats {
                moonraker_stats: sampler.history().cloned().collect(),
                throttled_state,
                cpu_temp: last.temperature,
                network: last.network,
                system_cpu_usage: last.processors,
                system_memory: last.memory,
                system_uptime: uptime(tree).unwrap_or_default(),
                websocket_connections,
            }
        })
        .await
    }

    pub async fn throttled(&self) -> Result<Option<Throttled>, MachineError> {
        let _one_at_a_time = self.0.asking_the_firmware.lock().await;

        match self
            .blocking(|shared| Throttling::find(&shared.tree))
            .await?
        {
            Some(way) => Ok(way.read().await),
            None => Ok(None),
        }
    }

    pub async fn usb_devices(&self) -> Result<Vec<UsbDevice>, MachineError> {
        self.blocking(|shared| usb::devices(&shared.tree)).await
    }

    pub async fn serial_devices(&self) -> Result<Vec<SerialDevice>, MachineError> {
        self.blocking(|shared| serial::devices(&shared.tree)).await
    }

    pub async fn video_devices(&self) -> Result<Vec<V4l2Device>, MachineError> {
        self.blocking(|shared| video::devices(&shared.tree, &*shared.kernel))
            .await
    }

    pub async fn capture_devices(&self) -> Result<Vec<CaptureDevice>, MachineError> {
        self.blocking(|shared| video::capture_devices(&shared.tree, &*shared.kernel))
            .await
    }

    pub async fn camera_controls(
        &self,
        device: &CaptureDevice,
    ) -> Result<Vec<DeviceControl>, MachineError> {
        let path = device.path.trim_start_matches('/').to_owned();

        self.blocking(move |shared| shared.kernel.camera_controls(&shared.tree.path(path)))
            .await
    }

    pub async fn set_camera_controls(
        &self,
        device: &CaptureDevice,
        values: BTreeMap<String, i32>,
        to_default: Vec<String>,
    ) -> Result<(), MachineError> {
        let path = device.path.trim_start_matches('/').to_owned();

        self.blocking(move |shared| {
            video::set_controls(
                &*shared.kernel,
                &shared.tree.path(path),
                &values,
                &to_default,
            );
        })
        .await
    }

    pub async fn turn_on_the_can_bus(&self) -> CanTurn<'_> {
        CanTurn {
            machine: self,
            _one_at_a_time: self.0.asking_the_can_bus.lock().await,
        }
    }

    pub async fn measure(&self, file: MeasuredFile) -> Result<String, MachineError> {
        self.blocking(move |shared| file.read(&shared.tree)).await?
    }

    pub async fn host_name(&self) -> Result<Option<String>, MachineError> {
        self.blocking(|shared| shared.tree.line(HOST_NAME)).await
    }

    pub async fn machine_id(&self) -> Result<Option<String>, MachineError> {
        self.blocking(|shared| shared.tree.line(MACHINE_ID)).await
    }

    pub async fn output_line(
        &self,
        chip: String,
        line: u32,
        is_inverted: bool,
    ) -> Result<GpioLine, MachineError> {
        self.blocking(move |shared| {
            GpioLine::open(&shared.tree, &*shared.kernel, &chip, line, is_inverted)
        })
        .await?
    }

    pub async fn sudo_info(&self, check_access: bool) -> Result<SudoInfo, MachineError> {
        self.blocking(move |shared| SudoInfo {
            sudo_access: check_access.then_some(false),
            linux_user: user::name(&shared.tree, shared.kernel.user()),
            sudo_requested: false,
            request_messages: Vec::new(),
        })
        .await
    }

    pub async fn klipper_runs_as(&self, process: u32) -> Result<(), MachineError> {
        self.blocking(move |shared| {
            let unit = user::unit_of(&shared.tree, process.to_string())
                .filter(|unit| shared.allowed.kind_of(unit).is_some());

            if unit.is_some() {
                *shared.klippers_unit.lock() = unit;
            }
        })
        .await
    }

    pub fn klippers_unit(&self) -> Option<String> {
        self.0.klippers_unit.lock().clone()
    }

    pub async fn running_klippers(&self) -> Result<BTreeSet<RunningKlipper>, MachineError> {
        self.blocking(|shared| klippers::running(&shared.tree))
            .await
    }

    pub async fn identify(&self, process: u32) -> Result<Option<Process>, MachineError> {
        self.blocking(move |shared| process::identify(&shared.tree, process))
            .await
    }

    pub async fn look_for(&self, process: Process) -> Result<Sighting, MachineError> {
        self.blocking(move |shared| process::look_for(&shared.tree, &process))
            .await
    }

    pub async fn service(&self, asked: &str) -> Result<Service, MachineError> {
        let allowed = &self.0.allowed;
        let meant = allowed.meant_by(asked);

        let kind = allowed
            .kind_of(meant)
            .ok_or_else(|| MachineError::NotAllowed(asked.to_owned()))?;

        self.units()
            .await?
            .into_iter()
            .find(|unit| unit.name == meant)
            .map(|unit| Service {
                name: unit.name,
                kind,
            })
            .ok_or_else(|| MachineError::NotInstalled(meant.to_owned()))
    }

    pub fn runs_klipper(&self, service: &Service) -> bool {
        service.kind == ServiceKind::Klipper
            || self.0.klippers_unit.lock().as_ref() == Some(&service.name)
    }

    pub async fn act(&self, action: ServiceAction, service: &Service) -> Result<(), MachineError> {
        if service.kind == ServiceKind::Ours && action != ServiceAction::Restart {
            return Err(MachineError::OwnService(action));
        }

        self.0.manager.act(action, service).await
    }

    pub async fn wait_until_stopped(
        &self,
        service: &Service,
        longest: Duration,
    ) -> Result<(), MachineError> {
        let stopped = async {
            while !self.is_stopped(service).await? {
                sleep(BETWEEN_LOOKS_AT_A_STOPPING_SERVICE).await;
            }

            Ok(())
        };

        timeout(longest, stopped)
            .await
            .unwrap_or_else(|_| Err(MachineError::StillRunning(service.name.clone())))
    }

    pub async fn turn_on_klippers_service(&self) -> sync::MutexGuard<'_, ()> {
        self.0.acting_on_klippers_service.lock().await
    }

    pub async fn run_of(&self, service: &Service) -> Result<ServiceRun, MachineError> {
        Ok(ServiceRun {
            unit: service.name.clone(),
            run: in_time(self.0.manager.last_run(service)).await?,
            boot: self.this_boot().await?,
        })
    }

    pub async fn what_followed(&self, before: &ServiceRun) -> Result<AfterTheRun, MachineError> {
        if self.this_boot().await? != before.boot {
            return Ok(AfterTheRun::AnotherBoot);
        }

        let units = self.units().await?;
        let found = units.into_iter().find(|unit| unit.name == before.unit);

        let Some((unit, kind)) =
            found.and_then(|unit| Some((unit, self.0.allowed.kind_of(&before.unit)?)))
        else {
            return Ok(AfterTheRun::Uninstalled);
        };

        if !is_stopped_or_stopping(&unit.state) {
            return Ok(AfterTheRun::RunsNow);
        }

        let service = Service {
            name: unit.name,
            kind,
        };
        let last = in_time(self.0.manager.last_run(&service)).await?;

        if last.is_empty() || last == before.run {
            Ok(AfterTheRun::NothingSince(service))
        } else {
            Ok(AfterTheRun::RanAgain)
        }
    }

    pub async fn refuse_inside_a_container(&self, action: PowerAction) -> Result<(), MachineError> {
        match virtualization::container_in(self.virtualization().await?) {
            Some(container) => Err(MachineError::InsideContainer { action, container }),
            None => Ok(()),
        }
    }

    pub async fn power(&self, action: PowerAction) -> Result<(), MachineError> {
        self.0.manager.power(action).await
    }

    pub async fn follow_services(
        &self,
        tell: &(dyn Fn(Unit) + Send + Sync),
    ) -> Result<Infallible, MachineError> {
        self.0.manager.follow(&self.0.allowed, tell).await
    }

    pub fn warnings(&self) -> Vec<HostWarning> {
        self.0.warnings.lock().clone()
    }

    pub async fn look_for_trouble(&self) -> Result<(), MachineError> {
        let container = virtualization::container_in(self.virtualization().await?);
        let may_power = in_time(self.0.manager.may_power()).await;
        let is_a_raspberry_pi = self
            .blocking(|shared| is_a_raspberry_pi(&shared.tree))
            .await?;

        let mut warnings = Vec::new();

        match (&container, may_power) {
            (_, Err(_)) => warnings.push(HostWarning::NoServiceManager),
            (None, Ok(false)) => warnings.push(HostWarning::PowerNotPermitted),
            _ => {}
        }

        if let Some(container) = container {
            warnings.push(HostWarning::InsideContainer(container));
        }

        if is_a_raspberry_pi && self.throttled().await?.is_none() {
            warnings.push(HostWarning::ThrottlingNotTold);
        }

        *self.0.warnings.lock() = warnings;

        Ok(())
    }

    async fn is_stopped(&self, service: &Service) -> Result<bool, MachineError> {
        let units = self.units().await?;

        Ok(units
            .iter()
            .filter(|unit| unit.name == service.name)
            .all(|unit| is_stopped(&unit.state)))
    }

    async fn this_boot(&self) -> Result<String, MachineError> {
        self.blocking(|shared| process::this_boot(&shared.tree).unwrap_or_default())
            .await
    }

    async fn units(&self) -> Result<Vec<Unit>, MachineError> {
        in_time(self.0.manager.loaded(&self.0.allowed)).await
    }

    async fn virtualization(&self) -> Result<Virtualization, MachineError> {
        let told = in_time(self.0.manager.virtualization()).await.ok();

        self.blocking(move |shared| virtualization::read(&shared.tree, told.as_deref()))
            .await
    }

    async fn blocking<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Shared) -> T + Send + 'static,
    ) -> Result<T, MachineError> {
        let shared = self.0.clone();

        spawn_blocking(move || read(&shared))
            .await
            .map_err(|_| MachineError::BrokenOff)
    }
}

#[must_use = "the turn ends when it is dropped"]
pub struct CanTurn<'a> {
    machine: &'a Machine,
    _one_at_a_time: sync::MutexGuard<'a, ()>,
}

impl CanTurn<'_> {
    pub async fn nodes(self, interface: Option<String>) -> Result<Vec<CanNode>, MachineError> {
        let interface = interface.unwrap_or_else(|| USUAL_CAN_INTERFACE.to_owned());

        self.machine
            .blocking(move |shared| {
                let Shared { tree, kernel, .. } = shared;

                let known = network::can_interfaces(tree, &**kernel);

                if known.is_empty() {
                    return Ok(Vec::new());
                }

                let index = known
                    .contains_key(&interface)
                    .then(|| network::index_of(tree, &interface))
                    .flatten();

                let Some(index) = index else {
                    return Err(MachineError::UnknownCanInterface(interface));
                };

                kernel
                    .unassigned_can_nodes(index)
                    .map_err(|source| MachineError::CanBus { interface, source })
            })
            .await?
    }
}

async fn in_time<T>(
    reading: impl Future<Output = Result<T, MachineError>>,
) -> Result<T, MachineError> {
    timeout(LONGEST_READING, reading)
        .await
        .unwrap_or(Err(MachineError::TookTooLong))
}

fn is_ours(unit: &str) -> bool {
    unit.strip_prefix(USUAL_NAME_OF_OURS)
        .is_some_and(|instance| instance.is_empty() || instance.starts_with('@'))
}

fn uptime(tree: &Tree) -> Option<f64> {
    tree.line("proc/uptime")?
        .split_ascii_whitespace()
        .next()?
        .parse()
        .ok()
}
