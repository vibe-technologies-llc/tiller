mod requests;

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use serde_json::{Map, Value};
use tiller_protocol::{KlippyState, StatusTree, calls::printer::ObjectSelection};

use crate::{
    config_on_disk::ConfigOnDisk,
    connection::{Connection, ConnectionId, Fields, with_params},
    include::IncludedMacro,
    klippy::{Asker, Departure, Event, Klippy},
    mesh::Dent,
    plant::{Plant, Powers, SENSOR_PERIOD},
    refusal::Refusal,
    request::{Request, answer},
    sight::Sight,
};

const STATUS_PERIOD: Duration = SENSOR_PERIOD;
const DOWN_FOR: Duration = Duration::from_secs(1);
const STARTS_FOR: Duration = Duration::from_secs(2);

const MCU_STILL_SHUT_DOWN: &str = "Can not update MCU 'mcu' config as it is shutdown";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Arrival {
    #[default]
    Ready,
    Starting,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Send {
        connection: ConnectionId,
        message: Value,
    },
    Vanish,
    Appear,
}

#[derive(Clone, Copy, Debug)]
pub struct Host {
    pub process: u32,
    pub user: u32,
    pub group: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installation {
    pub klipper_path: PathBuf,
    pub log_file: PathBuf,
}

impl Default for Installation {
    fn default() -> Self {
        Self {
            klipper_path: "/home/pi/klipper".into(),
            log_file: "/home/pi/printer_data/logs/klippy.log".into(),
        }
    }
}

#[derive(Debug)]
enum Presence {
    Here(Box<Klippy>),
    Away { back_at: Option<Duration> },
}

#[derive(Debug)]
struct Startup {
    ends_at: Duration,
    arrival: Arrival,
}

#[derive(Debug)]
pub struct SimulatedPrinter {
    now: Duration,
    next_tick: Duration,
    gcodes: PathBuf,
    host: Host,
    installation: Installation,
    plant: Plant,
    presence: Presence,
    startup: Option<Startup>,
    connections: BTreeMap<ConnectionId, Connection>,
    scripts: Vec<String>,
    effects: Vec<Effect>,
}

impl SimulatedPrinter {
    pub fn new(gcodes: PathBuf, host: Host, arrival: Arrival) -> Self {
        let mut printer = Self {
            now: Duration::ZERO,
            next_tick: STATUS_PERIOD,
            gcodes,
            host,
            installation: Installation::default(),
            plant: Plant::default(),
            presence: Presence::Away { back_at: None },
            startup: None,
            connections: BTreeMap::new(),
            scripts: Vec::new(),
            effects: Vec::new(),
        };

        printer.appear(arrival);
        printer.effects.clear();
        printer
    }

    pub fn now(&self) -> Duration {
        self.now
    }

    pub fn scripts(&self) -> &[String] {
        &self.scripts
    }

    pub fn subscriptions(&self) -> Vec<ObjectSelection> {
        self.connections
            .values()
            .filter_map(|known| Some(known.subscription.as_ref()?.query.selection().clone()))
            .collect()
    }

    pub fn status(&self) -> StatusTree {
        let Presence::Here(klippy) = &self.presence else {
            return StatusTree::default();
        };

        klippy
            .object_names()
            .into_iter()
            .filter_map(|name| {
                let status = klippy.object(&name)?;

                Some((name, status))
            })
            .collect()
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn advance(&mut self, elapsed: Duration) {
        let end = self.now + elapsed;

        while self.now < end {
            let mut next = end.min(self.next_tick);

            for moment in [self.wakes_at(), self.arrives_at()].into_iter().flatten() {
                next = next.min(moment.max(self.now));
            }

            self.spend(next.saturating_sub(self.now));

            if self.now == self.next_tick {
                self.next_tick += STATUS_PERIOD;
                self.read_sensors();
                self.settle();
                self.send_updates();
            } else {
                self.settle();
            }
        }
    }

    pub fn opened(&mut self, connection: ConnectionId) {
        self.connections.insert(connection, Connection::default());
    }

    pub fn closed(&mut self, connection: ConnectionId) {
        self.connections.remove(&connection);
    }

    pub fn receive(&mut self, connection: ConnectionId, message: &[u8]) {
        let Some(request) = Request::read(message) else {
            return;
        };
        let asker = Asker::Request {
            connection,
            id: request.id.clone(),
        };

        match self.handle(connection, &request, asker) {
            Ok(None) => {}
            Ok(Some(result)) => self.send_answer(connection, request.id, Ok(result)),
            Err(refusal) => self.send_answer(connection, request.id, Err(refusal)),
        }

        self.settle();
    }

    pub fn call_remote_method(&mut self, method: &str, params: &Fields) -> bool {
        let calls: Vec<Effect> = self
            .connections
            .iter()
            .filter_map(|(connection, known)| {
                Some(Effect::Send {
                    connection: *connection,
                    message: with_params(known.remote_methods.get(method)?, params.clone()),
                })
            })
            .collect();
        let has_listener = !calls.is_empty();

        self.effects.extend(calls);
        has_listener
    }

    pub fn install(&mut self, installation: Installation) {
        self.installation = installation;
    }

    pub fn include(&mut self, macros: Vec<IncludedMacro>) {
        self.plant.included.extend(macros);
    }

    pub fn read_config(&mut self, file: PathBuf) {
        self.plant.config_file = Some(file);
    }

    pub fn allow_extrusions_of(&mut self, millimetres: f64) {
        self.plant.longest_extrusion = millimetres;
    }

    pub fn round_the_bed(&mut self, radius: f64) {
        self.plant.mesh_radius = Some(radius);
    }

    pub fn with_cartographer(&mut self) {
        self.plant.probe = crate::plant::SimProbe::Cartographer;
    }

    pub fn fail_cartographer_touch(&mut self) {
        self.set_cartographer_touch_fails(true);
    }

    pub fn allow_cartographer_touch(&mut self) {
        self.set_cartographer_touch_fails(false);
    }

    fn set_cartographer_touch_fails(&mut self, fails: bool) {
        self.plant.touch_outcome = if fails {
            crate::plant::TouchOutcome::NoThreshold
        } else {
            crate::plant::TouchOutcome::FindsThreshold
        };

        if let Some(klippy) = self.klippy() {
            klippy.set_cartographer_touch_fails(fails);
        }
    }

    pub fn without_probe(&mut self) {
        self.plant.probe = crate::plant::SimProbe::None;
    }

    pub fn dent_the_bed(&mut self, dent: Dent) {
        self.plant.dent = Some(dent);

        if let Some(klippy) = self.klippy() {
            klippy.dent_the_bed(dent);
        }
    }

    pub fn protect_config(&mut self) {
        self.plant.is_config_protected = true;

        if let Some(klippy) = self.klippy() {
            klippy.protect_config();
        }
    }

    pub fn set_filament(&mut self, has_filament: bool) {
        self.plant.has_filament = has_filament;

        if let Some(klippy) = self.klippy() {
            klippy.note_filament(has_filament);
        }

        self.settle();
    }

    pub fn shut_down(&mut self, reason: &str) {
        if let Some(klippy) = self.klippy() {
            klippy.shut_down(reason);
        }

        self.settle();
    }

    pub fn finish_startup(&mut self, arrival: Arrival) {
        self.startup = None;

        let arrival = match (&self.plant.on_disk.fault, arrival) {
            (Some(fault), Arrival::Ready) => Arrival::Failed(fault.clone()),
            (_, arrival) => arrival,
        };

        if arrival == Arrival::Ready {
            self.plant.is_mcu_halted = false;
        }

        if let Some(klippy) = self.klippy() {
            match arrival {
                Arrival::Ready => klippy.become_ready(),
                Arrival::Starting => {}
                Arrival::Failed(reason) => klippy.fail(&reason),
            }
        }

        self.settle();
    }

    pub fn vanish(&mut self) {
        if matches!(self.presence, Presence::Here(_)) {
            self.effects.push(Effect::Vanish);
        }

        self.presence = Presence::Away { back_at: None };
        self.startup = None;
        self.connections.clear();
    }

    pub fn appear(&mut self, arrival: Arrival) {
        self.vanish();

        if let Some(file) = &self.plant.config_file {
            self.plant.on_disk = ConfigOnDisk::read(file);
        }

        self.presence = Presence::Here(Box::new(Klippy::starting(
            self.now,
            &self.plant,
            &self.gcodes,
        )));
        self.effects.push(Effect::Appear);
        self.finish_startup(arrival);
    }

    fn klippy(&mut self) -> Option<&mut Klippy> {
        match &mut self.presence {
            Presence::Here(klippy) => Some(klippy),
            Presence::Away { .. } => None,
        }
    }

    fn wakes_at(&self) -> Option<Duration> {
        match &self.presence {
            Presence::Here(klippy) => klippy.wakes_at(),
            Presence::Away { back_at } => *back_at,
        }
    }

    fn arrives_at(&self) -> Option<Duration> {
        self.startup.as_ref().map(|startup| startup.ends_at)
    }

    fn spend(&mut self, elapsed: Duration) {
        self.now += elapsed;

        if let Some(klippy) = self.klippy() {
            klippy.spend(elapsed);
        }
    }

    fn read_sensors(&mut self) {
        let powers = self
            .klippy()
            .map_or_else(Powers::default, |klippy| klippy.powers());

        self.plant.spend_sensor_period(powers);

        if let Presence::Here(klippy) = &mut self.presence {
            klippy.read_sensors(&self.plant);
        }
    }

    fn settle(&mut self) {
        if let Some(startup) = self.startup.take_if(|startup| startup.ends_at <= self.now) {
            self.finish_startup(startup.arrival);
            return;
        }

        match &mut self.presence {
            Presence::Here(klippy) => {
                klippy.settle();

                let events = klippy.take_events();

                self.handle_events(events);
            }

            Presence::Away {
                back_at: Some(moment),
            } if *moment <= self.now => self.return_from_restart(),

            Presence::Away { .. } => {}
        }
    }

    fn return_from_restart(&mut self) {
        let arrival = if self.plant.is_mcu_halted {
            Arrival::Failed(MCU_STILL_SHUT_DOWN.to_owned())
        } else {
            Arrival::Ready
        };

        self.appear(Arrival::Starting);
        self.startup = Some(Startup {
            ends_at: self.now + STARTS_FOR,
            arrival,
        });
    }

    fn handle_events(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Output(line) => self.send_output(&line),

                Event::RemoteCall(call) => {
                    self.call_remote_method(&call.method, &call.params);
                }

                Event::Answer {
                    asker: Asker::Request { connection, id },
                    outcome,
                } => self.send_answer(connection, id, outcome),

                Event::Answer { .. } => {}
                Event::Saved(saved) => self.plant.saved = saved,
                Event::Left(departure) => self.leave(departure),
            }
        }
    }

    fn leave(&mut self, departure: Departure) {
        let is_shut_down = self
            .klippy()
            .is_some_and(|klippy| klippy.state() == KlippyState::Shutdown);

        self.plant.is_mcu_halted = match departure {
            Departure::Restart => self.plant.is_mcu_halted || is_shut_down,
            Departure::FirmwareRestart => false,
        };
        self.vanish();
        self.presence = Presence::Away {
            back_at: Some(self.now + DOWN_FOR),
        };
    }

    fn send_answer(
        &mut self,
        connection: ConnectionId,
        id: Value,
        outcome: Result<Value, Refusal>,
    ) {
        if self.connections.contains_key(&connection)
            && let Some(message) = answer(id, outcome)
        {
            self.effects.push(Effect::Send {
                connection,
                message,
            });
        }
    }

    fn send_output(&mut self, line: &str) {
        for (connection, known) in &self.connections {
            if let Some(template) = &known.output {
                let params = Map::from_iter([("response".to_owned(), line.into())]);

                self.effects.push(Effect::Send {
                    connection: *connection,
                    message: with_params(template, params),
                });
            }
        }
    }

    fn send_updates(&mut self) {
        let Presence::Here(klippy) = &self.presence else {
            return;
        };
        let now = self.now.as_secs_f64();
        let mut sight = Sight::of(klippy);

        for (connection, known) in &mut self.connections {
            let Some(subscription) = &mut known.subscription else {
                continue;
            };

            if let Some(message) = subscription.update(now, &mut sight) {
                self.effects.push(Effect::Send {
                    connection: *connection,
                    message,
                });
            }
        }
    }
}
