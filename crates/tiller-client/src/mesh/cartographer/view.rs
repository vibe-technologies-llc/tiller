use serde_json::Value;
use tiller_protocol::{KlippyState, objects::CONFIGFILE};

use super::{
    CartographerDeed, CartographerKind,
    deed::{fit_model_name, formatted_touch_limit},
    track::{ActiveCalibration, CalibrationOutcome},
};
use crate::{Action, Phase, Printer, Reason, Session, Tone, mesh::Probe, shared_reason};

const SCAN_MODEL_PREFIX: &str = "cartographer scan_model ";
const TOUCH_MODEL_PREFIX: &str = "cartographer touch_model ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartographerStepKind {
    ScanByHand,
    Touch,
    ScanByTouch,
}

impl CartographerStepKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::ScanByHand => "Scan by hand",
            Self::Touch => "Touch calibration",
            Self::ScanByTouch => "Scan by touch",
        }
    }

    pub fn is_optional(self) -> bool {
        self == Self::ScanByTouch
    }

    pub(crate) fn sentence_name(self) -> &'static str {
        match self {
            Self::ScanByHand => "Scan calibration",
            Self::Touch => "Touch calibration",
            Self::ScanByTouch => "Scan calibration by touch",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartographerStepState {
    NotDone,
    Running,
    WaitingForHand,
    Done,
    Failed,
}

impl CartographerStepState {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotDone => "Not done",
            Self::Running => "Running",
            Self::WaitingForHand => "Waiting for you",
            Self::Done => "Done",
            Self::Failed => "Failed",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::NotDone => Tone::Quiet,
            Self::Running | Self::Done => Tone::Good,
            Self::WaitingForHand => Tone::Warning,
            Self::Failed => Tone::Danger,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartographerButton {
    pub label: String,
    pub spoken: String,
    pub action: Action,
    pub refusal: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CartographerStanding {
    pub tone: Tone,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartographerStep {
    pub kind: CartographerStepKind,
    pub title: &'static str,
    pub description: String,
    pub is_optional: bool,
    pub state: CartographerStepState,
    pub state_label: &'static str,
    pub tone: Tone,
    pub detail: Option<String>,
    pub button: CartographerButton,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartographerModel {
    pub name: String,
    pub is_loaded: bool,
    pub load: CartographerButton,
    pub remove: CartographerButton,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartographerModels {
    pub kind: CartographerKind,
    pub title: &'static str,
    pub loaded: Option<String>,
    pub loaded_note: Option<&'static str>,
    pub models: Vec<CartographerModel>,
    pub nothing_kept: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartographerUnsaved {
    pub words: String,
    pub save: CartographerButton,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartographerCalibration {
    pub is_old: bool,
    pub is_running: bool,
    pub model_name: String,
    pub model_problem: Option<String>,
    pub model_note: Option<&'static str>,
    pub standing: Option<CartographerStanding>,
    pub steps: Vec<CartographerStep>,
    pub scan_models: CartographerModels,
    pub touch_models: CartographerModels,
    pub unsaved: Option<CartographerUnsaved>,
    pub shared_refusal: Option<String>,
}

impl CartographerCalibration {
    pub const TITLE: &str = "Cartographer calibration";
    pub const SUBTITLE: &str = "Calibrate the probe in order, then save the configuration to keep \
                                the models across restarts.";
    pub const OPTIONAL_LABEL: &str = "Optional";
    pub const MODEL_FIELD_LABEL: &str = "Keep as model";
    pub const DEFAULT_MODEL: &str = CartographerDeed::DEFAULT_MODEL;
    pub const NON_DEFAULT_NOTE: &str = "Only default is loaded when Klipper starts.";
    pub const SCAN_MODELS_TITLE: &str = "Scan models";
    pub const TOUCH_MODELS_TITLE: &str = "Touch models";
    pub const LOADED_LABEL: &str = "Loaded";
    pub const NO_SCAN_MODELS: &str = "No scan model is kept yet.";
    pub const NO_TOUCH_MODELS: &str = "No touch model is kept yet.";
    pub const WAITING_FOR_HAND_DETAIL: &str = "Bring the nozzle to 0.1 mm above the bed using \
                                               Manual Z probe, then accept.";

    pub fn of(session: &Session) -> Option<Self> {
        Self::of_model(session, Self::DEFAULT_MODEL)
    }

    pub fn of_model(session: &Session, model: &str) -> Option<Self> {
        let known = session.known();
        let printer = known.printer;

        if Probe::of(printer) != Probe::Cartographer {
            return None;
        }

        let is_old = known.old_since.is_some();
        let track = session.cartographer_track();
        let is_running = track.is_active();
        let trimmed = model.trim();
        let effective_model = if trimmed.is_empty() {
            Self::DEFAULT_MODEL.to_owned()
        } else {
            trimmed.to_ascii_lowercase()
        };
        let model_problem = (!trimmed.is_empty())
            .then(|| {
                fit_model_name(trimmed)
                    .err()
                    .map(|reason| reason.to_string())
            })
            .flatten();

        let model_note = (model_problem.is_none() && effective_model != Self::DEFAULT_MODEL)
            .then_some(Self::NON_DEFAULT_NOTE);
        let limit = formatted_touch_limit(printer);

        let mut refusals = Vec::new();

        let steps = [
            CartographerStepKind::ScanByHand,
            CartographerStepKind::Touch,
            CartographerStepKind::ScanByTouch,
        ]
        .into_iter()
        .map(|kind| {
            let step = build_step(session, printer, kind, &effective_model, &limit);

            refusals.push(step.button.refusal.clone());
            step
        })
        .collect();

        let scan_models = build_models(
            session,
            printer,
            CartographerKind::Scan,
            Self::SCAN_MODELS_TITLE,
            Self::NO_SCAN_MODELS,
        );
        let touch_models = build_models(
            session,
            printer,
            CartographerKind::Touch,
            Self::TOUCH_MODELS_TITLE,
            Self::NO_TOUCH_MODELS,
        );
        let unsaved = (session.phase() == Phase::Live)
            .then(|| unsaved_models(session, printer))
            .flatten();

        Some(Self {
            is_old,
            is_running,
            model_name: effective_model,
            model_problem,
            model_note,
            standing: standing_of(track),
            steps,
            scan_models,
            touch_models,
            unsaved,
            shared_refusal: shared_reason(refusals),
        })
    }

    pub fn example_uncalibrated() -> Self {
        let no_touch = super::CartographerReason::NoTouchModel.to_string();

        Self {
            is_old: false,
            is_running: false,
            model_name: Self::DEFAULT_MODEL.to_owned(),
            model_problem: None,
            model_note: None,
            standing: None,
            steps: vec![
                example_step(
                    CartographerStepKind::ScanByHand,
                    CartographerStepState::NotDone,
                    None,
                    "Start scan calibration",
                    Action::Cartographer(CartographerDeed::CalibrateScanByHand {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    None,
                ),
                example_step(
                    CartographerStepKind::Touch,
                    CartographerStepState::NotDone,
                    None,
                    "Start touch calibration",
                    Action::Cartographer(CartographerDeed::CalibrateTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                        start: None,
                        max: None,
                    }),
                    None,
                ),
                example_step(
                    CartographerStepKind::ScanByTouch,
                    CartographerStepState::NotDone,
                    None,
                    "Refine scan by touch",
                    Action::Cartographer(CartographerDeed::CalibrateScanByTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    Some(no_touch),
                ),
            ],
            scan_models: example_models(CartographerKind::Scan, None, &[]),
            touch_models: example_models(CartographerKind::Touch, None, &[]),
            unsaved: None,
            shared_refusal: None,
        }
    }

    pub fn example_waiting_for_hand() -> Self {
        let manual = super::CartographerReason::ManualProbeActive.to_string();

        Self {
            is_old: false,
            is_running: true,
            model_name: Self::DEFAULT_MODEL.to_owned(),
            model_problem: None,
            model_note: None,
            standing: Some(CartographerStanding {
                tone: Tone::Warning,
                words: Self::WAITING_FOR_HAND_DETAIL.to_owned(),
            }),
            steps: vec![
                example_step(
                    CartographerStepKind::ScanByHand,
                    CartographerStepState::WaitingForHand,
                    Some(Self::WAITING_FOR_HAND_DETAIL.to_owned()),
                    "Start scan calibration",
                    Action::Cartographer(CartographerDeed::CalibrateScanByHand {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    Some(manual.clone()),
                ),
                example_step(
                    CartographerStepKind::Touch,
                    CartographerStepState::NotDone,
                    None,
                    "Start touch calibration",
                    Action::Cartographer(CartographerDeed::CalibrateTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                        start: None,
                        max: None,
                    }),
                    Some(manual.clone()),
                ),
                example_step(
                    CartographerStepKind::ScanByTouch,
                    CartographerStepState::NotDone,
                    None,
                    "Refine scan by touch",
                    Action::Cartographer(CartographerDeed::CalibrateScanByTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    Some(manual.clone()),
                ),
            ],
            scan_models: example_models(CartographerKind::Scan, None, &[]),
            touch_models: example_models(CartographerKind::Touch, None, &[]),
            unsaved: None,
            shared_refusal: Some(manual),
        }
    }

    pub fn example_running_touch() -> Self {
        let running = super::CartographerReason::CalibrationRunning.to_string();

        Self {
            is_old: false,
            is_running: true,
            model_name: Self::DEFAULT_MODEL.to_owned(),
            model_problem: None,
            model_note: None,
            standing: Some(CartographerStanding {
                tone: Tone::Good,
                words: "Threshold 1500 looks promising, verifying with 10 touch samples..."
                    .to_owned(),
            }),
            steps: vec![
                example_step(
                    CartographerStepKind::ScanByHand,
                    CartographerStepState::Done,
                    Some("Loaded: default".to_owned()),
                    "Recalibrate",
                    Action::Cartographer(CartographerDeed::CalibrateScanByHand {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    Some(running.clone()),
                ),
                example_step(
                    CartographerStepKind::Touch,
                    CartographerStepState::Running,
                    Some(
                        "Threshold 1500 looks promising, verifying with 10 touch samples..."
                            .to_owned(),
                    ),
                    "Start touch calibration",
                    Action::Cartographer(CartographerDeed::CalibrateTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                        start: None,
                        max: None,
                    }),
                    Some(running.clone()),
                ),
                example_step(
                    CartographerStepKind::ScanByTouch,
                    CartographerStepState::NotDone,
                    None,
                    "Refine scan by touch",
                    Action::Cartographer(CartographerDeed::CalibrateScanByTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    Some(running.clone()),
                ),
            ],
            scan_models: example_models(CartographerKind::Scan, Some("default"), &["default"]),
            touch_models: example_models(CartographerKind::Touch, None, &[]),
            unsaved: None,
            shared_refusal: Some(running),
        }
    }

    pub fn example_failed() -> Self {
        let no_touch = super::CartographerReason::NoTouchModel.to_string();
        let failed = "Failed to find reliable threshold in range 500-5000.";

        Self {
            is_old: false,
            is_running: false,
            model_name: Self::DEFAULT_MODEL.to_owned(),
            model_problem: None,
            model_note: None,
            standing: Some(CartographerStanding {
                tone: Tone::Danger,
                words: failed.to_owned(),
            }),
            steps: vec![
                example_step(
                    CartographerStepKind::ScanByHand,
                    CartographerStepState::Done,
                    Some("Loaded: default".to_owned()),
                    "Recalibrate",
                    Action::Cartographer(CartographerDeed::CalibrateScanByHand {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    None,
                ),
                example_step(
                    CartographerStepKind::Touch,
                    CartographerStepState::Failed,
                    Some(failed.to_owned()),
                    "Try 5000–7500",
                    Action::Cartographer(CartographerDeed::CalibrateTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                        start: Some(5000),
                        max: Some(7500),
                    }),
                    None,
                ),
                example_step(
                    CartographerStepKind::ScanByTouch,
                    CartographerStepState::NotDone,
                    None,
                    "Refine scan by touch",
                    Action::Cartographer(CartographerDeed::CalibrateScanByTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    Some(no_touch),
                ),
            ],
            scan_models: example_models(CartographerKind::Scan, Some("default"), &["default"]),
            touch_models: example_models(CartographerKind::Touch, None, &[]),
            unsaved: None,
            shared_refusal: None,
        }
    }

    pub fn example_ready_to_save() -> Self {
        Self {
            is_old: false,
            is_running: false,
            model_name: Self::DEFAULT_MODEL.to_owned(),
            model_problem: None,
            model_note: None,
            standing: None,
            steps: vec![
                example_step(
                    CartographerStepKind::ScanByHand,
                    CartographerStepState::Done,
                    Some("Loaded: default".to_owned()),
                    "Recalibrate",
                    Action::Cartographer(CartographerDeed::CalibrateScanByHand {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    None,
                ),
                example_step(
                    CartographerStepKind::Touch,
                    CartographerStepState::Done,
                    Some("Loaded: default".to_owned()),
                    "Recalibrate",
                    Action::Cartographer(CartographerDeed::CalibrateTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                        start: None,
                        max: None,
                    }),
                    None,
                ),
                example_step(
                    CartographerStepKind::ScanByTouch,
                    CartographerStepState::Done,
                    Some("Loaded: default".to_owned()),
                    "Recalibrate",
                    Action::Cartographer(CartographerDeed::CalibrateScanByTouch {
                        model: Self::DEFAULT_MODEL.to_owned(),
                    }),
                    None,
                ),
            ],
            scan_models: example_models(
                CartographerKind::Scan,
                Some("default"),
                &["default", "warm"],
            ),
            touch_models: example_models(CartographerKind::Touch, Some("default"), &["default"]),
            unsaved: Some(CartographerUnsaved {
                words: "A restart forgets scan model default, touch model default. Saving the \
                        configuration keeps them."
                    .to_owned(),
                save: CartographerButton {
                    label: Action::SaveConfig.label(),
                    spoken: "Save configuration and restart Klipper".to_owned(),
                    action: Action::SaveConfig,
                    refusal: None,
                },
            }),
            shared_refusal: None,
        }
    }
}

fn build_step(
    session: &Session,
    printer: &Printer,
    kind: CartographerStepKind,
    model: &str,
    limit: &str,
) -> CartographerStep {
    let track = session.cartographer_track();
    let carto = printer.cartographer();
    let retry = match track.outcome() {
        Some(CalibrationOutcome::Failed {
            step: CartographerStepKind::Touch,
            retry: Some(range),
            ..
        }) if kind == CartographerStepKind::Touch => Some(*range),
        _ => None,
    };

    let (state, detail) = step_state_and_detail(track, carto, kind);
    let deed = match kind {
        CartographerStepKind::ScanByHand => CartographerDeed::CalibrateScanByHand {
            model: model.to_owned(),
        },

        CartographerStepKind::Touch => CartographerDeed::CalibrateTouch {
            model: model.to_owned(),
            start: retry.map(|(start, _)| start),
            max: retry.map(|(_, max)| max),
        },

        CartographerStepKind::ScanByTouch => CartographerDeed::CalibrateScanByTouch {
            model: model.to_owned(),
        },
    };
    let action = Action::Cartographer(deed);
    let refusal = session.offer(&action).reason().map(ToString::to_string);
    let label = button_label(kind, state, retry);
    let spoken = format!("{label} ({})", kind.title());

    CartographerStep {
        kind,
        title: kind.title(),
        description: step_description(kind, limit),
        is_optional: kind.is_optional(),
        state,
        state_label: state.label(),
        tone: state.tone(),
        detail,
        button: CartographerButton {
            label,
            spoken,
            action,
            refusal,
        },
    }
}

fn step_state_and_detail(
    track: &super::CartographerTrack,
    carto: &tiller_protocol::objects::Cartographer,
    kind: CartographerStepKind,
) -> (CartographerStepState, Option<String>) {
    if let Some(active) = track.active()
        && active.step() == kind
    {
        return match active {
            ActiveCalibration::WaitingForHand { .. } => (
                CartographerStepState::WaitingForHand,
                Some(CartographerCalibration::WAITING_FOR_HAND_DETAIL.to_owned()),
            ),

            ActiveCalibration::StartingScanByHand { .. } => (
                CartographerStepState::Running,
                Some("Moving to the reference point…".to_owned()),
            ),

            ActiveCalibration::FinishingScanByHand { .. }
            | ActiveCalibration::ElsewhereScanFinishing { .. } => (
                CartographerStepState::Running,
                Some("Recording the scan model…".to_owned()),
            ),

            ActiveCalibration::Running { .. } | ActiveCalibration::ElsewhereTouch { .. } => (
                CartographerStepState::Running,
                active.progress().map(str::to_owned).or_else(|| {
                    Some(match kind {
                        CartographerStepKind::Touch => "Testing touch thresholds…".to_owned(),

                        CartographerStepKind::ScanByTouch => {
                            "Touching the bed and recording the scan model…".to_owned()
                        }

                        CartographerStepKind::ScanByHand => "Running scan calibration…".to_owned(),
                    })
                }),
            ),
        };
    }

    if let Some(outcome) = track.outcome() {
        match outcome {
            CalibrationOutcome::Failed { step, reason, .. } if *step == kind => {
                return (CartographerStepState::Failed, Some(reason.clone()));
            }

            CalibrationOutcome::Aborted { step } if *step == kind => {
                return (
                    CartographerStepState::Failed,
                    Some(
                        "Scan calibration was aborted. Z is no longer homed and no model was \
                         saved."
                            .to_owned(),
                    ),
                );
            }

            CalibrationOutcome::LeftInTheMiddle { step, reason } if *step == kind => {
                return (CartographerStepState::Failed, Some(reason.clone()));
            }

            CalibrationOutcome::LinkDropped { step } if *step == kind => {
                return (
                    CartographerStepState::Failed,
                    Some(format!(
                        "The connection dropped during {}. Reconnect to see where it stands.",
                        step.sentence_name().to_ascii_lowercase()
                    )),
                );
            }

            CalibrationOutcome::KlipperRestarted { step, state } if *step == kind => {
                return (
                    CartographerStepState::Failed,
                    Some(klipper_left_words(*step, *state)),
                );
            }

            _ => {}
        }
    }

    match kind {
        CartographerStepKind::ScanByHand => match carto.scan.current_model() {
            Some(name) => (CartographerStepState::Done, Some(loaded_detail(name))),
            None => (CartographerStepState::NotDone, None),
        },

        CartographerStepKind::Touch => match carto.touch.current_model() {
            Some(name) => (CartographerStepState::Done, Some(loaded_detail(name))),
            None => (CartographerStepState::NotDone, None),
        },

        CartographerStepKind::ScanByTouch => {
            if track.scan_by_touch_done()
                && let Some(name) = carto.scan.current_model()
            {
                (CartographerStepState::Done, Some(loaded_detail(name)))
            } else {
                (CartographerStepState::NotDone, None)
            }
        }
    }
}

fn loaded_detail(name: &str) -> String {
    if name == CartographerCalibration::DEFAULT_MODEL {
        format!("Loaded: {name}")
    } else {
        format!(
            "Loaded: {name}. {}",
            CartographerCalibration::NON_DEFAULT_NOTE
        )
    }
}

fn step_description(kind: CartographerStepKind, limit: &str) -> String {
    match kind {
        CartographerStepKind::ScanByHand => "Position the nozzle 0.1 mm above the bed with a \
                                             sheet of paper so Cartographer learns the scan curve."
            .to_owned(),

        CartographerStepKind::Touch => format!(
            "Taps the bed with the nozzle to find a reliable touch threshold. Keep the nozzle at \
             {limit} or below."
        ),

        CartographerStepKind::ScanByTouch => format!(
            "Refines the scan curve using the touch model instead of paper. Keep the nozzle at \
             {limit} or below."
        ),
    }
}

fn button_label(
    kind: CartographerStepKind,
    state: CartographerStepState,
    retry: Option<(u32, u32)>,
) -> String {
    if let Some((start, max)) = retry {
        return format!("Try {start}–{max}");
    }

    match state {
        CartographerStepState::Done => "Recalibrate".to_owned(),
        CartographerStepState::Failed => "Try again".to_owned(),

        CartographerStepState::NotDone
        | CartographerStepState::Running
        | CartographerStepState::WaitingForHand => match kind {
            CartographerStepKind::ScanByHand => "Start scan calibration".to_owned(),
            CartographerStepKind::Touch => "Start touch calibration".to_owned(),
            CartographerStepKind::ScanByTouch => "Refine scan by touch".to_owned(),
        },
    }
}

fn standing_of(track: &super::CartographerTrack) -> Option<CartographerStanding> {
    if let Some(active) = track.active() {
        return Some(match active {
            ActiveCalibration::WaitingForHand {
                started_elsewhere: true,
                ..
            } => CartographerStanding {
                tone: Tone::Warning,
                words: "A scan calibration started elsewhere is waiting for the manual Z probe."
                    .to_owned(),
            },

            ActiveCalibration::WaitingForHand { .. } => CartographerStanding {
                tone: Tone::Warning,
                words: CartographerCalibration::WAITING_FOR_HAND_DETAIL.to_owned(),
            },

            ActiveCalibration::StartingScanByHand { .. } => CartographerStanding {
                tone: Tone::Good,
                words: "Starting scan calibration…".to_owned(),
            },

            ActiveCalibration::FinishingScanByHand { .. } => CartographerStanding {
                tone: Tone::Good,
                words: "Recording the scan model…".to_owned(),
            },

            ActiveCalibration::ElsewhereScanFinishing { .. } => CartographerStanding {
                tone: Tone::Good,
                words: "A scan calibration started elsewhere is recording the model…".to_owned(),
            },

            ActiveCalibration::ElsewhereTouch { progress, .. } => CartographerStanding {
                tone: Tone::Good,
                words: progress.as_deref().map_or_else(
                    || "A touch calibration started elsewhere is running.".to_owned(),
                    |line| format!("Started elsewhere: {line}"),
                ),
            },

            ActiveCalibration::Running { step, progress, .. } => CartographerStanding {
                tone: Tone::Good,
                words: progress.as_deref().map_or_else(
                    || format!("{} is running…", step.sentence_name()),
                    str::to_owned,
                ),
            },
        });
    }

    let outcome = track.outcome()?;

    match outcome {
        CalibrationOutcome::Completed { .. } => None,

        CalibrationOutcome::Failed { reason, .. } => Some(CartographerStanding {
            tone: Tone::Danger,
            words: reason.clone(),
        }),

        CalibrationOutcome::Aborted { .. } => Some(CartographerStanding {
            tone: Tone::Warning,
            words: "Scan calibration was aborted. Z is no longer homed and no model was saved."
                .to_owned(),
        }),

        CalibrationOutcome::LeftInTheMiddle { reason, .. } => Some(CartographerStanding {
            tone: Tone::Warning,
            words: reason.clone(),
        }),

        CalibrationOutcome::LinkDropped { step } => Some(CartographerStanding {
            tone: Tone::Warning,
            words: format!(
                "The connection dropped during {}. Reconnect to see where it stands.",
                step.sentence_name().to_ascii_lowercase()
            ),
        }),

        CalibrationOutcome::KlipperRestarted { step, state } => Some(CartographerStanding {
            tone: Tone::Danger,
            words: klipper_left_words(*step, *state),
        }),
    }
}

fn klipper_left_words(step: CartographerStepKind, state: KlippyState) -> String {
    match state {
        KlippyState::Shutdown => format!(
            "Klipper shut down during {}. No model was saved.",
            step.sentence_name().to_ascii_lowercase()
        ),

        KlippyState::Error => format!(
            "Klipper entered an error state during {}. No model was saved.",
            step.sentence_name().to_ascii_lowercase()
        ),

        _ => format!(
            "Klipper restarted before {} finished. No model was saved.",
            step.sentence_name().to_ascii_lowercase()
        ),
    }
}

fn build_models(
    session: &Session,
    printer: &Printer,
    kind: CartographerKind,
    title: &'static str,
    none_words: &'static str,
) -> CartographerModels {
    let mode = match kind {
        CartographerKind::Scan => &printer.cartographer().scan,
        CartographerKind::Touch => &printer.cartographer().touch,
    };
    let loaded = mode.current_model().map(str::to_owned);
    let loaded_note = loaded
        .as_deref()
        .filter(|name| *name != CartographerCalibration::DEFAULT_MODEL)
        .map(|_| CartographerCalibration::NON_DEFAULT_NOTE);

    let models: Vec<CartographerModel> = mode
        .models()
        .into_iter()
        .map(|name| {
            let is_loaded = loaded.as_deref() == Some(name);
            let load_action = Action::Cartographer(CartographerDeed::LoadModel {
                kind,
                model: name.to_owned(),
            });
            let remove_action = Action::Cartographer(CartographerDeed::RemoveModel {
                kind,
                model: name.to_owned(),
            });

            CartographerModel {
                name: name.to_owned(),
                is_loaded,
                load: CartographerButton {
                    label: "Load".to_owned(),
                    spoken: format!("Load {} model {name}", kind.word()),
                    refusal: session
                        .offer(&load_action)
                        .reason()
                        .map(ToString::to_string),
                    action: load_action,
                },
                remove: CartographerButton {
                    label: "Remove".to_owned(),
                    spoken: format!("Remove {} model {name}", kind.word()),
                    refusal: session
                        .offer(&remove_action)
                        .reason()
                        .map(ToString::to_string),
                    action: remove_action,
                },
            }
        })
        .collect();

    CartographerModels {
        kind,
        title,
        loaded,
        loaded_note,
        nothing_kept: models.is_empty().then_some(none_words),
        models,
    }
}

fn unsaved_models(session: &Session, printer: &Printer) -> Option<CartographerUnsaved> {
    let configfile = printer.raw(CONFIGFILE)?;
    let is_pending = configfile
        .get("save_config_pending")
        .and_then(Value::as_bool)
        .unwrap_or_default();

    if !is_pending {
        return None;
    }

    let items = configfile
        .get("save_config_pending_items")
        .and_then(Value::as_object)?;

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut has_non_default = false;

    for (section, value) in items {
        let described = if let Some(name) = section.strip_prefix(SCAN_MODEL_PREFIX) {
            Some(("scan model", name))
        } else {
            section
                .strip_prefix(TOUCH_MODEL_PREFIX)
                .map(|name| ("touch model", name))
        };

        let Some((kind, name)) = described else {
            continue;
        };

        if value.is_null() {
            removed.push(format!("{kind} {name}"));
        } else {
            if name != CartographerCalibration::DEFAULT_MODEL {
                has_non_default = true;
            }

            added.push(format!("{kind} {name}"));
        }
    }

    if added.is_empty() && removed.is_empty() {
        return None;
    }

    let mut sentences = Vec::new();

    if !added.is_empty() {
        sentences.push(format!("A restart forgets {}.", added.join(", ")));
    }

    if !removed.is_empty() {
        sentences.push(format!("A restart brings back {}.", removed.join(", ")));
    }

    sentences.push("Saving the configuration keeps it as it is here.".to_owned());

    if has_non_default {
        sentences.push(CartographerCalibration::NON_DEFAULT_NOTE.to_owned());
    }

    let save_action = Action::SaveConfig;
    let refusal = session
        .offer(&save_action)
        .reason()
        .map(ToString::to_string);

    Some(CartographerUnsaved {
        words: sentences.join(" "),
        save: CartographerButton {
            label: save_action.label(),
            spoken: "Save configuration and restart Klipper".to_owned(),
            action: save_action,
            refusal,
        },
    })
}

fn example_step(
    kind: CartographerStepKind,
    state: CartographerStepState,
    detail: Option<String>,
    label: &str,
    action: Action,
    refusal: Option<String>,
) -> CartographerStep {
    CartographerStep {
        kind,
        title: kind.title(),
        description: step_description(kind, "150 °C"),
        is_optional: kind.is_optional(),
        state,
        state_label: state.label(),
        tone: state.tone(),
        detail,
        button: CartographerButton {
            label: label.to_owned(),
            spoken: format!("{label} ({})", kind.title()),
            action,
            refusal,
        },
    }
}

fn example_models(
    kind: CartographerKind,
    loaded: Option<&str>,
    names: &[&str],
) -> CartographerModels {
    let (title, none_words) = match kind {
        CartographerKind::Scan => (
            CartographerCalibration::SCAN_MODELS_TITLE,
            CartographerCalibration::NO_SCAN_MODELS,
        ),
        CartographerKind::Touch => (
            CartographerCalibration::TOUCH_MODELS_TITLE,
            CartographerCalibration::NO_TOUCH_MODELS,
        ),
    };
    let models: Vec<CartographerModel> = names
        .iter()
        .map(|name| {
            let is_loaded = loaded == Some(*name);
            let load_action = Action::Cartographer(CartographerDeed::LoadModel {
                kind,
                model: (*name).to_owned(),
            });
            let remove_action = Action::Cartographer(CartographerDeed::RemoveModel {
                kind,
                model: (*name).to_owned(),
            });

            CartographerModel {
                name: (*name).to_owned(),
                is_loaded,
                load: CartographerButton {
                    label: "Load".to_owned(),
                    spoken: format!("Load {} model {name}", kind.word()),
                    refusal: is_loaded.then(|| {
                        Reason::from(super::CartographerReason::AlreadyLoaded).to_string()
                    }),
                    action: load_action,
                },
                remove: CartographerButton {
                    label: "Remove".to_owned(),
                    spoken: format!("Remove {} model {name}", kind.word()),
                    refusal: None,
                    action: remove_action,
                },
            }
        })
        .collect();

    CartographerModels {
        kind,
        title,
        loaded: loaded.map(str::to_owned),
        loaded_note: loaded
            .filter(|name| *name != CartographerCalibration::DEFAULT_MODEL)
            .map(|_| CartographerCalibration::NON_DEFAULT_NOTE),
        nothing_kept: models.is_empty().then_some(none_words),
        models,
    }
}
