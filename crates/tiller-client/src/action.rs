mod effect;
mod offer;
pub(crate) mod script;

use std::fmt;

use tiller_protocol::{
    KlippyState,
    calls::printer::SaveConfig,
    objects::{self, JobState},
};

use self::script::Script;
pub use self::{
    effect::Effect,
    offer::{Offer, Question, Reason},
};
use crate::{
    CameraDeed, CartographerDeed, Channel, FileWork, LightColor, LightsDeed, MachineDeed, MeshDeed,
    Phase, Preset, Printer, QueueWork, ReceiverDeed, SettingsDeed, SettingsReason, SetupWork,
    SpoolDeed, TimelapseDeed, UpdateDeed, UserDeed, Warmth, file_check::AskedCheck, format,
    mesh::ByHandDeed, printer::file_name,
};

const MILLIMETRES_A_MINUTE: f64 = 60.0;
const FULL_FAN: f64 = 255.0;
const PERCENT: f64 = 100.0;
const RELATIVE_AXES: &str = "G91";
const RELATIVE_EXTRUDER: &str = "M83";

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    EmergencyStop,
    SetTemperature {
        object: String,
        celsius: f64,
    },
    Home(Homing),
    Jog {
        axis: Axis,
        millimetres: f64,
        speed: f64,
    },
    Extrude {
        millimetres: f64,
        speed: f64,
    },
    Retract {
        millimetres: f64,
        speed: f64,
    },
    SetFan {
        object: String,
        speed: f64,
    },
    SetPin {
        object: String,
        value: f64,
    },
    SetLight {
        object: String,
        led: Option<usize>,
        color: LightColor,
    },
    SwitchFilamentSensor {
        object: String,
        is_on: bool,
    },
    SetSpeed(f64),
    SetFlow(f64),
    SetZOffset(f64),
    AdjustZOffset(f64),
    KeepZOffset,
    SaveConfig,
    RunMacro {
        name: String,
        arguments: Vec<MacroArgument>,
    },
    Pause,
    Resume,
    Cancel,
    Start {
        file: String,
    },
    ExcludeObject {
        name: String,
    },
    DeletePrint {
        id: String,
        name: String,
    },
    Files(FileWork),
    Queue(QueueWork),
    Mesh(MeshDeed),
    ByHand(ByHandDeed),
    Cartographer(CartographerDeed),
    SetUp(SetupWork),
    Machine(MachineDeed),
    Timelapse(TimelapseDeed),
    Camera(CameraDeed),
    Spool(SpoolDeed),
    Lights(LightsDeed),
    Receiver(ReceiverDeed),
    Users(UserDeed),
    RestartKlipper,
    RestartFirmware,
    CallOffPower,
    Heat(Preset),
    Settings(SettingsDeed),
    Update(UpdateDeed),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Homing {
    All,
    One(Axis),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroArgument {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Order {
    EmergencyStop,
    Gcode(String),
    Move { script: String, put_back: String },
    Pause,
    Resume,
    Cancel,
    Start { file: String },
    DeletePrint { id: String },
    SaveConfig(SaveConfig),
    Files(FileWork),
    Queue(QueueWork),
    SetUp(SetupWork),
    Machine(MachineDeed),
    Timelapse(TimelapseDeed),
    Camera(CameraDeed),
    Spool(SpoolDeed),
    Lights(LightsDeed),
    Receiver(ReceiverDeed),
    Users(UserDeed),
    RestartKlipper,
    RestartFirmware,
    CallOffPower,
    Settings(SettingsDeed),
    Update(UpdateDeed),
}

impl Axis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub fn is_homed(self, printer: &Printer) -> bool {
        printer
            .toolhead()
            .homed_axes
            .contains(self.letter().to_ascii_lowercase())
    }

    pub fn position(self, printer: &Printer) -> String {
        if self.is_homed(printer) {
            format::position(printer.gcode_move().gcode_position[self.index()])
        } else {
            format::UNKNOWN.to_owned()
        }
    }

    pub(crate) fn travel(self, printer: &Printer) -> Option<f64> {
        let toolhead = printer.toolhead();
        let travel = toolhead.axis_maximum[self.index()] - toolhead.axis_minimum[self.index()];

        (travel > 0.0).then_some(travel)
    }

    fn letter(self) -> char {
        match self {
            Self::X => 'X',
            Self::Y => 'Y',
            Self::Z => 'Z',
        }
    }

    fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }
}

impl fmt::Display for Axis {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.letter())
    }
}

impl Action {
    pub fn label(&self) -> String {
        match self {
            Self::EmergencyStop => "Emergency stop".to_owned(),
            Self::SetTemperature { .. } => "Set temperature".to_owned(),
            Self::Home(Homing::All) => "Home all".to_owned(),
            Self::Home(Homing::One(axis)) => format!("Home {axis}"),
            Self::Jog { axis, .. } => format!("Move {axis}"),
            Self::Extrude { .. } => "Extrude".to_owned(),
            Self::Retract { .. } => "Retract".to_owned(),
            Self::SetFan { .. } => "Set fan".to_owned(),
            Self::SetPin { .. } => "Set pin".to_owned(),
            Self::SetLight { .. } => "Set light".to_owned(),
            Self::SwitchFilamentSensor { .. } => "Switch filament sensor".to_owned(),
            Self::SetSpeed(_) => "Set speed".to_owned(),
            Self::SetFlow(_) => "Set flow".to_owned(),
            Self::SetZOffset(_) => "Set Z offset".to_owned(),
            Self::AdjustZOffset(_) => "Adjust Z offset".to_owned(),
            Self::KeepZOffset => "Keep Z offset".to_owned(),
            Self::SaveConfig => "Save configuration".to_owned(),
            Self::RunMacro { name, .. } => name.clone(),
            Self::Pause => "Pause".to_owned(),
            Self::Resume => "Resume".to_owned(),
            Self::Cancel => "Cancel print".to_owned(),
            Self::Start { .. } => "Print".to_owned(),
            Self::ExcludeObject { .. } => "Leave out".to_owned(),
            Self::DeletePrint { .. } => "Delete entry".to_owned(),
            Self::Files(work) => work.label().to_owned(),
            Self::Queue(work) => work.label().to_owned(),
            Self::Mesh(deed) => deed.label().to_owned(),
            Self::ByHand(deed) => deed.label(),
            Self::Cartographer(deed) => deed.label().to_owned(),
            Self::SetUp(_) => SetupWork::LABEL.to_owned(),
            Self::Machine(deed) => deed.label(),
            Self::Timelapse(deed) => deed.label().to_owned(),
            Self::Camera(deed) => deed.label().to_owned(),
            Self::Users(deed) => deed.label().to_owned(),
            Self::Spool(deed) => deed.label().to_owned(),
            Self::Lights(deed) => deed.label(),
            Self::Receiver(deed) => deed.label().to_owned(),
            Self::RestartKlipper => "Restart Klipper".to_owned(),
            Self::RestartFirmware => "Restart firmware".to_owned(),
            Self::CallOffPower => "Call it off".to_owned(),
            Self::Heat(preset) => preset.name.clone(),
            Self::Settings(deed) => deed.label(),
            Self::Update(deed) => deed.label(),
        }
    }

    pub fn adds_up(&self) -> bool {
        matches!(
            self,
            Self::Jog { .. } | Self::Extrude { .. } | Self::Retract { .. } | Self::AdjustZOffset(_)
        ) || matches!(self, Self::ByHand(deed) if deed.adds_up())
    }

    pub(crate) fn offer(&self, phase: Phase, printer: &Printer) -> Offer {
        let order = self
            .may_be_sent(phase, printer)
            .and_then(|()| self.order(printer));

        match (order, self.question(printer)) {
            (Err(reason), _) => Offer::Refused(reason),
            (Ok(_), Some(question)) => Offer::Ask(question),
            (Ok(_), None) => Offer::Ready,
        }
    }

    pub(crate) fn order(&self, printer: &Printer) -> Result<Order, Reason> {
        Ok(match self {
            Self::EmergencyStop => Order::EmergencyStop,
            Self::Pause => Order::Pause,
            Self::Resume => Order::Resume,
            Self::Cancel => Order::Cancel,
            Self::RestartKlipper => Order::RestartKlipper,
            Self::RestartFirmware => Order::RestartFirmware,
            Self::CallOffPower => Order::CallOffPower,
            Self::SaveConfig => Order::SaveConfig(SaveConfig::default()),
            Self::KeepZOffset => Order::SaveConfig(keep_z_offset(printer)?),

            Self::DeletePrint { id, .. } => Order::DeletePrint { id: id.clone() },
            Self::Files(work) => Order::Files(work.clone()),
            Self::Queue(work) => Order::Queue(work.clone()),
            Self::Timelapse(deed) => Order::Timelapse(deed.clone()),
            Self::Camera(deed) => Order::Camera(deed.clone()),
            Self::Users(deed) => Order::Users(deed.clone()),
            Self::Spool(deed) => Order::Spool(deed.clone()),
            Self::Lights(deed) => Order::Lights(deed.clone()),
            Self::Receiver(deed) => Order::Receiver(deed.clone()),
            Self::Mesh(deed) => Order::Gcode(deed.script(printer)?),
            Self::ByHand(deed) => Order::Gcode(deed.script()?),
            Self::Cartographer(deed) => Order::Gcode(deed.script(printer)?),
            Self::SetUp(work) => Order::SetUp(work.clone()),
            Self::Machine(deed) => Order::Machine(deed.clone()),
            Self::Heat(preset) => Order::Gcode(heat(printer, preset)?),
            Self::Settings(deed) => Order::Settings(deed.clone()),
            Self::Update(deed) => Order::Update(deed.clone()),

            Self::Start { file } => Order::Start {
                file: script::checked_file(file)?,
            },

            Self::SetTemperature { object, celsius } => {
                Order::Gcode(set_temperature(printer, object, *celsius)?)
            }

            Self::Home(homing) => Order::Gcode(match homing {
                Homing::All => "G28".to_owned(),
                Homing::One(axis) => format!("G28 {axis}"),
            }),

            Self::Jog {
                axis,
                millimetres,
                speed,
            } => {
                within_reach(printer, *axis, *millimetres)?;
                relative_move(RELATIVE_AXES, axis.letter(), *millimetres, *speed)?
            }

            Self::Extrude { millimetres, speed } => {
                fits_the_extruder(printer, *millimetres)?;
                relative_move(RELATIVE_EXTRUDER, 'E', *millimetres, *speed)?
            }

            Self::Retract { millimetres, speed } => {
                fits_the_extruder(printer, *millimetres)?;
                relative_move(RELATIVE_EXTRUDER, 'E', -millimetres, *speed)?
            }

            Self::SetFan { object, speed } => Order::Gcode(set_fan(printer, object, *speed)?),
            Self::SetPin { object, value } => Order::Gcode(set_pin(printer, object, *value)?),

            Self::SetLight { object, led, color } => {
                Order::Gcode(set_light(printer, object, *led, *color)?)
            }

            Self::SwitchFilamentSensor { object, is_on } => {
                Order::Gcode(switch_filament_sensor(printer, object, *is_on)?)
            }

            Self::SetSpeed(factor) => percentage("M220", *factor)?,
            Self::SetFlow(factor) => percentage("M221", *factor)?,
            Self::SetZOffset(millimetres) => z_offset(printer, "Z", *millimetres)?,
            Self::AdjustZOffset(millimetres) => z_offset(printer, "Z_ADJUST", *millimetres)?,

            Self::RunMacro { name, arguments } => {
                let known = printer
                    .find_macro(name)
                    .ok_or_else(|| Reason::NotFound(name.clone()))?;
                let arguments = arguments
                    .iter()
                    .map(|argument| (argument.name.as_str(), argument.value.as_str()));

                Order::Gcode(script::macro_call(&known.name, arguments)?)
            }

            Self::ExcludeObject { name } => Order::Gcode(
                Script::command("EXCLUDE_OBJECT")
                    .name("NAME", name)?
                    .finish(),
            ),
        })
    }

    fn may_be_sent(&self, phase: Phase, printer: &Printer) -> Result<(), Reason> {
        if phase == Phase::Offline {
            return Err(Reason::NotConnected);
        }

        if *self == Self::EmergencyStop {
            return Ok(());
        }

        server_listens(phase)?;

        if matches!(
            self,
            Self::DeletePrint { .. }
                | Self::Files(_)
                | Self::Queue(_)
                | Self::SetUp(_)
                | Self::Machine(_)
                | Self::Timelapse(_)
                | Self::Camera(_)
                | Self::Users(_)
                | Self::Spool(_)
                | Self::Lights(_)
                | Self::Receiver(_)
                | Self::Settings(_)
                | Self::Update(_)
        ) {
            return Ok(());
        }

        if *self == Self::CallOffPower {
            return if printer.waits_for_power() {
                Ok(())
            } else {
                Err(Reason::NoPowerWaits)
            };
        }

        let may_restart = matches!(self, Self::RestartKlipper | Self::RestartFirmware);

        if may_restart
            && matches!(
                printer.klippy().state,
                KlippyState::Shutdown | KlippyState::Error
            )
        {
            return Ok(());
        }

        klipper_answers(phase, printer)?;
        self.fits_the_job(printer)
    }

    fn fits_the_job(&self, printer: &Printer) -> Result<(), Reason> {
        let state = printer.job().state;
        let is_active = state.is_active() || printer.is_paused();
        let refuse_if = |is_so: bool, reason: Reason| if is_so { Err(reason) } else { Ok(()) };
        let needs = |section: &'static str| {
            refuse_if(!printer.has(section), Reason::NotInConfiguration(section))
        };

        match self {
            Self::RestartKlipper | Self::RestartFirmware | Self::SaveConfig | Self::KeepZOffset => {
                refuse_if(is_active, Reason::Printing)
            }

            Self::Start { .. } => {
                needs(objects::VIRTUAL_SDCARD)?;
                refuse_if(is_active, Reason::Printing)
            }

            Self::Home(homing) => {
                let lowers_the_nozzle = matches!(homing, Homing::All | Homing::One(Axis::Z));

                refuse_if(state == JobState::Printing, Reason::Printing)?;
                refuse_if(is_active && lowers_the_nozzle, Reason::PrintInTheWay)
            }

            Self::Jog {
                axis, millimetres, ..
            } => {
                let lowers_the_nozzle = *axis == Axis::Z && *millimetres < 0.0;

                refuse_if(state == JobState::Printing, Reason::Printing)?;
                refuse_if(is_active && lowers_the_nozzle, Reason::PrintInTheWay)
            }

            Self::Extrude { .. } | Self::Retract { .. } => {
                refuse_if(state == JobState::Printing, Reason::Printing)
            }

            Self::Pause => {
                needs(objects::PAUSE_RESUME)?;
                refuse_if(printer.is_paused(), Reason::AlreadyPaused)?;
                refuse_if(state != JobState::Printing, Reason::NothingPrinting)
            }

            Self::Resume => {
                needs(objects::PAUSE_RESUME)?;
                refuse_if(!is_active, Reason::NothingPrinting)?;
                refuse_if(!printer.is_paused(), Reason::NotPaused)
            }

            Self::Cancel => {
                needs(objects::PAUSE_RESUME)?;
                refuse_if(!is_active, Reason::NothingPrinting)
            }

            Self::ExcludeObject { name } => {
                needs(objects::EXCLUDE_OBJECT)?;
                refuse_if(!is_active, Reason::NothingPrinting)?;

                let part = printer
                    .printed_objects()
                    .iter()
                    .find(|part| part.name == *name)
                    .ok_or_else(|| Reason::NotFound(name.clone()))?;

                refuse_if(part.is_excluded, Reason::AlreadyExcluded)
            }

            Self::Mesh(deed) => {
                needs(objects::BED_MESH)?;
                deed.reason_during_a_print(printer.is_paused())
                    .filter(|_| is_active)
                    .map_or(Ok(()), Err)
            }

            Self::ByHand(_) => refuse_if(!printer.manual_probe().is_active, Reason::NoManualProbe),

            Self::Cartographer(_)
            | Self::EmergencyStop
            | Self::CallOffPower
            | Self::DeletePrint { .. }
            | Self::Files(_)
            | Self::Queue(_)
            | Self::SetUp(_)
            | Self::Machine(_)
            | Self::Timelapse(_)
            | Self::Camera(_)
            | Self::Users(_)
            | Self::Spool(_)
            | Self::Lights(_)
            | Self::Receiver(_)
            | Self::Heat(_)
            | Self::Settings(_)
            | Self::Update(_)
            | Self::SetTemperature { .. }
            | Self::SetFan { .. }
            | Self::SetPin { .. }
            | Self::SetLight { .. }
            | Self::SwitchFilamentSensor { .. }
            | Self::SetSpeed(_)
            | Self::SetFlow(_)
            | Self::SetZOffset(_)
            | Self::AdjustZOffset(_)
            | Self::RunMacro { .. } => Ok(()),
        }
    }

    fn question(&self, printer: &Printer) -> Option<Question> {
        if let Self::Mesh(deed) = self {
            return deed.question(printer);
        }

        if let Self::Cartographer(deed) = self {
            return deed.question(printer);
        }

        if let Self::Heat(preset) = self {
            return preset.question(printer);
        }

        let (title, consequence, yes, no) = match self {
            Self::Cancel => (
                format!("Cancel {}?", printed(printer)),
                "The print ends here and cannot be taken up again.",
                "Cancel print",
                "Keep printing",
            ),

            Self::Start { file } => (
                format!("Print {}?", file_name(file)),
                "The printer starts right away. The bed has to be clear.",
                "Print",
                "Back",
            ),

            Self::ExcludeObject { name } => (
                format!("Leave out {name}?"),
                "The rest of it is not printed. This cannot be undone.",
                "Leave out",
                "Keep it",
            ),

            Self::DeletePrint { name, .. } => (
                format!("Delete the entry of {name}?"),
                "This print is gone from the history for good. Its file stays.",
                "Delete entry",
                "Keep it",
            ),

            Self::RestartKlipper => (
                "Restart Klipper?".to_owned(),
                "Heaters and motors go off, and the printer has to be homed again.",
                "Restart",
                "Back",
            ),

            Self::RestartFirmware => (
                "Restart Klipper and its boards?".to_owned(),
                "Heaters and motors go off, and the printer has to be homed again.",
                "Restart",
                "Back",
            ),

            Self::SaveConfig => (
                "Save the configuration?".to_owned(),
                "Klipper restarts to take it up. Heaters and motors go off, and the printer has to be \
                 homed again.",
                "Save",
                "Back",
            ),

            Self::KeepZOffset => (
                format!("Keep the Z offset of {}?", printer.shown_z_offset()),
                "It becomes part of Klipper's configuration, so it reads 0 from then on. Klipper \
                 restarts for that: heaters and motors go off, and the printer has to be homed again.",
                "Keep",
                "Back",
            ),

            _ => return None,
        };

        let check = self.asked_check(printer);

        Some(Question {
            title,
            consequence: check.map_or_else(
                || consequence.to_owned(),
                |check| format!("{consequence}\n\n{}", check.words()),
            ),
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: check.is_some_and(AskedCheck::is_awaited),
        })
    }

    fn asked_check<'a>(&self, printer: &'a Printer) -> Option<&'a AskedCheck> {
        match self {
            Self::Start { file } => printer.asked_check().filter(|check| check.is_about(file)),
            _ => None,
        }
    }
}

pub(crate) fn server_listens(phase: Phase) -> Result<(), Reason> {
    match phase {
        Phase::Offline => Err(Reason::NotConnected),
        Phase::Refused => Err(Reason::RefusedByServer),
        Phase::Opening => Err(Reason::StillReading),
        Phase::Waiting | Phase::Live => Ok(()),
    }
}

pub(crate) fn klipper_answers(phase: Phase, printer: &Printer) -> Result<(), Reason> {
    match printer.klippy().state {
        KlippyState::Disconnected => Err(Reason::KlipperNotRunning),
        KlippyState::Startup => Err(Reason::KlipperStarting),
        KlippyState::Shutdown => Err(Reason::KlipperShutDown),
        KlippyState::Error => Err(Reason::KlipperInError),
        KlippyState::Ready if phase != Phase::Live => Err(Reason::StillReading),
        KlippyState::Ready => Ok(()),
    }
}

pub(crate) fn fitting_argument(macro_name: &str, key: &str, value: &str) -> Result<(), Reason> {
    script::macro_call(macro_name, std::iter::once((key, value))).map(|_| ())
}

fn printed(printer: &Printer) -> &str {
    match printer.job().name() {
        "" => "the print",
        name => name,
    }
}

fn heat(printer: &Printer, preset: &Preset) -> Result<String, Reason> {
    if preset.targets.is_empty() {
        return Err(SettingsReason::NoHeater.into());
    }

    let lines: Vec<_> = preset
        .targets
        .iter()
        .map(|(object, celsius)| set_temperature(printer, object, *celsius))
        .collect::<Result<_, _>>()?;

    Ok(lines.join("\n"))
}

fn set_temperature(printer: &Printer, object: &str, celsius: f64) -> Result<String, Reason> {
    let not_found = || Reason::NotFound(object.to_owned());
    let short_name = object.split_whitespace().last().ok_or_else(not_found)?;

    let (script, lowest, highest) = if let Some(heater) = printer.heater(object) {
        let script = Script::command("SET_HEATER_TEMPERATURE").name("HEATER", short_name)?;

        (script, heater.lowest, heater.highest)
    } else {
        let sensor = printer.sensor(object).ok_or_else(not_found)?;

        if !sensor.has_target() {
            return Err(Reason::NotSettable);
        }

        let script =
            Script::command("SET_TEMPERATURE_FAN_TARGET").name("TEMPERATURE_FAN", short_name)?;

        (script, sensor.lowest, sensor.highest)
    };

    let script = script.number("TARGET", celsius)?;
    let lowest = lowest.unwrap_or_default();
    let is_off = celsius == 0.0;
    let degrees = printer.units().degrees;

    if !is_off && celsius < lowest {
        return Err(Reason::TooLow {
            lowest: Warmth::at_least(lowest, degrees),
        });
    }

    match highest {
        Some(highest) if celsius > highest => Err(Reason::TooHot {
            highest: Warmth::at_most(highest, degrees),
        }),
        _ => Ok(script.finish()),
    }
}

fn set_fan(printer: &Printer, object: &str, speed: f64) -> Result<String, Reason> {
    let fan = printer
        .fan(object)
        .ok_or_else(|| Reason::NotFound(object.to_owned()))?;

    if !fan.is_settable() {
        return Err(Reason::NotSettable);
    }

    a_fraction(speed)?;

    if fan.is_part_fan() {
        return Ok(Script::command("M106")
            .letter('S', speed * FULL_FAN)?
            .finish());
    }

    let short_name = object.split_whitespace().last().unwrap_or(object);

    Ok(Script::command("SET_FAN_SPEED")
        .name("FAN", short_name)?
        .number("SPEED", speed)?
        .finish())
}

fn set_pin(printer: &Printer, object: &str, value: f64) -> Result<String, Reason> {
    let not_found = || Reason::NotFound(object.to_owned());
    let pin = printer.pin(object).ok_or_else(not_found)?;
    let short_name = object.split_whitespace().nth(1).ok_or_else(not_found)?;

    if !pin.is_settable {
        return Err(Reason::NotSettable);
    }

    if value.is_nan() {
        return Err(Reason::NotANumber);
    }

    if !pin.is_pwm && ![0.0, 1.0].contains(&value) {
        return Err(Reason::NotOnOrOff);
    }

    if !(0.0..=pin.scale).contains(&value) {
        return Err(Reason::NotOnTheScale { highest: pin.scale });
    }

    Ok(Script::command("SET_PIN")
        .name("PIN", short_name)?
        .number("VALUE", value)?
        .finish())
}

fn set_light(
    printer: &Printer,
    object: &str,
    led: Option<usize>,
    color: LightColor,
) -> Result<String, Reason> {
    let not_found = || Reason::NotFound(object.to_owned());
    let light = printer.light(object).ok_or_else(not_found)?;
    let short_name = object.split_whitespace().last().ok_or_else(not_found)?;
    let channels = match led {
        None => light.channels(),

        Some(led) => {
            let count = light.leds.len();
            let led = light.leds.get(led).ok_or(Reason::NoSuchLed { count })?;

            led.channels
        }
    };

    let mut script = Script::command("SET_LED").name("LED", short_name)?;

    for channel in Channel::ALL {
        let brightness = color.of(channel);

        a_fraction(brightness)?;

        if channels.has(channel) {
            script = script.number(channel.parameter(), brightness)?;
        } else if brightness > 0.0 {
            return Err(Reason::LacksChannel(channel));
        }
    }

    if let Some(led) = led {
        script = script.whole("INDEX", led + 1);
    }

    Ok(script.whole("SYNC", 0).finish())
}

fn switch_filament_sensor(printer: &Printer, object: &str, is_on: bool) -> Result<String, Reason> {
    let not_found = || Reason::NotFound(object.to_owned());
    let is_known = printer
        .filament_sensors()
        .iter()
        .any(|sensor| sensor.object == object);

    let short_name = object
        .split_whitespace()
        .last()
        .filter(|_| is_known)
        .ok_or_else(not_found)?;

    Ok(Script::command("SET_FILAMENT_SENSOR")
        .name("SENSOR", short_name)?
        .whole("ENABLE", usize::from(is_on))
        .finish())
}

fn percentage(command: &'static str, factor: f64) -> Result<Order, Reason> {
    let script = Script::command(command).letter('S', factor * PERCENT)?;

    above_zero(factor)?;

    Ok(Order::Gcode(script.finish()))
}

fn z_offset(printer: &Printer, key: &str, millimetres: f64) -> Result<Order, Reason> {
    let script = Script::command("SET_GCODE_OFFSET").number(key, millimetres)?;
    let script = if Axis::Z.is_homed(printer) {
        script.number("MOVE", 1.0)?
    } else {
        script
    };

    Ok(Order::Gcode(script.finish()))
}

fn keep_z_offset(printer: &Printer) -> Result<SaveConfig, Reason> {
    let reference = printer
        .z_reference()
        .ok_or(Reason::NowhereToKeepTheOffset)?;

    if !printer.has_an_offset_to_keep() {
        return Err(Reason::NoOffsetToKeep);
    }

    Ok(SaveConfig {
        z_offset: Some(reference),
    })
}

fn relative_move(
    mode: &'static str,
    letter: char,
    millimetres: f64,
    speed: f64,
) -> Result<Order, Reason> {
    let script = Script::command("G1")
        .letter(letter, millimetres)?
        .letter('F', speed * MILLIMETRES_A_MINUTE)?;

    above_zero(speed)?;

    Ok(Order::Move {
        script: script.after(mode),
        put_back: script::put_back(),
    })
}

fn within_reach(printer: &Printer, axis: Axis, millimetres: f64) -> Result<(), Reason> {
    if !millimetres.is_finite() {
        return Err(Reason::NotANumber);
    }

    if !axis.is_homed(printer) {
        return Err(Reason::NotHomed(axis));
    }

    let toolhead = printer.toolhead();
    let from = toolhead.axis_minimum[axis.index()];
    let to = toolhead.axis_maximum[axis.index()];
    let destination = toolhead.position[axis.index()] + millimetres;

    if destination < from || destination > to {
        return Err(Reason::TooFar { axis, from, to });
    }

    Ok(())
}

fn fits_the_extruder(printer: &Printer, millimetres: f64) -> Result<(), Reason> {
    let limits = printer
        .active_extruder()
        .and_then(|heater| heater.extruder)
        .ok_or(Reason::NoExtruder)?;

    if !millimetres.is_finite() {
        return Err(Reason::NotANumber);
    }

    above_zero(millimetres)?;

    if !limits.can_extrude {
        return Err(Reason::TooCold {
            coldest: limits
                .coldest
                .map(|coldest| Warmth::at_least(coldest, printer.units().degrees)),
        });
    }

    match limits.longest {
        Some(longest) if millimetres > longest => Err(Reason::TooLong { longest }),
        _ => Ok(()),
    }
}

fn a_fraction(value: f64) -> Result<(), Reason> {
    if value.is_nan() {
        Err(Reason::NotANumber)
    } else if (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(Reason::NotAFraction)
    }
}

fn above_zero(value: f64) -> Result<(), Reason> {
    if value > 0.0 {
        Ok(())
    } else {
        Err(Reason::NotAboveZero)
    }
}

#[cfg(test)]
mod tests;
