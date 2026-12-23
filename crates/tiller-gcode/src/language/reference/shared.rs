use super::{Parameter, may};
use crate::language::units::Unit;

const fn probe_speed() -> Parameter {
    may(
        "PROBE_SPEED",
        Unit::MillimetresPerSecond,
        "How fast to come down on the bed",
    )
    .configured()
}

const fn samples() -> Parameter {
    may("SAMPLES", Unit::Count, "How often to measure each place").configured()
}

const fn sample_retract() -> Parameter {
    may(
        "SAMPLE_RETRACT_DIST",
        Unit::Millimetres,
        "How far to lift between two measurements",
    )
    .configured()
}

pub const HORIZONTAL_MOVE_Z: Parameter = may(
    "HORIZONTAL_MOVE_Z",
    Unit::Millimetres,
    "How high above the bed to travel between the places",
)
.configured();

pub const RETRIES: Parameter = may(
    "RETRIES",
    Unit::Count,
    "How often to measure again until it is level",
)
.configured();

pub const RETRY_TOLERANCE: Parameter = may(
    "RETRY_TOLERANCE",
    Unit::Millimetres,
    "How much the places may differ in the end",
)
.configured();

pub static PROBING: [Parameter; 17] = [
    probe_speed(),
    may(
        "LIFT_SPEED",
        Unit::MillimetresPerSecond,
        "How fast to lift after a measurement",
    )
    .configured(),
    samples(),
    sample_retract(),
    may(
        "SAMPLES_TOLERANCE",
        Unit::Millimetres,
        "How much the measurements of one place may differ",
    )
    .configured(),
    may(
        "SAMPLES_TOLERANCE_RETRIES",
        Unit::Count,
        "How often to start over when they differ more",
    )
    .configured(),
    may(
        "SAMPLES_RESULT",
        Unit::Text,
        "What to make of several measurements: `median` or `average`",
    )
    .configured(),
    may(
        "METHOD",
        Unit::Text,
        "How to measure: `manual` with a sheet of paper; with an eddy current probe also `scan`, `rapid_scan` or `tap`",
    )
    .configured(),
    may(
        "SAMPLE_TIME",
        Unit::Seconds,
        "How long an eddy current probe looks at each place while scanning",
    )
    .or("0.1"),
    may(
        "TAP_THRESHOLD",
        Unit::Number,
        "How strong a sign of touching the bed an eddy current probe waits for",
    )
    .configured(),
    may(
        "FORCE_SAFETY_LIMIT",
        Unit::Grams,
        "The most force a load cell may feel before it gives up",
    )
    .configured(),
    may(
        "TRIGGER_FORCE",
        Unit::Grams,
        "The force at which a load cell takes the bed as touched",
    )
    .configured(),
    may(
        "TARE_TIME",
        Unit::Seconds,
        "How long a load cell finds its zero before each measurement",
    )
    .configured(),
    may(
        "DRIFT_FILTER_*",
        Unit::Number,
        "How a load cell filters out slow changes",
    )
    .configured(),
    may(
        "BUZZ_FILTER_*",
        Unit::Number,
        "How a load cell filters out quick trembling",
    )
    .configured(),
    may(
        "NOTCH_FILTER_*",
        Unit::Text,
        "Frequencies a load cell leaves out",
    )
    .configured(),
    may(
        "MANUAL_METHOD",
        Unit::Text,
        "How the height is found by hand: `manual`, or `tap` with an eddy current probe",
    )
    .or("manual"),
];

pub static MEASURING_ONE_PLACE: [Parameter; 3] = [probe_speed(), sample_retract(), samples()];

pub static MEASURING_BY_HAND: [Parameter; 1] = [may(
    "SPEED",
    Unit::MillimetresPerSecond,
    "How fast `TESTZ` moves the nozzle",
)
.or("5")];

pub static TEMPLATE: [Parameter; 2] = [
    may(
        "TEMPLATE",
        Unit::Text,
        "A `[display_template]` that works the value out again and again. An empty one ends that",
    ),
    may(
        "PARAM_*",
        Unit::Text,
        "A value for the template's parameter of this name",
    ),
];
