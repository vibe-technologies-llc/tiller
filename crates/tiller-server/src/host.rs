use std::{
    convert::Infallible,
    future::pending,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use tiller_camera::{Priority, Programs};
use tiller_config::{MachineSection, ServiceName, home_folder};
use tiller_klippy::Snapshot;
use tiller_machine::{Load, Machine, MachineError, Moment, Tools, Unit};
use tiller_protocol::{
    Notification,
    calls::machine::{ProcStatUpdate, ServiceStates},
};
use tokio::time::{MissedTickBehavior, interval, sleep};

use crate::{Announcing, App, RecentLog, WayOut};

const SAMPLES_BETWEEN_THROTTLE_CHECKS: u32 = 10;
const THE_PROGRAM_THAT_RUNS: &str = "/proc/self/exe";
const BEFORE_FOLLOWING_AGAIN: Duration = Duration::from_secs(10);

pub struct Host {
    machine: Machine,
    home: Option<PathBuf>,
    log: RecentLog,
    way_out: WayOut,
    announcing: Announcing,
    has_the_usual_programs: bool,
    own_program: Option<PathBuf>,
    priority_of_programs: Priority,
    tools: Tools,
    started: Instant,
}

impl Host {
    pub fn new(machine: Machine) -> Self {
        Self {
            machine,
            home: None,
            log: RecentLog::default(),
            way_out: WayOut::Nowhere,
            announcing: Announcing::Nowhere,
            has_the_usual_programs: true,
            own_program: None,
            priority_of_programs: Priority::default(),
            tools: Tools::none(),
            started: Instant::now(),
        }
    }

    #[must_use]
    pub fn with_home(self, home: PathBuf) -> Self {
        Self {
            home: Some(home),
            ..self
        }
    }

    #[must_use]
    pub fn with_log(self, log: RecentLog) -> Self {
        Self { log, ..self }
    }

    #[must_use]
    pub fn with_way_out(self, way_out: WayOut) -> Self {
        Self { way_out, ..self }
    }

    #[must_use]
    pub fn with_announcing(self, announcing: Announcing) -> Self {
        Self { announcing, ..self }
    }

    #[must_use]
    pub fn without_the_usual_programs(self) -> Self {
        Self {
            has_the_usual_programs: false,
            ..self
        }
    }

    #[must_use]
    pub fn with_own_program(self, own_program: PathBuf) -> Self {
        Self {
            own_program: Some(own_program),
            ..self
        }
    }

    #[must_use]
    pub fn with_programs_at(self, priority_of_programs: Priority) -> Self {
        Self {
            priority_of_programs,
            ..self
        }
    }

    #[must_use]
    pub fn with_tools(self, tools: Tools) -> Self {
        Self { tools, ..self }
    }

    pub(crate) fn tools(&self) -> &Tools {
        &self.tools
    }

    pub(crate) fn own_program(&self) -> Option<&Path> {
        self.own_program.as_deref()
    }

    pub(crate) fn programs(&self, looked_in_first: Option<&Path>) -> Programs {
        let programs = if self.has_the_usual_programs {
            Programs::usual(looked_in_first)
        } else {
            Programs::in_folders(looked_in_first.map(Path::to_owned))
        };

        programs.at_priority(self.priority_of_programs)
    }

    pub(crate) fn this_computer(section: &MachineSection) -> Self {
        let named = section
            .services
            .iter()
            .map(ServiceName::as_str)
            .map(str::to_owned)
            .collect();
        let started = Instant::now();

        Self {
            machine: Machine::this_computer(named, Moment::now(started)),
            home: home_folder(),
            log: RecentLog::default(),
            way_out: WayOut::Internet,
            announcing: Announcing::TheNetwork,
            has_the_usual_programs: true,
            own_program: Some(PathBuf::from(THE_PROGRAM_THAT_RUNS)),
            priority_of_programs: Priority::default(),
            tools: Tools::of_this_computer(home_folder()),
            started,
        }
    }

    pub(crate) fn way_out(&self) -> &WayOut {
        &self.way_out
    }

    pub(crate) fn announcing(&self) -> Announcing {
        self.announcing
    }

    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    pub(crate) fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    pub(crate) async fn log(&self) -> Option<Vec<u8>> {
        match self.machine.journal_of_ours().await {
            Some(journal) => Some(journal),
            None => self.log.text(),
        }
    }

    pub fn now(&self) -> Moment {
        Moment::now(self.started)
    }

    pub fn warnings(&self) -> Vec<String> {
        self.machine
            .warnings()
            .iter()
            .map(ToString::to_string)
            .collect()
    }
}

pub async fn find_klippers_unit(app: &App) -> Result<(), MachineError> {
    match app.klippy().read(Snapshot::klippers_process) {
        Some(process) => app.host().machine().klipper_runs_as(process).await,
        None => Ok(()),
    }
}

pub async fn watch(app: &App) -> Infallible {
    if !app.host().machine().is_here() {
        pending::<()>().await;
    }

    tokio::select! {
        never = tell_the_load(app) => never,
        never = tell_of_services(app) => never,
    }
}

async fn tell_the_load(app: &App) -> Infallible {
    let machine = app.host().machine();
    let connections = app.connections();
    let mut throttled = None;

    loop {
        if let Err(error) = machine.look_for_trouble().await {
            tracing::warn!(%error, "this computer was not looked over");
        }

        connections.somebody().await;

        let mut ticks = interval(app.limits().sample_every);
        let mut samples = 0_u32;

        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        ticks.tick().await;

        while connections.count() > 0 {
            if samples.is_multiple_of(SAMPLES_BETWEEN_THROTTLE_CHECKS)
                && let Ok(Some(now)) = machine.throttled().await
                && throttled.as_ref() != Some(&now)
            {
                let is_worth_telling = throttled.is_some() || now.bits != 0;

                throttled = Some(now.clone());

                if is_worth_telling {
                    app.notify(&Notification::CpuThrottled { state: now });
                }
            }

            ticks.tick().await;
            samples = samples.wrapping_add(1);

            match machine.sample(app.host().now()).await {
                Ok(load) => app.notify(&Notification::ProcStatUpdate {
                    stats: update(load, connections.count()),
                }),
                Err(error) => tracing::warn!(%error, "the load was not read"),
            }
        }
    }
}

fn update(load: Load, websocket_connections: usize) -> ProcStatUpdate {
    ProcStatUpdate {
        moonraker_stats: load.process,
        cpu_temp: load.temperature,
        network: load.network,
        system_cpu_usage: load.processors,
        system_memory: load.memory,
        websocket_connections,
    }
}

async fn tell_of_services(app: &App) -> Infallible {
    let known = Mutex::new(ServiceStates::new());

    let tell = |unit: Unit| {
        let before = known.lock().insert(unit.name.clone(), unit.state.clone());

        if before.is_some_and(|before| before != unit.state) {
            app.notify(&Notification::ServiceStateChanged {
                services: ServiceStates::from([(unit.name, unit.state)]),
            });
        }
    };

    loop {
        let Err(error) = app.host().machine().follow_services(&tell).await;

        tracing::debug!(%error, "services are not followed");
        sleep(BEFORE_FOLLOWING_AGAIN).await;
    }
}
