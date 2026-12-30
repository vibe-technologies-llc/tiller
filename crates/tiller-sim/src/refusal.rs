use thiserror::Error;

use crate::position::Position;

#[derive(Clone, Debug, PartialEq, Error)]
pub enum Refusal {
    #[error("webhooks: No registered callback for path '{path}'")]
    UnknownEndpoint { path: String },
    #[error("Missing Argument [{name}]")]
    MissingArgument { name: &'static str },
    #[error("Invalid Argument Type [{name}]")]
    WrongArgumentType { name: &'static str },
    #[error("Invalid argument")]
    InvalidArgument,

    #[error("{state_message}")]
    NotReady { state_message: String },
    #[error("Internal error on command:\"{command}\"")]
    Internal { command: String },
    #[error("Malformed command '{line}'")]
    Malformed { line: String },
    #[error("Error on '{line}': missing {name}")]
    MissingParameter { line: String, name: &'static str },
    #[error("Error on '{line}': unable to parse {value}")]
    Unparsable { line: String, value: String },
    #[error("Error on '{line}': {name} must have minimum of {limit}")]
    BelowMinimum {
        line: String,
        name: &'static str,
        limit: String,
    },
    #[error("Error on '{line}': {name} must have maximum of {limit}")]
    AboveMaximum {
        line: String,
        name: &'static str,
        limit: String,
    },
    #[error("Error on '{line}': {name} must be above {limit}")]
    NotAbove {
        line: String,
        name: &'static str,
        limit: String,
    },
    #[error("Error on '{line}': {name} must be below {limit}")]
    NotBelow {
        line: String,
        name: &'static str,
        limit: String,
    },
    #[error("The value '{value}' is not valid for {key}{hint}")]
    NotAChoice {
        value: String,
        key: &'static str,
        hint: String,
    },

    #[error("Must home axis first: {}", coordinates(.target))]
    NotHomed { target: Position },
    #[error("Move out of range: {}", coordinates(.target))]
    OutOfRange { target: Position },
    #[error("Unable to parse move '{line}'")]
    UnparsableMove { line: String },
    #[error("Invalid speed in '{line}'")]
    InvalidSpeed { line: String },
    #[error("Homing failed due to printer shutdown")]
    HomingInterrupted,
    #[error("Probing failed due to printer shutdown")]
    ProbingInterrupted,
    #[error("Already in a manual Z probe. Use ABORT to abort it.")]
    AlreadyInManualProbe,
    #[error("Unknown g-code state: {name}")]
    UnknownState { name: String },

    #[error("Extrude below minimum temp\nSee the 'min_extrude_temp' config option for details")]
    TooColdToExtrude,
    #[error(
        "Extrude only move too long ({length:.3}mm vs {longest:.3}mm)\nSee the 'max_extrude_only_distance' config option for details"
    )]
    ExtrudeTooLong { length: f64, longest: f64 },
    #[error("Extruder not configured")]
    ExtruderNotConfigured,
    #[error("Requested temperature ({degrees:.1}) out of range ({lowest:.1}:{highest:.1})")]
    TemperatureOutOfRange {
        degrees: f64,
        lowest: f64,
        highest: f64,
    },

    #[error("SET_PIN command must specify VALUE or TEMPLATE")]
    PinWithoutValue,
    #[error("Invalid pin value")]
    PinNeitherOnNorOff,
    #[error("SET_FAN_SPEED must specify SPEED or TEMPLATE")]
    FanWithoutSpeed,

    #[error("SD busy")]
    SdBusy,
    #[error("Unable to open file")]
    FileNotOpened,
    #[error("SDCARD_RESET_FILE cannot be run from the sdcard")]
    ResetFromSdCard,
    #[error("There is no current object to cancel")]
    NoCurrentObject,

    #[error("Unable to write config file during SAVE_CONFIG")]
    ConfigNotWritten,

    #[error("RESPOND TYPE '{kind}' is invalid. Must be one of 'echo', 'command', or 'error'")]
    UnknownRespondType { kind: String },

    #[error("bed_mesh: Unknown profile [{name}]")]
    UnknownMeshProfile { name: String },
    #[error("Value for parameter '{name}' must be specified")]
    EmptyMeshParameter { name: &'static str },
    #[error("bed_mesh: min/max points too close together")]
    MeshTooSmall,
    #[error("Unable to parse parameter '{name}'")]
    UnparsableMeshParameter { name: &'static str },
    #[error("Parameter '{name}' must have a minimum of {limit}")]
    TooFewProbes { name: &'static str, limit: u32 },
    #[error(
        "bed_mesh: invalid probe_count option when using bicubic interpolation.  Combination of 3 points on one axis with more than 6 on another is not permitted. Configured Probe Count: {}, {}",
        .count[0],
        .count[1]
    )]
    UnevenProbeCounts { count: [u32; 2] },

    #[error("Unknown gcode_macro variable '{name}'")]
    UnknownVariable { name: String },
    #[error("Unable to parse '{value}' as a literal: malformed node or string in '{line}'")]
    NotALiteral { value: String, line: String },

    #[error("Must home x and y before calibration")]
    CartographerNotHomedXY,
    #[error("Must home x and y before touch homing")]
    CartographerTouchHomeNotHomedXY,
    #[error("Z axis must be homed before probing")]
    CartographerZNotHomed,
    #[error("{kind} model not loaded.")]
    CartographerModelNotLoaded { kind: &'static str },
    #[error("{kind} model {name} not found")]
    CartographerModelNotFound { kind: &'static str, name: String },
    #[error("Nozzle temperature must be below {max_temp}C, was {actual:.1}C")]
    CartographerTooHot { max_temp: i64, actual: f64 },
    #[error("Invalid choice '{value}' for parameter '{parameter}'. Valid choices are: {valid}")]
    CartographerInvalidChoice {
        value: String,
        parameter: &'static str,
        valid: &'static str,
    },
    #[error("MAX ({max}) must be >= START ({start})")]
    CartographerMaxBelowStart { max: u32, start: u32 },
    #[error(
        "SAMPLES ({samples}) exceeds the configured max_samples ({max_samples}). Reduce SAMPLES or increase max_samples in [cartographer touch]."
    )]
    CartographerTooManySamples { samples: u32, max_samples: u32 },
    #[error("MAX_VERIFY_RANGE ({max_verify_range}) must be >= SAMPLE_RANGE ({sample_range})")]
    CartographerVerifyRangeTooSmall {
        max_verify_range: f64,
        sample_range: f64,
    },
    #[error("MAX_VERIFY_RANGE ({max_verify_range}) must be <= SAMPLE_RANGE * 4 ({limit})")]
    CartographerVerifyRangeTooLarge { max_verify_range: f64, limit: f64 },
}

fn coordinates(target: &Position) -> String {
    let [x, y, z, e] = target;

    format!("{x:.3} {y:.3} {z:.3} [{e:.3}]")
}
