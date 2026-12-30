use std::time::Duration;

use tiller_protocol::{
    KlippyState,
    calls::server::{GcodeOrigin, StoredGcode},
};

use super::CartographerStepKind;
use crate::{Axis, CallError, CallId, Printer};

const TOUCH_QUIET: Duration = Duration::from_mins(10);
const SCAN_FINISH_QUIET: Duration = Duration::from_mins(2);
const KLIPPER_LEFT: &str = "Klippy Disconnected";

const MANUAL_TRIGGER_PREFIX: &str = "Triggering manual probe,";
const SCAN_SAVED_PREFIX: &str = "Scan model '";
const TOUCH_SAVED_PREFIX: &str = "Touch model '";
const SAVED_SUFFIX: &str = "' has been saved for the current session.";
const TOUCH_START_PREFIX: &str = "Starting touch calibration (";
const TOUCH_FAILED_PREFIX: &str = "Failed to find reliable threshold in range ";
const TOUCH_RETRY_COMMAND: &str = "CARTOGRAPHER_TOUCH_CALIBRATE ";
const MANUAL_PROBE_FAILED: &str = "Manual probe failed!";
const KLIPPER_STATE_PREFIX: &str = "// Klipper state: ";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CartographerTrack {
    active: Option<ActiveCalibration>,
    outcome: Option<CalibrationOutcome>,
    scan_by_touch_done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ActiveCalibration {
    StartingScanByHand {
        call: CallId,
        model: String,
        manual_probe_opened: bool,
        saved_model: Option<String>,
        failed_reason: Option<String>,
    },
    WaitingForHand {
        model: String,
        started_elsewhere: bool,
        seen_active: bool,
        manual_probe_failed: bool,
    },
    FinishingScanByHand {
        accept_call: CallId,
        model: String,
        saved_model: Option<String>,
        failed_reason: Option<String>,
    },
    Running {
        call: CallId,
        step: CartographerStepKind,
        model: String,
        progress: Option<String>,
        saved_model: Option<String>,
        failed_reason: Option<String>,
        retry: Option<(u32, u32)>,
    },
    ElsewhereTouch {
        heard_at: Duration,
        progress: Option<String>,
        failed_reason: Option<String>,
        retry: Option<(u32, u32)>,
    },
    ElsewhereScanFinishing {
        heard_at: Duration,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CalibrationOutcome {
    Completed {
        step: CartographerStepKind,
        model: String,
    },
    Failed {
        step: CartographerStepKind,
        reason: String,
        retry: Option<(u32, u32)>,
    },
    Aborted {
        step: CartographerStepKind,
    },
    LeftInTheMiddle {
        step: CartographerStepKind,
        reason: String,
    },
    LinkDropped {
        step: CartographerStepKind,
    },
    KlipperRestarted {
        step: CartographerStepKind,
        state: KlippyState,
    },
}

impl ActiveCalibration {
    pub fn step(&self) -> CartographerStepKind {
        match self {
            Self::StartingScanByHand { .. }
            | Self::WaitingForHand { .. }
            | Self::FinishingScanByHand { .. }
            | Self::ElsewhereScanFinishing { .. } => CartographerStepKind::ScanByHand,
            Self::Running { step, .. } => *step,
            Self::ElsewhereTouch { .. } => CartographerStepKind::Touch,
        }
    }

    pub fn is_elsewhere(&self) -> bool {
        matches!(
            self,
            Self::WaitingForHand {
                started_elsewhere: true,
                ..
            } | Self::ElsewhereTouch { .. }
                | Self::ElsewhereScanFinishing { .. }
        )
    }

    pub fn progress(&self) -> Option<&str> {
        match self {
            Self::Running { progress, .. } | Self::ElsewhereTouch { progress, .. } => {
                progress.as_deref()
            }

            _ => None,
        }
    }

    fn quiet_at(&self) -> Option<Duration> {
        match self {
            Self::ElsewhereTouch { heard_at, .. } => Some(*heard_at + TOUCH_QUIET),
            Self::ElsewhereScanFinishing { heard_at } => Some(*heard_at + SCAN_FINISH_QUIET),
            _ => None,
        }
    }
}

impl CartographerTrack {
    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn active(&self) -> Option<&ActiveCalibration> {
        self.active.as_ref()
    }

    pub fn outcome(&self) -> Option<&CalibrationOutcome> {
        self.outcome.as_ref()
    }

    pub fn scan_by_touch_done(&self) -> bool {
        self.scan_by_touch_done
    }

    pub fn started(&mut self, step: CartographerStepKind, model: String, call: CallId) {
        self.outcome = None;
        self.active = Some(match step {
            CartographerStepKind::ScanByHand => ActiveCalibration::StartingScanByHand {
                call,
                model,
                manual_probe_opened: false,
                saved_model: None,
                failed_reason: None,
            },

            CartographerStepKind::Touch | CartographerStepKind::ScanByTouch => {
                ActiveCalibration::Running {
                    call,
                    step,
                    model,
                    progress: None,
                    saved_model: None,
                    failed_reason: None,
                    retry: None,
                }
            }
        });
    }

    pub fn accepted_by_hand(&mut self, accept_call: CallId) -> bool {
        let Some(ActiveCalibration::WaitingForHand { model, .. }) = self.active.take() else {
            return false;
        };

        self.active = Some(ActiveCalibration::FinishingScanByHand {
            accept_call,
            model,
            saved_model: None,
            failed_reason: None,
        });
        true
    }

    pub fn aborted_by_hand(&mut self) -> bool {
        if !matches!(self.active, Some(ActiveCalibration::WaitingForHand { .. })) {
            return false;
        }

        self.active = None;
        self.outcome = Some(CalibrationOutcome::Aborted {
            step: CartographerStepKind::ScanByHand,
        });
        true
    }

    pub fn settled(
        &mut self,
        call: CallId,
        problem: Option<&CallError>,
        printer: &Printer,
    ) -> bool {
        if !self.owns_call(call) {
            return false;
        }

        let Some(active) = self.active.take() else {
            return false;
        };
        let step = active.step();

        if let Some(error) = problem {
            self.outcome = Some(outcome_of_error(step, error));
            return true;
        }

        self.settle_ok(active, printer);
        true
    }

    fn owns_call(&self, call: CallId) -> bool {
        match &self.active {
            Some(
                ActiveCalibration::StartingScanByHand { call: own, .. }
                | ActiveCalibration::Running { call: own, .. },
            ) => *own == call,

            Some(ActiveCalibration::FinishingScanByHand { accept_call, .. }) => {
                *accept_call == call
            }

            _ => false,
        }
    }

    fn settle_ok(&mut self, active: ActiveCalibration, printer: &Printer) {
        match active {
            ActiveCalibration::StartingScanByHand {
                model,
                manual_probe_opened,
                saved_model,
                failed_reason,
                ..
            } => {
                if let Some(saved) = saved_model {
                    self.outcome = Some(CalibrationOutcome::Completed {
                        step: CartographerStepKind::ScanByHand,
                        model: saved,
                    });
                } else if let Some(reason) = failed_reason {
                    self.outcome = Some(CalibrationOutcome::Failed {
                        step: CartographerStepKind::ScanByHand,
                        reason,
                        retry: None,
                    });
                } else if manual_probe_opened || printer.manual_probe().is_active {
                    self.active = Some(ActiveCalibration::WaitingForHand {
                        model,
                        started_elsewhere: false,
                        seen_active: printer.manual_probe().is_active,
                        manual_probe_failed: false,
                    });
                } else {
                    self.outcome = Some(CalibrationOutcome::LeftInTheMiddle {
                        step: CartographerStepKind::ScanByHand,
                        reason: "The calibration command returned without opening the manual Z \
                                 probe or saving a scan model."
                            .to_owned(),
                    });
                }
            }

            ActiveCalibration::FinishingScanByHand {
                saved_model,
                failed_reason,
                ..
            } => {
                if let Some(saved) = saved_model {
                    self.outcome = Some(CalibrationOutcome::Completed {
                        step: CartographerStepKind::ScanByHand,
                        model: saved,
                    });
                } else if let Some(reason) = failed_reason {
                    self.outcome = Some(CalibrationOutcome::Failed {
                        step: CartographerStepKind::ScanByHand,
                        reason,
                        retry: None,
                    });
                } else {
                    self.outcome = Some(CalibrationOutcome::LeftInTheMiddle {
                        step: CartographerStepKind::ScanByHand,
                        reason: "Scan calibration ended before a model was saved.".to_owned(),
                    });
                }
            }

            ActiveCalibration::Running {
                step,
                saved_model,
                failed_reason,
                retry,
                ..
            } => {
                if let Some(reason) = failed_reason {
                    self.outcome = Some(CalibrationOutcome::Failed {
                        step,
                        reason,
                        retry,
                    });
                } else if let Some(saved) = saved_model {
                    if step == CartographerStepKind::ScanByTouch {
                        self.scan_by_touch_done = true;
                    }

                    self.outcome = Some(CalibrationOutcome::Completed { step, model: saved });
                } else {
                    self.outcome = Some(CalibrationOutcome::LeftInTheMiddle {
                        step,
                        reason: format!("{} ended without saving a model.", step.sentence_name()),
                    });
                }
            }

            _ => {}
        }
    }

    pub fn heard(&mut self, now: Duration, raw: &str, printer: &Printer) -> bool {
        let cleaned = strip_command_links(raw);
        let mut changed = false;

        for line in cleaned.lines() {
            let line = line.trim();

            if !line.is_empty() && self.heard_line(now, line, printer) {
                changed = true;
            }
        }

        if let Some(ActiveCalibration::ElsewhereTouch {
            failed_reason: Some(_),
            ..
        }) = &self.active
            && let Some(ActiveCalibration::ElsewhereTouch {
                failed_reason: Some(reason),
                retry,
                ..
            }) = self.active.take()
        {
            self.outcome = Some(CalibrationOutcome::Failed {
                step: CartographerStepKind::Touch,
                reason,
                retry,
            });
            changed = true;
        }

        changed
    }

    pub fn follow(&mut self, now: Duration, printer: &Printer) -> bool {
        let is_active = printer.manual_probe().is_active;

        match &mut self.active {
            Some(ActiveCalibration::StartingScanByHand {
                manual_probe_opened,
                ..
            }) => {
                if is_active && !*manual_probe_opened {
                    *manual_probe_opened = true;
                    return true;
                }

                false
            }

            Some(ActiveCalibration::WaitingForHand {
                started_elsewhere,
                seen_active,
                manual_probe_failed,
                ..
            }) => {
                if is_active {
                    if !*seen_active {
                        *seen_active = true;
                        return true;
                    }

                    return false;
                }

                if !*seen_active {
                    return false;
                }

                let was_elsewhere = *started_elsewhere;
                let failed = *manual_probe_failed;

                self.active = None;

                if failed {
                    self.outcome = Some(CalibrationOutcome::Failed {
                        step: CartographerStepKind::ScanByHand,
                        reason: "Manual probe failed. Move the nozzle with TESTZ before accepting."
                            .to_owned(),
                        retry: None,
                    });
                } else if was_elsewhere && Axis::Z.is_homed(printer) {
                    self.active = Some(ActiveCalibration::ElsewhereScanFinishing { heard_at: now });
                } else if !Axis::Z.is_homed(printer) {
                    self.outcome = Some(CalibrationOutcome::Aborted {
                        step: CartographerStepKind::ScanByHand,
                    });
                } else {
                    self.outcome = Some(CalibrationOutcome::LeftInTheMiddle {
                        step: CartographerStepKind::ScanByHand,
                        reason: "Scan calibration was left before a model was saved.".to_owned(),
                    });
                }

                true
            }

            _ => false,
        }
    }

    pub fn read_history(
        &mut self,
        now: Duration,
        stored: &[StoredGcode],
        printer: &Printer,
    ) -> bool {
        if self
            .active
            .as_ref()
            .is_some_and(|active| !active.is_elsewhere())
        {
            return false;
        }

        let mut replay = Self::default();

        for StoredGcode {
            message,
            time,
            origin,
        } in stored
        {
            if *origin != GcodeOrigin::Response {
                continue;
            }

            let at = Duration::try_from_secs_f64(*time)
                .unwrap_or_default()
                .min(now);

            replay.heard(at, message, printer);
        }

        replay.falls_quiet(now);

        if let Some(ActiveCalibration::WaitingForHand { .. }) = &replay.active
            && !printer.manual_probe().is_active
        {
            replay.active = None;
        }

        if let Some(active) = replay.active {
            let changed = self.active.as_ref() != Some(&active);

            self.active = Some(active);
            self.outcome = None;
            return changed;
        }

        if let Some(CalibrationOutcome::LinkDropped { step }) = &self.outcome
            && let Some(CalibrationOutcome::Completed {
                step: done_step,
                model,
            }) = replay.outcome
            && *step == done_step
        {
            self.outcome = Some(CalibrationOutcome::Completed {
                step: done_step,
                model,
            });
            return true;
        }

        false
    }

    pub fn link_dropped(&mut self) -> bool {
        let Some(active) = self.active.take() else {
            return false;
        };

        self.outcome = Some(CalibrationOutcome::LinkDropped {
            step: active.step(),
        });
        true
    }

    pub fn klipper_left(&mut self, state: KlippyState) -> bool {
        let Some(active) = self.active.take() else {
            return false;
        };

        self.outcome = Some(CalibrationOutcome::KlipperRestarted {
            step: active.step(),
            state,
        });
        true
    }

    pub fn quiet_at(&self) -> Option<Duration> {
        self.active.as_ref().and_then(ActiveCalibration::quiet_at)
    }

    pub fn falls_quiet(&mut self, now: Duration) -> bool {
        if self.quiet_at().is_none_or(|at| now < at) {
            return false;
        }

        let Some(active) = self.active.take() else {
            return false;
        };
        let step = active.step();

        self.outcome = Some(CalibrationOutcome::LeftInTheMiddle {
            step,
            reason: format!(
                "{} stopped reporting before a model was saved.",
                step.sentence_name()
            ),
        });
        true
    }

    fn heard_line(&mut self, now: Duration, line: &str, printer: &Printer) -> bool {
        if line.starts_with(KLIPPER_STATE_PREFIX) {
            if self
                .active
                .as_ref()
                .is_some_and(ActiveCalibration::is_elsewhere)
            {
                self.active = None;
                return true;
            }

            return false;
        }

        if line.starts_with(MANUAL_TRIGGER_PREFIX) {
            return self.heard_manual_trigger(printer);
        }

        if let Some(model) = saved_model_name(line, SCAN_SAVED_PREFIX) {
            return self.heard_scan_saved(model);
        }

        if line.starts_with(TOUCH_START_PREFIX) {
            return self.heard_touch_start(now, line);
        }

        if is_touch_progress_line(line) {
            return self.heard_touch_progress(now, line);
        }

        if let Some(model) = saved_model_name(line, TOUCH_SAVED_PREFIX) {
            return self.heard_touch_saved(model);
        }

        if line.starts_with(TOUCH_FAILED_PREFIX) {
            return self.heard_touch_failed(line);
        }

        if let Some(range) = parse_touch_retry(line) {
            return self.heard_touch_retry(range);
        }

        self.heard_error_or_manual_failure(line)
    }

    fn heard_manual_trigger(&mut self, printer: &Printer) -> bool {
        match &mut self.active {
            Some(ActiveCalibration::StartingScanByHand {
                manual_probe_opened,
                ..
            }) => {
                *manual_probe_opened = true;
                true
            }

            None => {
                let started_elsewhere = !matches!(
                    self.outcome,
                    Some(CalibrationOutcome::LeftInTheMiddle {
                        step: CartographerStepKind::ScanByHand,
                        ..
                    })
                );

                self.outcome = None;
                self.active = Some(ActiveCalibration::WaitingForHand {
                    model: String::new(),
                    started_elsewhere,
                    seen_active: printer.manual_probe().is_active,
                    manual_probe_failed: false,
                });
                true
            }

            _ => false,
        }
    }

    fn heard_scan_saved(&mut self, model: String) -> bool {
        match &mut self.active {
            Some(
                ActiveCalibration::StartingScanByHand { saved_model, .. }
                | ActiveCalibration::FinishingScanByHand { saved_model, .. }
                | ActiveCalibration::Running {
                    step: CartographerStepKind::ScanByTouch,
                    saved_model,
                    ..
                },
            ) => {
                *saved_model = Some(model);
                true
            }

            Some(
                ActiveCalibration::WaitingForHand { .. }
                | ActiveCalibration::ElsewhereScanFinishing { .. },
            ) => {
                self.active = None;
                self.outcome = Some(CalibrationOutcome::Completed {
                    step: CartographerStepKind::ScanByHand,
                    model,
                });
                true
            }

            None => match self.outcome {
                Some(CalibrationOutcome::LeftInTheMiddle {
                    step:
                        step @ (CartographerStepKind::ScanByHand | CartographerStepKind::ScanByTouch),
                    ..
                }) => {
                    if step == CartographerStepKind::ScanByTouch {
                        self.scan_by_touch_done = true;
                    }

                    self.outcome = Some(CalibrationOutcome::Completed { step, model });
                    true
                }

                _ => false,
            },

            _ => false,
        }
    }

    fn heard_touch_start(&mut self, now: Duration, line: &str) -> bool {
        match &mut self.active {
            Some(ActiveCalibration::Running {
                step: CartographerStepKind::Touch,
                progress,
                ..
            }) => {
                *progress = Some(line.to_owned());
                true
            }

            None => {
                self.outcome = None;
                self.active = Some(ActiveCalibration::ElsewhereTouch {
                    heard_at: now,
                    progress: Some(line.to_owned()),
                    failed_reason: None,
                    retry: None,
                });
                true
            }

            _ => false,
        }
    }

    fn heard_touch_progress(&mut self, now: Duration, line: &str) -> bool {
        match &mut self.active {
            Some(ActiveCalibration::Running {
                step: CartographerStepKind::Touch,
                progress,
                ..
            }) => {
                *progress = Some(line.to_owned());
                true
            }

            Some(ActiveCalibration::ElsewhereTouch {
                heard_at, progress, ..
            }) => {
                *heard_at = now;
                *progress = Some(line.to_owned());
                true
            }

            _ => false,
        }
    }

    fn heard_touch_saved(&mut self, model: String) -> bool {
        match &mut self.active {
            Some(ActiveCalibration::Running {
                step: CartographerStepKind::Touch,
                saved_model,
                ..
            }) => {
                *saved_model = Some(model);
                true
            }

            Some(ActiveCalibration::ElsewhereTouch { .. }) => {
                self.active = None;
                self.outcome = Some(CalibrationOutcome::Completed {
                    step: CartographerStepKind::Touch,
                    model,
                });
                true
            }

            None => {
                if matches!(
                    self.outcome,
                    Some(CalibrationOutcome::LeftInTheMiddle {
                        step: CartographerStepKind::Touch,
                        ..
                    })
                ) {
                    self.outcome = Some(CalibrationOutcome::Completed {
                        step: CartographerStepKind::Touch,
                        model,
                    });
                    return true;
                }

                false
            }

            _ => false,
        }
    }

    fn heard_touch_failed(&mut self, line: &str) -> bool {
        match &mut self.active {
            Some(
                ActiveCalibration::Running {
                    step: CartographerStepKind::Touch,
                    failed_reason,
                    ..
                }
                | ActiveCalibration::ElsewhereTouch { failed_reason, .. },
            ) => {
                *failed_reason = Some(line.to_owned());
                true
            }

            None => {
                if matches!(
                    self.outcome,
                    Some(CalibrationOutcome::LeftInTheMiddle {
                        step: CartographerStepKind::Touch,
                        ..
                    })
                ) {
                    self.outcome = Some(CalibrationOutcome::Failed {
                        step: CartographerStepKind::Touch,
                        reason: line.to_owned(),
                        retry: None,
                    });
                    return true;
                }

                false
            }

            _ => false,
        }
    }

    fn heard_touch_retry(&mut self, range: (u32, u32)) -> bool {
        match &mut self.active {
            Some(
                ActiveCalibration::Running {
                    step: CartographerStepKind::Touch,
                    retry,
                    ..
                }
                | ActiveCalibration::ElsewhereTouch { retry, .. },
            ) => {
                *retry = Some(range);
                true
            }

            None => {
                if let Some(CalibrationOutcome::Failed {
                    step: CartographerStepKind::Touch,
                    retry,
                    ..
                }) = &mut self.outcome
                    && retry.is_none()
                {
                    *retry = Some(range);
                    return true;
                }

                false
            }

            _ => false,
        }
    }

    fn heard_error_or_manual_failure(&mut self, line: &str) -> bool {
        let stripped_prefix = line
            .strip_prefix("// ")
            .or_else(|| line.strip_prefix("!! "))
            .unwrap_or(line);

        if stripped_prefix.starts_with(MANUAL_PROBE_FAILED) {
            return match &mut self.active {
                Some(ActiveCalibration::FinishingScanByHand { failed_reason, .. }) => {
                    *failed_reason = Some(stripped_prefix.to_owned());
                    true
                }

                Some(ActiveCalibration::WaitingForHand {
                    manual_probe_failed,
                    ..
                }) => {
                    *manual_probe_failed = true;
                    true
                }

                _ => false,
            };
        }

        let Some(error) = line.strip_prefix("!! ").map(str::trim) else {
            return false;
        };

        if error.is_empty() {
            return false;
        }

        match &mut self.active {
            Some(
                ActiveCalibration::StartingScanByHand { failed_reason, .. }
                | ActiveCalibration::FinishingScanByHand { failed_reason, .. }
                | ActiveCalibration::Running { failed_reason, .. },
            ) => {
                if failed_reason.is_none() {
                    *failed_reason = Some(error.to_owned());
                    return true;
                }

                false
            }

            Some(
                ActiveCalibration::ElsewhereTouch { .. }
                | ActiveCalibration::ElsewhereScanFinishing { .. }
                | ActiveCalibration::WaitingForHand { .. },
            ) => {
                let step = self
                    .active
                    .take()
                    .map_or(CartographerStepKind::ScanByHand, |active| active.step());

                self.outcome = Some(CalibrationOutcome::Failed {
                    step,
                    reason: error.to_owned(),
                    retry: None,
                });
                true
            }

            None => false,
        }
    }
}

fn outcome_of_error(step: CartographerStepKind, error: &CallError) -> CalibrationOutcome {
    match error {
        CallError::Lost => CalibrationOutcome::LinkDropped { step },

        CallError::Refused(rpc) if rpc.message == KLIPPER_LEFT => {
            CalibrationOutcome::KlipperRestarted {
                step,
                state: KlippyState::Disconnected,
            }
        }

        CallError::Refused(rpc) => CalibrationOutcome::Failed {
            step,
            reason: clean_error(&rpc.message),
            retry: None,
        },

        CallError::Unexpected { .. } => CalibrationOutcome::Failed {
            step,
            reason: error.to_string(),
            retry: None,
        },
    }
}

fn strip_command_links(text: &str) -> String {
    text.replace("<a class=\"command\">", "")
        .replace("</a>", "")
}

fn clean_error(message: &str) -> String {
    strip_command_links(message).trim().to_owned()
}

fn saved_model_name(line: &str, prefix: &str) -> Option<String> {
    let rest = line.strip_prefix(prefix)?;
    let name = rest.strip_suffix(SAVED_SUFFIX)?;

    (!name.is_empty()).then(|| name.to_owned())
}

fn is_touch_progress_line(line: &str) -> bool {
    line.starts_with("Screening ")
        || (line.starts_with("Threshold ")
            && (line.contains("looks promising") || line.contains("verified:")))
        || line.starts_with("Calibration complete:")
}

fn parse_touch_retry(line: &str) -> Option<(u32, u32)> {
    let rest = line.strip_prefix(TOUCH_RETRY_COMMAND)?;
    let mut start = None;
    let mut max = None;

    for token in rest.split_whitespace() {
        if let Some(value) = token.strip_prefix("START=") {
            start = value.parse().ok();
        } else if let Some(value) = token.strip_prefix("MAX=") {
            max = value.parse().ok();
        }
    }

    start.zip(max)
}
