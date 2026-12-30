mod commands;
mod jobs;
mod messages;
mod moves;
mod printing;
mod status;
mod tuning;

use std::{collections::BTreeMap, path::Path, time::Duration};

use serde_json::Value;
use tiller_protocol::KlippyState;

pub use self::jobs::Asker;
use self::jobs::Jobs;
use crate::{
    cartographer::Cartographer,
    config_file::ConfigFile,
    counted::Counted,
    display::Display,
    exclude_object::ExcludeObject,
    gcode_move::GcodeMove,
    heater::{HOTTEST_BED, HOTTEST_EXTRUDER, Heater, HeaterName, Sensor},
    idle::Idle,
    led::Led,
    macros::{Macros, RemoteCall},
    manual_probe::ActiveManualProbe,
    mesh::{BedMesh, Dent},
    plant::{BED_ELEMENT, EXTRUDER_ELEMENT, Plant, Powers, Saved, SimProbe},
    print_stats::PrintStats,
    refusal::Refusal,
    sd_card::SdCard,
    toolhead::Toolhead,
};

const READY: &str = "Printer is ready";
const STARTING: &str = "\nPrinter is not ready\nThe klippy host software is attempting to connect.  Please\nretry in a few moments.\n";
const AFTER_FAILURE: &str = "\nOnce the underlying issue is corrected, use the \"RESTART\"\ncommand to reload the config and restart the host software.\nPrinter is halted\n";
const AFTER_SHUTDOWN: &str = "\nOnce the underlying issue is corrected, use the\n\"FIRMWARE_RESTART\" command to reset the firmware, reload the\nconfig, and restart the host software.\nPrinter is shutdown\n";

const HOTEND_FAN_ABOVE: f64 = 50.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Output(String),
    RemoteCall(RemoteCall),
    Answer {
        asker: Asker,
        outcome: Result<Value, Refusal>,
    },
    Saved(Saved),
    Left(Departure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Departure {
    Restart,
    FirmwareRestart,
}

#[derive(Clone, Debug, Default)]
struct Pauses {
    is_paused: bool,
    is_sd_paused: bool,
    is_pause_sent: bool,
}

#[derive(Clone, Debug, Default)]
struct Outputs {
    fan: f64,
    exhaust: f64,
    hotend_fan: f64,
    caselight: f64,
    supply: f64,
}

#[derive(Clone, Copy, Debug)]
struct RunoutSensor {
    has_filament: bool,
    is_enabled: bool,
}

#[derive(Debug)]
pub struct Klippy {
    now: Duration,
    state: KlippyState,
    message: String,
    config: Counted<ConfigFile>,
    toolhead: Toolhead,
    moves: GcodeMove,
    extruder: Heater,
    bed: Heater,
    chamber: Sensor,
    outputs: Outputs,
    runout: RunoutSensor,
    sd: SdCard,
    stats: PrintStats,
    display: Display,
    pauses: Pauses,
    idle: Idle,
    exclusion: ExcludeObject,
    mesh: Counted<BedMesh>,
    cartographer: Counted<Cartographer>,
    manual_probe: Option<ActiveManualProbe>,
    probe: SimProbe,
    led: Led,
    endstops_to_save: [f64; 3],
    is_config_protected: bool,
    macros: Counted<Macros>,
    absent: Vec<&'static str>,
    endstops: BTreeMap<&'static str, bool>,
    jobs: Jobs,
    events: Vec<Event>,
}

impl Klippy {
    pub fn starting(now: Duration, plant: &Plant, gcodes: &Path) -> Self {
        let on_disk = &plant.on_disk;
        let macros = Macros::with(&[&plant.included[..], &on_disk.macros].concat());

        let config = if on_disk.fault.is_some() {
            ConfigFile::unread()
        } else {
            ConfigFile::new(
                gcodes,
                &plant.saved,
                plant.longest_extrusion,
                plant.mesh_radius,
                plant.probe,
                &macros,
            )
            .without(&on_disk.absent)
        };

        Self {
            now,
            state: KlippyState::Startup,
            message: STARTING.to_owned(),
            config: Counted::new(config),
            toolhead: Toolhead::new(plant.saved.endstops, plant.longest_extrusion),
            moves: GcodeMove::default(),
            extruder: Heater::new(EXTRUDER_ELEMENT, HOTTEST_EXTRUDER, plant.extruder),
            bed: Heater::new(BED_ELEMENT, HOTTEST_BED, plant.bed),
            chamber: Sensor::new(plant.chamber),
            outputs: Outputs::default(),
            runout: RunoutSensor {
                has_filament: plant.has_filament,
                is_enabled: true,
            },
            sd: SdCard::new(gcodes.to_owned()),
            stats: PrintStats::default(),
            display: Display::default(),
            pauses: Pauses::default(),
            idle: Idle::default(),
            exclusion: ExcludeObject::default(),
            mesh: Counted::new(BedMesh::new(&plant.saved.meshes, plant.dent)),
            cartographer: Counted::new(Cartographer::new(
                &plant.saved.scan_models,
                &plant.saved.touch_models,
                plant.touch_outcome == crate::plant::TouchOutcome::NoThreshold,
            )),
            manual_probe: None,
            probe: plant.probe,
            led: Led::default(),
            endstops_to_save: plant.saved.endstops,
            is_config_protected: plant.is_config_protected,
            macros: Counted::new(macros),
            absent: on_disk.absent.clone(),
            endstops: BTreeMap::new(),
            jobs: Jobs::default(),
            events: Vec::new(),
        }
    }

    pub fn state(&self) -> KlippyState {
        self.state
    }

    pub fn state_message(&self) -> &str {
        &self.message
    }

    pub fn is_ready(&self) -> bool {
        self.state == KlippyState::Ready
    }

    pub fn has_loaded(&self) -> bool {
        matches!(self.state, KlippyState::Ready | KlippyState::Shutdown)
    }

    pub fn dent_the_bed(&mut self, dent: Dent) {
        self.mesh.change().dent(dent);
    }

    pub fn become_ready(&mut self) {
        if self.state != KlippyState::Startup {
            return;
        }

        self.state = KlippyState::Ready;
        READY.clone_into(&mut self.message);
        self.respond_info("Klipper state: Ready");
    }

    pub fn fail(&mut self, reason: &str) {
        if self.state != KlippyState::Startup {
            return;
        }

        self.state = KlippyState::Error;
        self.message = format!("{reason}\n{AFTER_FAILURE}");
    }

    pub fn shut_down(&mut self, reason: &str) {
        if self.state == KlippyState::Shutdown {
            return;
        }

        let was_ready = self.is_ready();

        if self.state != KlippyState::Error {
            self.message = format!("{reason}{AFTER_SHUTDOWN}");
        }

        self.state = KlippyState::Shutdown;
        self.toolhead.motion.halt();
        self.extruder.cut_power();
        self.bed.cut_power();

        if self.sd.is_active() {
            self.sd.ask_to_pause();
        }

        if was_ready {
            self.respond_info("Klipper state: Shutdown");
        }
    }

    pub fn protect_config(&mut self) {
        self.is_config_protected = true;
    }

    pub fn set_cartographer_touch_fails(&mut self, fails: bool) {
        self.cartographer.change().set_touch_fails(fails);
    }

    pub fn note_filament(&mut self, has_filament: bool) {
        let ran_out = self.runout.has_filament && !has_filament;

        self.runout.has_filament = has_filament;

        if ran_out && self.runout.is_enabled && self.is_ready() && self.idle.is_printing() {
            self.send_pause();
            self.pause_soon();
        }
    }

    pub fn powers(&self) -> Powers {
        Powers {
            extruder: self.extruder.power(),
            bed: self.bed.power(),
        }
    }

    pub fn read_sensors(&mut self, plant: &Plant) {
        if self.state == KlippyState::Shutdown {
            return;
        }

        self.extruder.read(plant.extruder);
        self.bed.read(plant.bed);
        self.chamber.read(plant.chamber);

        let is_hot = self.extruder.target() > 0.0 || self.extruder.reading() > HOTEND_FAN_ABOVE;

        self.outputs.hotend_fan = f64::from(u8::from(is_hot));

        if !self.is_ready() {
            return;
        }

        let is_busy = self.toolhead.motion.is_moving() || self.jobs.is_running();

        if self.idle.has_timed_out(is_busy, self.now) {
            self.turn_heaters_off();
            self.toolhead.turn_motors_off();
        }

        self.display
            .forget_old_progress(self.idle.is_printing(), self.now);
    }

    pub fn spend(&mut self, elapsed: Duration) {
        self.now += elapsed;
        self.toolhead.motion.travel(elapsed);
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    fn heater(&mut self, name: HeaterName) -> &mut Heater {
        match name {
            HeaterName::Extruder => &mut self.extruder,
            HeaterName::Bed => &mut self.bed,
        }
    }

    fn turn_heaters_off(&mut self) {
        self.extruder.turn_off();
        self.bed.turn_off();
    }

    fn respond(&mut self, message: impl Into<String>) {
        self.events.push(Event::Output(message.into()));
    }

    fn respond_info(&mut self, message: &str) {
        let lines: Vec<&str> = message.trim().lines().map(str::trim).collect();

        self.respond(format!("// {}", lines.join("\n// ")));
    }

    fn respond_error(&mut self, message: &str) {
        let message = message.trim();
        let first = message.lines().next().unwrap_or_default().trim();

        if message.contains('\n') {
            self.respond_info(message);
        }

        self.respond(format!("!! {first}"));
    }
}
