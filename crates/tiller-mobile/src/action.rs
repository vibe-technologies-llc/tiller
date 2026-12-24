use tiller_client::{Action, Axis, Channel, Homing, LightColor, MacroArgument};

use crate::MobileError;

const PERCENT: f64 = 100.0;

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterAction {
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
        label: String,
    },
    Queue {
        label: String,
    },
    Mesh {
        label: String,
    },
    SetUp {
        label: String,
    },
    Machine {
        label: String,
    },
    Timelapse {
        label: String,
    },
    Camera {
        label: String,
    },
    Heat {
        label: String,
    },
    Settings {
        label: String,
    },
    Update {
        label: String,
    },
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterControl {
    Target { id: String },
    Fan { id: String },
    Pin { id: String },
    Speed,
    Flow,
    ZOffset,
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
            Self::Tune { value, .. } => vec![*value],
            Self::AdjustZOffset { millimetres } => vec![*millimetres],

            Self::Jog {
                millimetres, speed, ..
            }
            | Self::Extrude { millimetres, speed }
            | Self::Retract { millimetres, speed } => vec![*millimetres, *speed],

            Self::SetLight { color, .. } => {
                vec![color.red, color.green, color.blue, color.white]
            }

            Self::EmergencyStop
            | Self::HomeAll
            | Self::Home { .. }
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
            | Self::Heat { .. }
            | Self::Settings { .. }
            | Self::Update { .. } => Vec::new(),
        }
    }

    pub(crate) fn tuned(&self) -> Option<(PrinterControl, f64)> {
        match self {
            Self::Tune { control, value } => Some((control.clone(), *value)),
            _ => None,
        }
    }
}

impl PrinterControl {
    pub(crate) fn turned_to(&self, value: f64) -> Action {
        match self {
            Self::Target { id } => Action::SetTemperature {
                object: id.clone(),
                celsius: value,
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

impl TryFrom<PrinterAction> for Action {
    type Error = MobileError;

    fn try_from(action: PrinterAction) -> Result<Self, MobileError> {
        if !action.numbers().into_iter().all(f64::is_finite) {
            return Err(MobileError::NotANumber);
        }

        Ok(match action {
            PrinterAction::EmergencyStop => Self::EmergencyStop,
            PrinterAction::Tune { control, value } => control.turned_to(value),
            PrinterAction::AdjustZOffset { millimetres } => Self::AdjustZOffset(millimetres),
            PrinterAction::HomeAll => Self::Home(Homing::All),
            PrinterAction::Home { axis } => Self::Home(Homing::One(axis.into())),

            PrinterAction::Jog {
                axis,
                millimetres,
                speed,
            } => Self::Jog {
                axis: axis.into(),
                millimetres,
                speed,
            },

            PrinterAction::Extrude { millimetres, speed } => Self::Extrude { millimetres, speed },
            PrinterAction::Retract { millimetres, speed } => Self::Retract { millimetres, speed },

            PrinterAction::SetLight { id, led, color } => Self::SetLight {
                object: id,
                led: led.map(|led| usize::try_from(led).unwrap_or(usize::MAX)),
                color: color.into(),
            },

            PrinterAction::RunMacro { name, arguments } => Self::RunMacro {
                name,
                arguments: arguments.into_iter().map(Into::into).collect(),
            },

            PrinterAction::Pause => Self::Pause,
            PrinterAction::Resume => Self::Resume,
            PrinterAction::Cancel => Self::Cancel,
            PrinterAction::Start { file } => Self::Start { file },
            PrinterAction::LeaveOut { part } => Self::ExcludeObject { name: part },
            PrinterAction::DeletePrint { id, name } => Self::DeletePrint { id, name },
            PrinterAction::KeepZOffset => Self::KeepZOffset,
            PrinterAction::SaveConfig => Self::SaveConfig,
            PrinterAction::CallOffPower => Self::CallOffPower,
            PrinterAction::RestartKlipper => Self::RestartKlipper,
            PrinterAction::RestartFirmware => Self::RestartFirmware,
            PrinterAction::Files { label } => return Err(MobileError::FilesNotBuilt { label }),
            PrinterAction::Queue { label } => return Err(MobileError::QueueNotBuilt { label }),
            PrinterAction::Mesh { label } => return Err(MobileError::MeshNotBuilt { label }),
            PrinterAction::SetUp { label } => return Err(MobileError::SetupNotBuilt { label }),

            PrinterAction::Machine { label } => {
                return Err(MobileError::MachineNotBuilt { label });
            }

            PrinterAction::Timelapse { label } => {
                return Err(MobileError::TimelapseNotBuilt { label });
            }

            PrinterAction::Camera { label } => {
                return Err(MobileError::CamerasNotBuilt { label });
            }

            PrinterAction::Heat { label } => return Err(MobileError::PresetsNotBuilt { label }),

            PrinterAction::Settings { label } => {
                return Err(MobileError::SettingsNotBuilt { label });
            }

            PrinterAction::Update { label } => return Err(MobileError::UpdatesNotBuilt { label }),
        })
    }
}

impl From<Action> for PrinterAction {
    fn from(action: Action) -> Self {
        match action {
            Action::EmergencyStop => Self::EmergencyStop,

            Action::SetTemperature { object, celsius } => {
                PrinterControl::Target { id: object }.to(celsius)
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
            Action::Files(work) => Self::Files {
                label: Action::Files(work).label(),
            },
            Action::Queue(work) => Self::Queue {
                label: Action::Queue(work).label(),
            },
            Action::Mesh(deed) => Self::Mesh {
                label: Action::Mesh(deed).label(),
            },
            Action::SetUp(work) => Self::SetUp {
                label: Action::SetUp(work).label(),
            },

            Action::Machine(deed) => Self::Machine {
                label: deed.label(),
            },

            Action::Timelapse(deed) => Self::Timelapse {
                label: Action::Timelapse(deed).label(),
            },

            Action::Camera(deed) => Self::Camera {
                label: deed.label().to_owned(),
            },

            Action::Heat(preset) => Self::Heat { label: preset.name },

            Action::Settings(deed) => Self::Settings {
                label: deed.label(),
            },

            Action::Update(deed) => Self::Update {
                label: deed.label(),
            },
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
        CameraDeed, Clock, FilePath, FileWork, MachineDeed, MeshDeed, Preset, QueueWork,
        SettingsDeed, SetupWork, TimelapseDeed, UnitChoice, UpdateDeed,
    };

    use super::*;

    const NO_NUMBERS: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

    fn with_numbers(number: f64) -> Vec<PrinterAction> {
        let controls = [
            PrinterControl::Target { id: "bed".into() },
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
        for action in NO_NUMBERS.into_iter().flat_map(with_numbers) {
            assert!(
                matches!(
                    Action::try_from(action.clone()),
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

        for action in plain.into_iter().chain(with_numbers(50.0)) {
            let there = Action::try_from(action.clone()).unwrap();

            assert_eq!(PrinterAction::from(there), action);
        }
    }

    #[test]
    fn work_on_files_says_that_the_phones_have_no_page_for_it() {
        let folder = FileWork::NewFolder {
            folder: FilePath::gcodes(),
            name: "parts".into(),
        };

        let action = PrinterAction::from(Action::Files(folder));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::FilesNotBuilt { .. })
        ));
    }

    #[test]
    fn work_on_the_queue_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(Action::Queue(QueueWork::Start));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::QueueNotBuilt { .. })
        ));
    }

    #[test]
    fn a_deed_of_the_bed_mesh_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(Action::Mesh(MeshDeed::Clear));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::MeshNotBuilt { .. })
        ));
    }

    #[test]
    fn setting_up_klipper_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(Action::SetUp(SetupWork::default()));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::SetupNotBuilt { .. })
        ));
    }

    #[test]
    fn a_deed_of_the_machine_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(MachineDeed::Reboot.action());

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::MachineNotBuilt { .. })
        ));
    }

    #[test]
    fn a_deed_of_the_time_lapse_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(Action::Timelapse(TimelapseDeed::Render));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::TimelapseNotBuilt { .. })
        ));
    }

    #[test]
    fn a_deed_of_the_cameras_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(Action::Camera(CameraDeed::Keep));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::CamerasNotBuilt { .. })
        ));
    }

    #[test]
    fn an_update_says_that_the_phones_have_no_page_for_it() {
        let action = PrinterAction::from(Action::Update(UpdateDeed::Everything));

        assert!(matches!(
            Action::try_from(action),
            Err(MobileError::UpdatesNotBuilt { .. })
        ));
    }

    #[test]
    fn presets_and_settings_say_that_the_phones_have_no_page_for_them() {
        let preset = Preset {
            name: "PLA".to_owned(),
            targets: [("extruder".to_owned(), 210.0)].into(),
        };
        let clock = SettingsDeed::Measure(UnitChoice::Clock(Clock::TwelveHours));

        assert!(matches!(
            Action::try_from(PrinterAction::from(Action::Heat(preset))),
            Err(MobileError::PresetsNotBuilt { .. })
        ));
        assert!(matches!(
            Action::try_from(PrinterAction::from(clock.action())),
            Err(MobileError::SettingsNotBuilt { .. })
        ));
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
