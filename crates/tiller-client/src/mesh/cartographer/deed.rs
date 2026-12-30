use std::fmt;

use tiller_protocol::objects::{CartographerMode, CartographerTouchSettings};

use crate::{
    Axis, Offer, Printer, Question, Reason, Session, Warmth,
    action::{klipper_answers, script::Script, server_listens},
    mesh::Probe,
};

const CARTOGRAPHER_TOUCH_SECTION: &str = "cartographer touch";
const SCAN_CALIBRATE: &str = "CARTOGRAPHER_SCAN_CALIBRATE";
const TOUCH_CALIBRATE: &str = "CARTOGRAPHER_TOUCH_CALIBRATE";
const TOUCH_HOME: &str = "CARTOGRAPHER_TOUCH_HOME";
const SCAN_MODEL: &str = "CARTOGRAPHER_SCAN_MODEL";
const TOUCH_MODEL: &str = "CARTOGRAPHER_TOUCH_MODEL";
const HOME_XY: &str = "G28 X Y";
const MIN_THRESHOLD: u32 = 100;
const MARKS_IN_A_MODEL_NAME: [char; 3] = ['.', '_', '-'];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartographerKind {
    Scan,
    Touch,
}

impl CartographerKind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Scan => "scan",
            Self::Touch => "touch",
        }
    }

    fn model_command(self) -> &'static str {
        match self {
            Self::Scan => SCAN_MODEL,
            Self::Touch => TOUCH_MODEL,
        }
    }

    fn mode(self, printer: &Printer) -> &CartographerMode {
        match self {
            Self::Scan => &printer.cartographer().scan,
            Self::Touch => &printer.cartographer().touch,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum CartographerReason {
    NoCartographer,
    LegacyScanner,
    ManualProbeActive,
    CalibrationRunning,
    NoTouchModel,
    NozzleTooHot { limit: Warmth },
    TargetTooHot { limit: Warmth },
    AlreadyLoaded,
    UnfitName(String),
    InvalidThresholdRange { start: u32, max: u32 },
}

impl From<CartographerReason> for Reason {
    fn from(reason: CartographerReason) -> Self {
        Self::Cartographer(reason)
    }
}

impl fmt::Display for CartographerReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCartographer => formatter.write_str("This printer has no [cartographer] probe"),

            Self::LegacyScanner => formatter
                .write_str("Calibration here is for [cartographer], not the older [scanner]"),

            Self::ManualProbeActive => {
                formatter.write_str("Finish or abort the manual Z probe first")
            }

            Self::CalibrationRunning => formatter.write_str("A calibration is already running"),
            Self::NoTouchModel => formatter.write_str("Calibrate or load a touch model first"),

            Self::NozzleTooHot { limit } => write!(
                formatter,
                "Cool the nozzle to {limit} or below before touching the bed"
            ),

            Self::TargetTooHot { limit } => write!(
                formatter,
                "Lower the nozzle target to {limit} or below before touching the bed"
            ),

            Self::AlreadyLoaded => formatter.write_str("It is loaded already"),

            Self::UnfitName(name) => write!(
                formatter,
                "{name:?} cannot name a model. Letters from A to Z, digits and . _ - can"
            ),

            Self::InvalidThresholdRange { start, max } => write!(
                formatter,
                "Threshold range {start}–{max} is invalid. Start at {MIN_THRESHOLD} or above with \
                 maximum at least the start"
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CartographerDeed {
    CalibrateScanByHand {
        model: String,
    },
    CalibrateTouch {
        model: String,
        start: Option<u32>,
        max: Option<u32>,
    },
    CalibrateScanByTouch {
        model: String,
    },
    LoadModel {
        kind: CartographerKind,
        model: String,
    },
    RemoveModel {
        kind: CartographerKind,
        model: String,
    },
}

impl CartographerDeed {
    pub const DEFAULT_MODEL: &str = "default";
    pub const DEFAULT_MAX_TOUCH_TEMP: f64 = 150.0;
    pub const TOUCH_TEMP_EPSILON: f64 = 2.0;

    pub fn label(&self) -> &'static str {
        match self {
            Self::CalibrateScanByHand { .. } => "Calibrate scan by hand",
            Self::CalibrateTouch { .. } => "Calibrate touch",
            Self::CalibrateScanByTouch { .. } => "Calibrate scan by touch",
            Self::LoadModel { .. } => "Load",
            Self::RemoveModel { .. } => "Remove",
        }
    }

    pub fn problem_with_the_name(&self) -> Option<String> {
        let model = match self {
            Self::CalibrateScanByHand { model }
            | Self::CalibrateTouch { model, .. }
            | Self::CalibrateScanByTouch { model } => model,
            Self::LoadModel { .. } | Self::RemoveModel { .. } => return None,
        };

        if model.trim().is_empty() {
            return None;
        }

        fit_model_name(model).err().map(|reason| reason.to_string())
    }

    pub(crate) fn is_calibration(&self) -> bool {
        matches!(
            self,
            Self::CalibrateScanByHand { .. }
                | Self::CalibrateTouch { .. }
                | Self::CalibrateScanByTouch { .. }
        )
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        let phase = session.phase();
        let printer = session.printer();

        let allowed = server_listens(phase)
            .and_then(|()| klipper_answers(phase, printer))
            .and_then(|()| self.fits_the_printer(session))
            .and_then(|()| self.script(printer));

        match (allowed, self.question(printer)) {
            (Err(reason), _) => Offer::Refused(reason),
            (Ok(_), Some(question)) => Offer::Ask(question),
            (Ok(_), None) => Offer::Ready,
        }
    }

    pub(crate) fn script(&self, printer: &Printer) -> Result<String, Reason> {
        require_cartographer(printer)?;

        match self {
            Self::CalibrateScanByHand { model } => {
                let name = fit_model_name(model)?;
                let command = Script::command(SCAN_CALIBRATE)
                    .name("MODEL", &name)?
                    .name("METHOD", "manual")?
                    .finish();

                Ok(if is_xy_homed(printer) {
                    command
                } else {
                    format!("{HOME_XY}\n{command}")
                })
            }

            Self::CalibrateTouch { model, start, max } => {
                let name = fit_model_name(model)?;

                check_touch_temperature(printer)?;
                check_threshold_range(*start, *max)?;

                let mut script = Script::command(TOUCH_CALIBRATE).name("MODEL", &name)?;

                if let Some(start) = start {
                    script = script.whole("START", *start as usize);
                }

                if let Some(max) = max {
                    script = script.whole("MAX", *max as usize);
                }

                let command = script.finish();

                Ok(if is_xy_homed(printer) {
                    command
                } else {
                    format!("{HOME_XY}\n{command}")
                })
            }

            Self::CalibrateScanByTouch { model } => {
                let name = fit_model_name(model)?;

                if !printer.cartographer().touch.has_model() {
                    return Err(CartographerReason::NoTouchModel.into());
                }

                check_touch_temperature(printer)?;

                let command = Script::command(SCAN_CALIBRATE)
                    .name("MODEL", &name)?
                    .name("METHOD", "touch")?
                    .finish();
                let mut lines = Vec::new();

                if !is_xy_homed(printer) {
                    lines.push(HOME_XY.to_owned());
                }

                if !Axis::Z.is_homed(printer) {
                    lines.push(TOUCH_HOME.to_owned());
                }

                lines.push(command);
                Ok(lines.join("\n"))
            }

            Self::LoadModel { kind, model } => {
                let name = fit_model_name(model)?;
                let mode = kind.mode(printer);

                require_known_model(*kind, mode, &name)?;

                if mode
                    .current_model()
                    .is_some_and(|loaded| loaded.eq_ignore_ascii_case(&name))
                {
                    return Err(CartographerReason::AlreadyLoaded.into());
                }

                Ok(Script::command(kind.model_command())
                    .name("LOAD", &name)?
                    .finish())
            }

            Self::RemoveModel { kind, model } => {
                let name = fit_model_name(model)?;
                let mode = kind.mode(printer);

                require_known_model(*kind, mode, &name)?;

                Ok(Script::command(kind.model_command())
                    .name("REMOVE", &name)?
                    .finish())
            }
        }
    }

    pub(crate) fn question(&self, printer: &Printer) -> Option<Question> {
        let (title, consequence, yes, no) = match self {
            Self::CalibrateScanByHand { model } => scan_by_hand_question(printer, model),

            Self::CalibrateTouch { model, start, max } => {
                touch_question(printer, model, *start, *max)
            }

            Self::CalibrateScanByTouch { model } => scan_by_touch_question(printer, model),

            Self::RemoveModel { kind, model } => {
                let name = normalized_name(model);

                (
                    format!("Remove the {} model {name}?", kind.word()),
                    "It is removed for this session, and for good when the configuration is saved."
                        .to_owned(),
                    "Remove",
                    "Keep it",
                )
            }

            Self::LoadModel { .. } => return None,
        };

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }

    fn fits_the_printer(&self, session: &Session) -> Result<(), Reason> {
        let printer = session.printer();

        require_cartographer(printer)?;

        let is_active = printer.job().state.is_active() || printer.is_paused();

        if is_active {
            return Err(if self.is_calibration() && printer.is_paused() {
                Reason::PrintInTheWay
            } else {
                Reason::Printing
            });
        }

        if self.is_calibration() && printer.manual_probe().is_active {
            return Err(CartographerReason::ManualProbeActive.into());
        }

        if session.is_cartographer_calibrating() {
            return Err(CartographerReason::CalibrationRunning.into());
        }

        Ok(())
    }
}

pub(crate) fn touch_temperature_limit(printer: &Printer) -> f64 {
    printer
        .status()
        .setting::<CartographerTouchSettings>(CARTOGRAPHER_TOUCH_SECTION)
        .and_then(|settings| settings.unsafe_max_touch_temperature)
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(CartographerDeed::DEFAULT_MAX_TOUCH_TEMP)
}

pub(crate) fn touch_temperature_problem(printer: &Printer) -> Option<CartographerReason> {
    let extruder = printer.active_extruder()?;
    let limit = touch_temperature_limit(printer);
    let degrees = printer.units().degrees;

    if extruder.temperature > limit + CartographerDeed::TOUCH_TEMP_EPSILON {
        return Some(CartographerReason::NozzleTooHot {
            limit: Warmth::at_most(limit, degrees),
        });
    }

    if extruder.target > limit {
        return Some(CartographerReason::TargetTooHot {
            limit: Warmth::at_most(limit, degrees),
        });
    }

    None
}

pub(crate) fn formatted_touch_limit(printer: &Printer) -> String {
    Warmth::at_most(touch_temperature_limit(printer), printer.units().degrees).to_string()
}

pub(crate) fn fit_model_name(name: &str) -> Result<String, Reason> {
    let trimmed = name.trim();

    if trimmed.is_empty() {
        return Err(Reason::UnfitName(String::new()));
    }

    let is_fit = trimmed
        .chars()
        .all(|mark| mark.is_ascii_alphanumeric() || MARKS_IN_A_MODEL_NAME.contains(&mark));

    if is_fit {
        Ok(trimmed.to_ascii_lowercase())
    } else {
        Err(CartographerReason::UnfitName(trimmed.to_owned()).into())
    }
}

fn scan_by_hand_question(
    printer: &Printer,
    model: &str,
) -> (String, String, &'static str, &'static str) {
    let name = normalized_name(model);
    let mut parts = Vec::new();

    if !is_xy_homed(printer) {
        parts.push("X and Y are homed first.".to_owned());
    }

    parts.push(
        "The head moves to the reference point on the bed and opens the manual Z probe so you can \
         bring the nozzle to 0.1 mm above the bed with a sheet of paper. After you accept, the \
         head moves up and down by itself to record the scan model. The bed has to be clear, and \
         the nozzle cool enough not to scorch the paper."
            .to_owned(),
    );

    append_model_notes(&mut parts, &printer.cartographer().scan, "scan", &name);
    (
        "Calibrate the scan probe by hand?".to_owned(),
        parts.join(" "),
        "Start",
        "Back",
    )
}

fn touch_question(
    printer: &Printer,
    model: &str,
    start: Option<u32>,
    max: Option<u32>,
) -> (String, String, &'static str, &'static str) {
    let name = normalized_name(model);
    let limit = formatted_touch_limit(printer);
    let mut parts = Vec::new();

    if !is_xy_homed(printer) {
        parts.push("X and Y are homed first.".to_owned());
    }

    parts.push(format!(
        "The head moves to the reference point and taps the bed with the nozzle many times for \
         several minutes to find a reliable threshold. Keep the nozzle at {limit} or below, clean, \
         and the bed clear."
    ));

    if let (Some(start), Some(max)) = (start, max) {
        parts.push(format!("Tries thresholds from {start} to {max}."));
    }

    append_model_notes(&mut parts, &printer.cartographer().touch, "touch", &name);
    (
        "Calibrate touch?".to_owned(),
        parts.join(" "),
        "Calibrate",
        "Back",
    )
}

fn scan_by_touch_question(
    printer: &Printer,
    model: &str,
) -> (String, String, &'static str, &'static str) {
    let name = normalized_name(model);
    let limit = formatted_touch_limit(printer);
    let mut parts = Vec::new();

    match (is_xy_homed(printer), Axis::Z.is_homed(printer)) {
        (false, false) => {
            parts.push("X and Y are homed first, and Z is homed by touch.".to_owned());
        }

        (false, true) => parts.push("X and Y are homed first.".to_owned()),
        (true, false) => parts.push("Z is homed by touch first.".to_owned()),
        (true, true) => {}
    }

    parts.push(format!(
        "The head moves to the reference point, touches the bed with the nozzle, then moves up \
         and down by itself to record the scan model. Keep the nozzle at {limit} or below, clean, \
         and the bed clear."
    ));

    append_model_notes(&mut parts, &printer.cartographer().scan, "scan", &name);
    (
        "Calibrate the scan probe by touch?".to_owned(),
        parts.join(" "),
        "Calibrate",
        "Back",
    )
}

fn append_model_notes(parts: &mut Vec<String>, mode: &CartographerMode, kind: &str, name: &str) {
    if has_model(mode, name) {
        parts.push(format!("The {kind} model {name} is replaced."));
    }

    if name != CartographerDeed::DEFAULT_MODEL {
        parts.push(format!(
            "Saved as {name}. Only {} is loaded when Klipper starts.",
            CartographerDeed::DEFAULT_MODEL
        ));
    }
}

fn normalized_name(name: &str) -> String {
    let trimmed = name.trim();

    if trimmed.is_empty() {
        CartographerDeed::DEFAULT_MODEL.to_owned()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

fn require_cartographer(printer: &Printer) -> Result<(), Reason> {
    match Probe::of(printer) {
        Probe::Cartographer => Ok(()),
        Probe::Scanner { .. } => Err(CartographerReason::LegacyScanner.into()),
        _ => Err(CartographerReason::NoCartographer.into()),
    }
}

fn require_known_model(
    kind: CartographerKind,
    mode: &CartographerMode,
    name: &str,
) -> Result<(), Reason> {
    if has_model(mode, name) {
        Ok(())
    } else {
        Err(Reason::NotFound(format!("{} model {name}", kind.word())))
    }
}

fn has_model(mode: &CartographerMode, name: &str) -> bool {
    mode.models()
        .iter()
        .any(|known| known.eq_ignore_ascii_case(name))
}

fn is_xy_homed(printer: &Printer) -> bool {
    Axis::X.is_homed(printer) && Axis::Y.is_homed(printer)
}

fn check_touch_temperature(printer: &Printer) -> Result<(), Reason> {
    match touch_temperature_problem(printer) {
        Some(problem) => Err(problem.into()),
        None => Ok(()),
    }
}

fn check_threshold_range(start: Option<u32>, max: Option<u32>) -> Result<(), Reason> {
    if let Some(start) = start
        && start < MIN_THRESHOLD
    {
        return Err(CartographerReason::InvalidThresholdRange {
            start,
            max: max.unwrap_or(start),
        }
        .into());
    }

    if let Some(max) = max
        && max < MIN_THRESHOLD
    {
        return Err(CartographerReason::InvalidThresholdRange {
            start: start.unwrap_or(MIN_THRESHOLD),
            max,
        }
        .into());
    }

    if let (Some(start), Some(max)) = (start, max)
        && max < start
    {
        return Err(CartographerReason::InvalidThresholdRange { start, max }.into());
    }

    Ok(())
}
