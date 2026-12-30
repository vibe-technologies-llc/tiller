mod carried;
mod extras;
mod files;
mod lights;
mod machine;
mod mesh;
mod queue;
mod receivers;
mod spools;

use std::sync::Arc;

use tiller_client::{Action, Axis, Channel, Degrees, Homing, LightColor, MacroArgument, Session};

pub(crate) use self::files::file_path;
pub use self::{
    carried::CarriedDeed,
    extras::{PrinterCameraDeed, PrinterSettingsDeed, PrinterTarget, PrinterTimelapseDeed},
    files::PrinterFileWork,
    lights::{PrinterLightsEdit, PrinterLightsKey, PrinterLightsSubject, PrinterTint},
    machine::{PrinterMachineDeed, PrinterUpdateDeed},
    mesh::{PrinterMeshDeed, PrinterProbeWay},
    queue::PrinterQueueWork,
    receivers::PrinterReceiverDeed,
    spools::PrinterSpoolDeed,
};
use crate::MobileError;

const PERCENT: f64 = 100.0;

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterAction {
    HeldBack {
        label: String,
        words: String,
    },
    EmergencyStop,
    Tune {
        control: PrinterControl,
        value: f64,
    },
    AdjustZOffset {
        millimetres: f64,
    },
    HomeAll,
    Home {
        axis: PrinterAxis,
    },
    Jog {
        axis: PrinterAxis,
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
    SetLight {
        id: String,
        led: Option<u32>,
        color: PrinterColor,
    },
    SwitchFilamentSensor {
        id: String,
        is_on: bool,
    },
    RunMacro {
        name: String,
        arguments: Vec<PrinterArgument>,
    },
    Pause,
    Resume,
    Cancel,
    Start {
        file: String,
    },
    LeaveOut {
        part: String,
    },
    DeletePrint {
        id: String,
        name: String,
    },
    KeepZOffset,
    SaveConfig,
    CallOffPower,
    RestartKlipper,
    RestartFirmware,
    Files {
        work: PrinterFileWork,
    },
    Queue {
        work: PrinterQueueWork,
    },
    Mesh {
        deed: PrinterMeshDeed,
    },
    ByHand {
        deed: Arc<CarriedDeed>,
    },
    Cartographer {
        deed: Arc<CarriedDeed>,
    },
    SetUp {
        label: String,
    },
    Machine {
        deed: PrinterMachineDeed,
    },
    Timelapse {
        deed: PrinterTimelapseDeed,
    },
    Camera {
        deed: PrinterCameraDeed,
    },
    Users {
        deed: Arc<CarriedDeed>,
    },
    Spool {
        deed: PrinterSpoolDeed,
    },
    Lights {
        deed: Arc<CarriedDeed>,
    },
    Receiver {
        deed: PrinterReceiverDeed,
    },
    Heat {
        name: String,
        targets: Vec<PrinterTarget>,
    },
    Settings {
        deed: PrinterSettingsDeed,
    },
    Update {
        deed: PrinterUpdateDeed,
    },
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterControl {
    Target { id: String, degrees: PrinterDegrees },
    Fan { id: String },
    Pin { id: String },
    Speed,
    Flow,
    ZOffset,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterDegrees {
    Celsius,
    Fahrenheit,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterAxis {
    X,
    Y,
    Z,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PrinterArgument {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PrinterColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub white: f64,
}

impl PrinterAction {
    fn numbers(&self) -> Vec<f64> {
        match self {
            Self::Tune { value, .. }
            | Self::Camera {
                deed: PrinterCameraDeed::SetNumber { value, .. },
            }
            | Self::Timelapse {
                deed: PrinterTimelapseDeed::SetNumber { value, .. },
            } => vec![*value],
            Self::AdjustZOffset { millimetres } => vec![*millimetres],

            Self::Jog {
                millimetres, speed, ..
            }
            | Self::Extrude { millimetres, speed }
            | Self::Retract { millimetres, speed } => vec![*millimetres, *speed],

            Self::SetLight { color, .. } => {
                vec![color.red, color.green, color.blue, color.white]
            }

            Self::Heat { targets, .. } => targets.iter().map(|target| target.celsius).collect(),

            Self::HeldBack { .. }
            | Self::EmergencyStop
            | Self::HomeAll
            | Self::Home { .. }
            | Self::SwitchFilamentSensor { .. }
            | Self::RunMacro { .. }
            | Self::Pause
            | Self::Resume
            | Self::Cancel
            | Self::Start { .. }
            | Self::LeaveOut { .. }
            | Self::DeletePrint { .. }
            | Self::KeepZOffset
            | Self::SaveConfig
            | Self::CallOffPower
            | Self::RestartKlipper
            | Self::RestartFirmware
            | Self::Files { .. }
            | Self::Queue { .. }
            | Self::Mesh { .. }
            | Self::SetUp { .. }
            | Self::Machine { .. }
            | Self::Timelapse { .. }
            | Self::Camera { .. }
            | Self::Users { .. }
            | Self::ByHand { .. }
            | Self::Cartographer { .. }
            | Self::Spool { .. }
            | Self::Lights { .. }
            | Self::Receiver { .. }
            | Self::Settings { .. }
            | Self::Update { .. } => Vec::new(),
        }
    }

    pub(crate) fn tuned(&self) -> Option<(PrinterControl, f64)> {
        match self {
            Self::Tune {
                control: PrinterControl::Target { id, degrees },
                value,
            } => Some((
                PrinterControl::target(id),
                Degrees::from(*degrees).celsius_of_a_target(*value),
            )),

            Self::Tune { control, value } => Some((control.clone(), *value)),
            _ => None,
        }
    }
}

impl PrinterControl {
    pub(crate) fn target(id: &str) -> Self {
        Self::Target {
            id: id.to_owned(),
            degrees: PrinterDegrees::Celsius,
        }
    }

    pub(crate) fn turned_to(&self, value: f64) -> Action {
        match self {
            Self::Target { id, degrees } => Action::SetTemperature {
                object: id.clone(),
                celsius: Degrees::from(*degrees).celsius_of_a_target(value),
            },

            Self::Fan { id } => Action::SetFan {
                object: id.clone(),
                speed: value / PERCENT,
            },

            Self::Pin { id } => Action::SetPin {
                object: id.clone(),
                value,
            },

            Self::Speed => Action::SetSpeed(value / PERCENT),
            Self::Flow => Action::SetFlow(value / PERCENT),
            Self::ZOffset => Action::SetZOffset(value),
        }
    }

    fn to(self, value: f64) -> PrinterAction {
        PrinterAction::Tune {
            control: self,
            value,
        }
    }
}

impl PrinterAction {
    pub(crate) fn into_action(self, session: &Session) -> Result<Action, MobileError> {
        if !self.numbers().into_iter().all(f64::is_finite) {
            return Err(MobileError::NotANumber);
        }

        Ok(match self {
            Self::HeldBack { words, .. } => return Err(MobileError::HeldBack { words }),
            Self::EmergencyStop => Action::EmergencyStop,
            Self::Tune { control, value } => control.turned_to(value),
            Self::AdjustZOffset { millimetres } => Action::AdjustZOffset(millimetres),
            Self::HomeAll => Action::Home(Homing::All),
            Self::Home { axis } => Action::Home(Homing::One(axis.into())),

            Self::Jog {
                axis,
                millimetres,
                speed,
            } => Action::Jog {
                axis: axis.into(),
                millimetres,
                speed,
            },

            Self::Extrude { millimetres, speed } => Action::Extrude { millimetres, speed },
            Self::Retract { millimetres, speed } => Action::Retract { millimetres, speed },

            Self::SetLight { id, led, color } => Action::SetLight {
                object: id,
                led: led.map(|led| usize::try_from(led).unwrap_or(usize::MAX)),
                color: color.into(),
            },

            Self::SwitchFilamentSensor { id, is_on } => {
                Action::SwitchFilamentSensor { object: id, is_on }
            }

            Self::RunMacro { name, arguments } => Action::RunMacro {
                name,
                arguments: arguments.into_iter().map(Into::into).collect(),
            },

            Self::Pause => Action::Pause,
            Self::Resume => Action::Resume,
            Self::Cancel => Action::Cancel,
            Self::Start { file } => Action::Start { file },
            Self::LeaveOut { part } => Action::ExcludeObject { name: part },
            Self::DeletePrint { id, name } => Action::DeletePrint { id, name },
            Self::KeepZOffset => Action::KeepZOffset,
            Self::SaveConfig => Action::SaveConfig,
            Self::CallOffPower => Action::CallOffPower,
            Self::RestartKlipper => Action::RestartKlipper,
            Self::RestartFirmware => Action::RestartFirmware,
            Self::Files { work } => return work.action(session),
            Self::Queue { work } => Action::Queue(work.into()),
            Self::Mesh { deed } => Action::Mesh(deed.into()),
            Self::SetUp { label } => return Err(MobileError::SetupNotBuilt { label }),
            Self::Machine { deed } => Action::Machine(deed.into()),
            Self::Timelapse { deed } => return deed.action(session),
            Self::Camera { deed } => return deed.action(session),
            Self::Spool { deed } => Action::Spool(deed.into()),
            Self::Receiver { deed } => deed.action(),
            Self::Users { deed }
            | Self::Lights { deed }
            | Self::ByHand { deed }
            | Self::Cartographer { deed } => deed.action(),
            Self::Heat { name, targets } => extras::heat(&name, &targets),
            Self::Settings { deed } => deed.action(),
            Self::Update { deed } => Action::Update(deed.into()),
        })
    }
}

impl From<Action> for PrinterAction {
    fn from(action: Action) -> Self {
        match action {
            Action::EmergencyStop => Self::EmergencyStop,

            Action::SetTemperature { object, celsius } => {
                PrinterControl::target(&object).to(celsius)
            }

            Action::SetFan { object, speed } => {
                PrinterControl::Fan { id: object }.to(speed * PERCENT)
            }

            Action::SetPin { object, value } => PrinterControl::Pin { id: object }.to(value),
            Action::SetSpeed(factor) => PrinterControl::Speed.to(factor * PERCENT),
            Action::SetFlow(factor) => PrinterControl::Flow.to(factor * PERCENT),
            Action::SetZOffset(millimetres) => PrinterControl::ZOffset.to(millimetres),
            Action::AdjustZOffset(millimetres) => Self::AdjustZOffset { millimetres },
            Action::Home(Homing::All) => Self::HomeAll,
            Action::Home(Homing::One(axis)) => Self::Home { axis: axis.into() },

            Action::Jog {
                axis,
                millimetres,
                speed,
            } => Self::Jog {
                axis: axis.into(),
                millimetres,
                speed,
            },

            Action::Extrude { millimetres, speed } => Self::Extrude { millimetres, speed },
            Action::Retract { millimetres, speed } => Self::Retract { millimetres, speed },

            Action::SetLight { object, led, color } => Self::SetLight {
                id: object,
                led: led.map(|led| u32::try_from(led).unwrap_or(u32::MAX)),
                color: color.into(),
            },

            Action::SwitchFilamentSensor { object, is_on } => {
                Self::SwitchFilamentSensor { id: object, is_on }
            }

            Action::RunMacro { name, arguments } => Self::RunMacro {
                name,
                arguments: arguments.into_iter().map(Into::into).collect(),
            },

            Action::Pause => Self::Pause,
            Action::Resume => Self::Resume,
            Action::Cancel => Self::Cancel,
            Action::Start { file } => Self::Start { file },
            Action::ExcludeObject { name } => Self::LeaveOut { part: name },
            Action::DeletePrint { id, name } => Self::DeletePrint { id, name },
            Action::KeepZOffset => Self::KeepZOffset,
            Action::SaveConfig => Self::SaveConfig,
            Action::CallOffPower => Self::CallOffPower,
            Action::RestartKlipper => Self::RestartKlipper,
            Action::RestartFirmware => Self::RestartFirmware,
            Action::Files(work) => Self::Files { work: work.into() },
            Action::Queue(work) => Self::Queue { work: work.into() },
            Action::Mesh(deed) => Self::Mesh { deed: deed.into() },
            Action::ByHand(deed) => Self::ByHand {
                deed: CarriedDeed::holding(Action::ByHand(deed)),
            },
            Action::Cartographer(deed) => Self::Cartographer {
                deed: CarriedDeed::holding(Action::Cartographer(deed)),
            },

            Action::SetUp(work) => Self::SetUp {
                label: Action::SetUp(work).label(),
            },

            Action::Machine(deed) => Self::Machine { deed: deed.into() },
            Action::Timelapse(deed) => Self::Timelapse { deed: deed.into() },
            Action::Camera(deed) => Self::Camera { deed: deed.into() },

            Action::Spool(deed) => Self::Spool { deed: deed.into() },
            Action::Receiver(deed) => Self::Receiver { deed: deed.into() },
            Action::Lights(deed) => Self::Lights {
                deed: CarriedDeed::holding(Action::Lights(deed)),
            },

            Action::Users(deed) => Self::Users {
                deed: CarriedDeed::holding(Action::Users(deed)),
            },

            Action::Heat(preset) => Self::Heat {
                name: preset.name,
                targets: preset
                    .targets
                    .into_iter()
                    .map(|(object, celsius)| PrinterTarget { object, celsius })
                    .collect(),
            },

            Action::Settings(deed) => Self::Settings { deed: deed.into() },
            Action::Update(deed) => Self::Update { deed: deed.into() },
        }
    }
}

impl From<PrinterDegrees> for Degrees {
    fn from(degrees: PrinterDegrees) -> Self {
        match degrees {
            PrinterDegrees::Celsius => Self::Celsius,
            PrinterDegrees::Fahrenheit => Self::Fahrenheit,
        }
    }
}

impl From<Degrees> for PrinterDegrees {
    fn from(degrees: Degrees) -> Self {
        match degrees {
            Degrees::Celsius => Self::Celsius,
            Degrees::Fahrenheit => Self::Fahrenheit,
        }
    }
}

impl From<PrinterAxis> for Axis {
    fn from(axis: PrinterAxis) -> Self {
        match axis {
            PrinterAxis::X => Self::X,
            PrinterAxis::Y => Self::Y,
            PrinterAxis::Z => Self::Z,
        }
    }
}

impl From<Axis> for PrinterAxis {
    fn from(axis: Axis) -> Self {
        match axis {
            Axis::X => Self::X,
            Axis::Y => Self::Y,
            Axis::Z => Self::Z,
        }
    }
}

impl From<PrinterArgument> for MacroArgument {
    fn from(PrinterArgument { name, value }: PrinterArgument) -> Self {
        Self { name, value }
    }
}

impl From<MacroArgument> for PrinterArgument {
    fn from(MacroArgument { name, value }: MacroArgument) -> Self {
        Self { name, value }
    }
}

impl From<PrinterColor> for LightColor {
    fn from(color: PrinterColor) -> Self {
        Self {
            red: color.red,
            green: color.green,
            blue: color.blue,
            white: color.white,
        }
    }
}

impl From<LightColor> for PrinterColor {
    fn from(color: LightColor) -> Self {
        let [red, green, blue, white] = Channel::ALL.map(|channel| color.of(channel));

        Self {
            red,
            green,
            blue,
            white,
        }
    }
}

#[cfg(test)]
mod tests {
    use tiller_client::{
        CameraDeed, Clock, FilePath, FileWork, LightsDeed, MachineDeed, MeshDeed, Preset,
        QueueWork, ReceiverDeed, SessionOptions, SettingsDeed, SetupWork, ShownKey, SpoolDeed,
        TimelapseDeed, UnitChoice, UpdateDeed, UserForm, UsersCard,
    };
    use tiller_protocol::calls::server::ClientKind;

    use super::*;

    const NO_NUMBERS: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    fn with_numbers(number: f64) -> Vec<PrinterAction> {
        let controls = [
            PrinterControl::target("bed"),
            PrinterControl::Fan { id: "fan".into() },
            PrinterControl::Pin { id: "pin".into() },
            PrinterControl::Speed,
            PrinterControl::Flow,
            PrinterControl::ZOffset,
        ];
        let tuned = controls.map(|control| control.to(number));
        let moves = [
            PrinterAction::AdjustZOffset {
                millimetres: number,
            },
            PrinterAction::Jog {
                axis: PrinterAxis::X,
                millimetres: number,
                speed: 1.0,
            },
            PrinterAction::Extrude {
                millimetres: 1.0,
                speed: number,
            },
            PrinterAction::Retract {
                millimetres: number,
                speed: 1.0,
            },
            PrinterAction::SetLight {
                id: "led".into(),
                led: Some(1),
                color: PrinterColor {
                    red: 0.0,
                    green: 0.0,
                    blue: 0.0,
                    white: number,
                },
            },
        ];

        tuned.into_iter().chain(moves).collect()
    }

    #[test]
    fn what_is_not_a_number_never_becomes_an_action() {
        let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));

        for action in NO_NUMBERS.into_iter().flat_map(with_numbers) {
            assert!(
                matches!(
                    action.clone().into_action(&session),
                    Err(MobileError::NotANumber)
                ),
                "{action:?}"
            );
        }
    }

    #[test]
    fn an_action_comes_back_from_a_button_as_it_went_out() {
        let plain = [
            PrinterAction::EmergencyStop,
            PrinterAction::HomeAll,
            PrinterAction::Home {
                axis: PrinterAxis::Z,
            },
            PrinterAction::RunMacro {
                name: "PARK".into(),
                arguments: vec![PrinterArgument {
                    name: "X".into(),
                    value: "10".into(),
                }],
            },
            PrinterAction::Pause,
            PrinterAction::Resume,
            PrinterAction::Cancel,
            PrinterAction::Start {
                file: "a.gcode".into(),
            },
            PrinterAction::LeaveOut { part: "a".into() },
            PrinterAction::DeletePrint {
                id: "0000A1".into(),
                name: "a.gcode".into(),
            },
            PrinterAction::KeepZOffset,
            PrinterAction::SaveConfig,
            PrinterAction::CallOffPower,
            PrinterAction::RestartKlipper,
            PrinterAction::RestartFirmware,
        ];

        let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));

        for action in plain.into_iter().chain(with_numbers(50.0)) {
            let there = action.clone().into_action(&session).unwrap();

            assert_eq!(PrinterAction::from(there), action);
        }
    }

    #[test]
    fn every_deed_of_a_page_comes_back_from_a_button_as_it_went_out() {
        let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));
        let preset = Preset {
            name: "PLA".to_owned(),
            targets: [("extruder".to_owned(), 210.0)].into(),
        };
        let clock = SettingsDeed::Measure(UnitChoice::Clock(Clock::TwelveHours));

        let actions = [
            Action::Files(FileWork::NewFolder {
                folder: FilePath::gcodes(),
                name: "parts".into(),
            }),
            Action::Queue(QueueWork::Start),
            Action::Mesh(MeshDeed::Clear),
            MachineDeed::Reboot.action(),
            Action::Timelapse(TimelapseDeed::Render),
            Action::Camera(CameraDeed::Keep),
            Action::Update(UpdateDeed::Everything),
            Action::Heat(preset),
            clock.action(),
            Action::Lights(LightsDeed::Keep),
            Action::Spool(SpoolDeed::TakeAway),
            Action::Spool(SpoolDeed::Choose {
                id: 2,
                name: "PLA".to_owned(),
            }),
            Action::Receiver(ReceiverDeed::Add(Box::default())),
            Action::Receiver(ReceiverDeed::Test { id: "a".to_owned() }),
            Action::Receiver(ReceiverDeed::Remove {
                id: "a".to_owned(),
                name: "Phone".to_owned(),
            }),
        ];

        for action in actions {
            let there = PrinterAction::from(action.clone()).into_action(&session);

            assert_eq!(there.unwrap(), action);
        }
    }

    #[test]
    fn a_path_that_leads_out_of_its_root_is_no_work() {
        let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));
        let work = PrinterFileWork::Delete {
            items: vec!["gcodes/../secret".to_owned()],
        };

        assert!(matches!(
            PrinterAction::Files { work }.into_action(&session),
            Err(MobileError::NotAPath)
        ));
    }

    #[test]
    fn setting_up_klipper_says_that_the_phones_have_no_page_for_it() {
        let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));
        let action = PrinterAction::from(Action::SetUp(SetupWork::default()));

        assert!(matches!(
            action.into_action(&session),
            Err(MobileError::SetupNotBuilt { .. })
        ));
    }

    #[test]
    fn a_user_deed_is_carried_as_it_went_out_and_says_no_secret() {
        let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));

        for action in [
            UsersCard::read(),
            UserForm::Add.enter("anna", "hunter2", "hunter2").unwrap(),
            UserForm::Password
                .enter("hunter1", "hunter2", "hunter2")
                .unwrap(),
            UsersCard::remove("anna"),
            ShownKey::default().show(),
            UsersCard::renew(),
        ] {
            let carried = PrinterAction::from(action.clone());

            assert!(!format!("{carried:?}").contains("hunter"));
            assert_eq!(carried.into_action(&session).unwrap(), action);
        }
    }

    #[test]
    fn a_target_in_fahrenheit_is_held_and_sent_in_celsius_and_nought_is_off() {
        let in_fahrenheit = |value| PrinterAction::Tune {
            control: PrinterControl::Target {
                id: "bed".into(),
                degrees: PrinterDegrees::Fahrenheit,
            },
            value,
        };

        for (typed, celsius) in [(140.0, 60.0), (32.0, 0.0), (0.0, 0.0)] {
            let session = Session::new(SessionOptions::new("tiller", "1", ClientKind::Mobile));
            let action = in_fahrenheit(typed);

            assert_eq!(
                action.tuned(),
                Some((PrinterControl::target("bed"), celsius))
            );
            assert_eq!(
                action.into_action(&session).unwrap(),
                Action::SetTemperature {
                    object: "bed".into(),
                    celsius
                }
            );
        }
    }

    #[test]
    fn a_share_is_turned_in_percent() {
        let fan = PrinterControl::Fan { id: "fan".into() }.turned_to(70.0);

        assert_eq!(
            fan,
            Action::SetFan {
                object: "fan".into(),
                speed: 0.7
            }
        );
        assert_eq!(
            PrinterControl::Speed.turned_to(150.0),
            Action::SetSpeed(1.5)
        );
    }
}
