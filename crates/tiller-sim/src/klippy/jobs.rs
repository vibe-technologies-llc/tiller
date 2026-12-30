use std::{collections::VecDeque, time::Duration};

use serde_json::{Map, Value, json};
use tiller_protocol::objects::JobState;

use super::{Departure, Event, Klippy};
use crate::{
    cartographer::{
        DEFAULT_TOUCH_MAX_NOISY_SAMPLES, DEFAULT_TOUCH_RETRACT_DISTANCE, DEFAULT_TOUCH_Z_OFFSET,
        LIFT_SPEED, SCAN_SWEEP_DWELL, SCAN_SWEEP_END_Z, SCAN_SWEEP_HIGH_Z, SCAN_SWEEP_LOW_Z,
        SCAN_SWEEP_SPEED, ScanModel, TouchCalibration, TouchModel, ZERO_REFERENCE_POSITION,
        format_speed, next_step, scan_model_section, suggested_next_max, touch_model_section,
    },
    connection::ConnectionId,
    heater::HeaterName,
    mesh::Grid,
    plant::SimProbe,
    position::Axis,
    refusal::Refusal,
};

const LOOKAHEAD: Duration = Duration::from_secs(1);
const TEMPERATURE_REPORT: Duration = Duration::from_secs(1);
const RUNOUT_PAUSE_DELAY: Duration = Duration::from_millis(500);

const PROBING_HEIGHT: f64 = 5.0;
const PROBING_TRAVEL_SPEED: f64 = 50.0;
const PROBING_SPEED: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Asker {
    Nobody,
    SdCard,
    Request { connection: ConnectionId, id: Value },
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    Line(String),
    SeekEndstop(Axis),
    FoundEndstop(Axis),
    Probe([f64; 2]),
    Probed([f64; 2]),
    FinishMesh { grid: Grid, profile: Option<String> },
    CartographerScanSweepUp { model: String },
    CartographerScanSweepDown,
    CartographerScanSweepFinish { model: String },
    CartographerTouchScreen(TouchCalibration),
    CartographerTouchFinish(TouchCalibration),
    CartographerTouchHomeFinish { z_was_homed: bool },
    QueryEndstops,
    Leave(Departure),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Wait {
    Lookahead,
    Motion,
    Heater {
        heater: HeaterName,
        next_look: Duration,
    },
}

pub(super) type Outcome = Result<Option<Wait>, Refusal>;

pub(super) const DONE: Outcome = Ok(None);

#[derive(Debug)]
pub(super) struct Job {
    pub asker: Asker,
    pub answer: Value,
    pub steps: VecDeque<Step>,
    wait: Option<Wait>,
}

impl Job {
    fn new(asker: Asker, steps: impl IntoIterator<Item = Step>) -> Self {
        Self {
            asker,
            answer: json!({}),
            steps: steps.into_iter().collect(),
            wait: None,
        }
    }

    pub fn run_next<I>(&mut self, steps: I)
    where
        I: IntoIterator<Item = Step, IntoIter: DoubleEndedIterator>,
    {
        for step in steps.into_iter().rev() {
            self.steps.push_front(step);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Jobs {
    running: Option<Job>,
    waiting: VecDeque<Job>,
    runout_pause: Option<Duration>,
    leaving: Option<Departure>,
    has_left: bool,
}

impl Jobs {
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }
}

impl Klippy {
    pub fn run_script(&mut self, script: &str, asker: Asker) {
        self.jobs.waiting.push_back(Job::new(asker, lines(script)));
    }

    pub fn query_endstops(&mut self, asker: Asker) {
        self.jobs
            .waiting
            .push_back(Job::new(asker, [Step::QueryEndstops]));
    }

    pub fn wakes_at(&self) -> Option<Duration> {
        let remaining = self.toolhead.motion.remaining();
        let wait = self.jobs.running.as_ref().and_then(|job| job.wait);
        let job_wakes = wait.map(|wait| match wait {
            Wait::Lookahead => self.now + remaining.saturating_sub(LOOKAHEAD),
            Wait::Motion => self.now + remaining,
            Wait::Heater { next_look, .. } => next_look,
        });

        job_wakes.into_iter().chain(self.jobs.runout_pause).min()
    }

    pub fn settle(&mut self) {
        if self
            .jobs
            .runout_pause
            .take_if(|moment| *moment <= self.now)
            .is_some()
        {
            self.run_script("PAUSE\nM400", Asker::Nobody);
        }

        while !self.jobs.has_left {
            let Some(mut job) = self.next_job() else {
                return;
            };

            if let Some(wait) = job.wait.take()
                && let Some(wait) = self.keep_waiting(wait)
            {
                job.wait = Some(wait);
                self.jobs.running = Some(job);
                return;
            }

            let Some(step) = job.steps.pop_front() else {
                self.finish(job, Ok(()));
                continue;
            };

            match self.perform(step, &mut job) {
                Ok(wait) => {
                    job.wait = wait;
                    self.jobs.running = Some(job);
                }

                Err(refusal) => self.finish(job, Err(refusal)),
            }
        }
    }

    pub(super) fn pause_soon(&mut self) {
        self.jobs.runout_pause = Some(self.now + RUNOUT_PAUSE_DELAY);
    }

    pub(super) fn stop_sd(&mut self) {
        self.sd.stop();

        if self.sd.has_file() {
            self.stats.pause(self.now);
        } else {
            self.stats.finish(JobState::Complete, "", self.now);
        }
    }

    pub(super) fn wait_for_heater(&self, heater: HeaterName) -> Wait {
        Wait::Heater {
            heater,
            next_look: self.now,
        }
    }

    fn next_job(&mut self) -> Option<Job> {
        self.jobs
            .running
            .take()
            .or_else(|| self.jobs.waiting.pop_front())
            .or_else(|| self.next_line_of_file())
    }

    fn next_line_of_file(&mut self) -> Option<Job> {
        if !self.sd.is_active() {
            return None;
        }

        if self.sd.must_pause() {
            self.stop_sd();
            return None;
        }

        let line = self.sd.next_line();

        if line.is_none() {
            self.sd.close();
            self.respond("Done printing file");
            self.stop_sd();
        }

        line.map(|line| Job::new(Asker::SdCard, [Step::Line(line)]))
    }

    fn keep_waiting(&mut self, wait: Wait) -> Option<Wait> {
        if !self.is_ready() {
            return None;
        }

        match wait {
            Wait::Lookahead => (self.toolhead.motion.remaining() > LOOKAHEAD).then_some(wait),
            Wait::Motion => self.toolhead.motion.is_moving().then_some(wait),
            Wait::Heater { next_look, .. } if self.now < next_look => Some(wait),

            Wait::Heater { heater, .. } => {
                if self.heater(heater).is_settled() {
                    return None;
                }

                self.idle.note_motion(self.now);
                self.report_temperatures();

                Some(Wait::Heater {
                    heater,
                    next_look: self.now + TEMPERATURE_REPORT,
                })
            }
        }
    }

    fn perform(&mut self, step: Step, job: &mut Job) -> Outcome {
        match step {
            Step::Line(line) => self.execute(&line, job),

            Step::SeekEndstop(axis) => {
                if axis == Axis::Z
                    && self.probe == SimProbe::Cartographer
                    && !self.cartographer.has_scan_model()
                {
                    return Err(Refusal::CartographerModelNotLoaded { kind: "Scan" });
                }

                self.toolhead.seek_endstop(axis);
                self.idle.note_motion(self.now);
                Ok(Some(Wait::Motion))
            }

            Step::FoundEndstop(axis) => {
                if !self.is_ready() {
                    return Err(Refusal::HomingInterrupted);
                }

                self.toolhead.note_homed(axis);
                self.forget_last_move();
                self.moves.note_homed(axis.index());
                DONE
            }

            Step::Probe([x, y]) => {
                let height = self.mesh.height_at([x, y]);

                self.probe_move([None, None, Some(PROBING_HEIGHT)], PROBING_SPEED)?;
                self.probe_move([Some(x), Some(y), None], PROBING_TRAVEL_SPEED)?;
                self.probe_move([None, None, Some(height)], PROBING_SPEED)?;
                Ok(Some(Wait::Motion))
            }

            Step::Probed([x, y]) => {
                if !self.is_ready() {
                    return Err(Refusal::ProbingInterrupted);
                }

                let height = self.mesh.height_at([x, y]);

                self.respond_info(&format!(
                    "probe: at {x:.3},{y:.3} bed will contact at z={height:.6}"
                ));
                DONE
            }

            Step::FinishMesh { grid, profile } => {
                self.probe_move([None, None, Some(PROBING_HEIGHT)], PROBING_SPEED)?;
                self.mesh
                    .change()
                    .finish_calibration(grid, profile.as_deref());
                self.respond_info("Mesh Bed Leveling Complete");

                if let Some(profile) = profile {
                    self.save_mesh(&profile);
                }

                DONE
            }

            Step::CartographerScanSweepUp { .. } => {
                if !self.is_ready() {
                    return Err(Refusal::ProbingInterrupted);
                }

                self.probe_move([None, None, Some(SCAN_SWEEP_HIGH_Z)], LIFT_SPEED)?;
                Ok(Some(Wait::Motion))
            }

            Step::CartographerScanSweepDown => {
                if !self.is_ready() {
                    return Err(Refusal::ProbingInterrupted);
                }

                self.toolhead.dwell(SCAN_SWEEP_DWELL);
                self.probe_move([None, None, Some(SCAN_SWEEP_LOW_Z)], SCAN_SWEEP_SPEED)?;
                self.toolhead.dwell(SCAN_SWEEP_DWELL);
                Ok(Some(Wait::Motion))
            }

            Step::CartographerScanSweepFinish { model } => {
                self.finish_cartographer_scan_sweep(&model)
            }

            Step::CartographerTouchScreen(calibration) => {
                self.run_cartographer_touch_screen(&calibration)
            }

            Step::CartographerTouchFinish(calibration) => {
                self.finish_cartographer_touch(&calibration)
            }

            Step::CartographerTouchHomeFinish { z_was_homed } => {
                self.finish_cartographer_touch_home(z_was_homed)
            }

            Step::QueryEndstops => {
                job.answer = self.read_endstops();
                DONE
            }

            Step::Leave(departure) => {
                job.steps.clear();
                self.jobs.leaving = Some(departure);
                DONE
            }
        }
    }

    fn finish_cartographer_scan_sweep(&mut self, model: &str) -> Outcome {
        if !self.is_ready() {
            return Err(Refusal::ProbingInterrupted);
        }

        self.probe_move([None, None, Some(SCAN_SWEEP_END_Z)], LIFT_SPEED)?;

        let fitted = ScanModel::default();
        let written = fitted.written_options();

        self.config
            .change()
            .change(scan_model_section(model), Some(written));
        self.cartographer.change().save_scan_model(model, fitted);
        self.respond(format!(
            "Scan model '{model}' has been saved for the current session.\n\
             The <a class=\"command\">SAVE_CONFIG</a> command will update the printer config file and restart the printer."
        ));
        DONE
    }

    fn run_cartographer_touch_screen(&mut self, calibration: &TouchCalibration) -> Outcome {
        if !self.is_ready() {
            if !calibration.z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            return Err(Refusal::ProbingInterrupted);
        }

        if let Err(refusal) = self.check_cartographer_touch_temperature() {
            if !calibration.z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            return Err(refusal);
        }

        let current_z = self.toolhead.commanded()[2];
        let top_z = current_z.max(DEFAULT_TOUCH_RETRACT_DISTANCE);
        let contact_z = (top_z - DEFAULT_TOUCH_RETRACT_DISTANCE).max(0.0);

        if current_z < DEFAULT_TOUCH_RETRACT_DISTANCE {
            self.probe_move([None, None, Some(top_z)], LIFT_SPEED)?;
        }

        self.probe_move([None, None, Some(contact_z)], calibration.speed)?;
        self.probe_move([None, None, Some(top_z)], LIFT_SPEED)?;
        Ok(Some(Wait::Motion))
    }

    fn finish_cartographer_touch(&mut self, calibration: &TouchCalibration) -> Outcome {
        if !self.is_ready() {
            if !calibration.z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            return Err(Refusal::ProbingInterrupted);
        }

        if let Err(refusal) = self.check_cartographer_touch_temperature() {
            if !calibration.z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            return Err(refusal);
        }

        let screening_samples = calibration.samples + DEFAULT_TOUCH_MAX_NOISY_SAMPLES;

        if self.cartographer.touch_fails() {
            self.respond(format!(
                "Screening {}: ✗ best=0.025mm ({screening_samples} samples)",
                calibration.start
            ));

            if calibration.max > calibration.start {
                self.respond(format!(
                    "Screening {}: ✗ best=0.025mm ({screening_samples} samples)",
                    calibration.max
                ));
            }

            if !calibration.z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            let next_max = suggested_next_max(calibration.max);

            self.respond(format!(
                "Failed to find reliable threshold in range {}-{}.\n\
                 Try increasing MAX:\n\
                 <a class=\"command\">CARTOGRAPHER_TOUCH_CALIBRATE START={} MAX={next_max}</a>",
                calibration.start, calibration.max, calibration.max
            ));
            return DONE;
        }

        let threshold = if calibration.start < calibration.max {
            self.respond(format!(
                "Screening {}: ✗ best=0.025mm ({screening_samples} samples)",
                calibration.start
            ));
            (calibration.start + next_step(calibration.start)).min(calibration.max)
        } else {
            calibration.start
        };

        self.respond(format!(
            "Screening {threshold}: ✓ best=0.004mm ({screening_samples} samples)"
        ));
        self.respond(format!(
            "Threshold {threshold} looks promising, verifying with {} touch samples...",
            calibration.verification_samples
        ));
        self.respond(format!(
            "Verification {threshold}: ✓ ({} samples)\n  \
             maximum 0.002000, minimum -0.001000, range 0.003000,\n  \
             average 0.000500, median 0.000500,\n  \
             standard deviation 0.001000",
            calibration.verification_samples
        ));
        self.respond(format!(
            "Threshold {threshold} verified: 0.003mm median range across {} samples",
            calibration.verification_samples
        ));

        if !calibration.z_was_homed {
            self.toolhead.clear_z_homing_state();
        }

        let speed_text = format_speed(calibration.speed);

        self.respond(format!(
            "Calibration complete: threshold={threshold}, speed={speed_text}"
        ));

        let fitted = TouchModel {
            threshold,
            speed: calibration.speed,
            z_offset: DEFAULT_TOUCH_Z_OFFSET,
            samples: calibration.samples,
            sample_range: calibration.sample_range,
        };

        self.config.change().change(
            touch_model_section(&calibration.model),
            Some(fitted.written_options()),
        );
        self.cartographer
            .change()
            .save_touch_model(&calibration.model, fitted);
        self.respond(format!(
            "Touch model '{}' has been saved for the current session.\n\
             The <a class=\"command\">SAVE_CONFIG</a> command will update the printer config file and restart the printer.",
            calibration.model
        ));
        DONE
    }

    fn finish_cartographer_touch_home(&mut self, z_was_homed: bool) -> Outcome {
        if !self.is_ready() {
            if !z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            return Err(Refusal::ProbingInterrupted);
        }

        if let Err(refusal) = self.check_cartographer_touch_temperature() {
            if !z_was_homed {
                self.toolhead.clear_z_homing_state();
            }

            return Err(refusal);
        }

        self.set_forced_z_position(0.0);
        self.cartographer.change().set_last_touch_z(0.0);

        let [x, y] = ZERO_REFERENCE_POSITION;
        let verb = if z_was_homed {
            "adjusted z by"
        } else {
            "set z to"
        };

        self.respond(format!("Touch home at ({x:.3}, {y:.3}) {verb} 0.000 mm"));
        DONE
    }

    pub(super) fn probing_steps(
        grid: Grid,
        profile: Option<String>,
    ) -> impl DoubleEndedIterator<Item = Step> {
        grid.path()
            .flat_map(|point| [Step::Probe(point), Step::Probed(point)])
            .chain([Step::FinishMesh { grid, profile }])
    }

    fn finish(&mut self, job: Job, result: Result<(), Refusal>) {
        if let Err(refusal) = &result {
            let words = refusal.to_string();

            if matches!(refusal, Refusal::Internal { .. }) {
                self.shut_down(&words);
            }

            self.forget_last_move();
            self.respond_error(&words);
        }

        match (&job.asker, &result) {
            (Asker::Nobody, _) => {}

            (Asker::SdCard, Ok(())) => {
                self.sd.finish_line();

                if self.sd.must_pause() {
                    self.stop_sd();
                }
            }

            (Asker::SdCard, Err(refusal)) => {
                if self.is_ready() {
                    self.turn_heaters_off();
                }

                self.sd.stop();
                self.stats
                    .finish(JobState::Error, &refusal.to_string(), self.now);
            }

            (Asker::Request { .. }, _) => self.events.push(Event::Answer {
                asker: job.asker,
                outcome: result.map(|()| job.answer),
            }),
        }

        if let Some(departure) = self.jobs.leaving {
            self.jobs.has_left = true;
            self.respond_info("Klipper state: Disconnect");
            self.events.push(Event::Left(departure));
        }
    }

    fn read_endstops(&mut self) -> Value {
        self.endstops = Axis::ALL
            .into_iter()
            .map(|axis| (axis.name(), self.toolhead.is_at_endstop(axis)))
            .collect();

        let answer: Map<String, Value> = self
            .endstops
            .iter()
            .map(|(name, is_triggered)| {
                let words = if *is_triggered { "TRIGGERED" } else { "open" };

                ((*name).to_owned(), json!(words))
            })
            .collect();

        Value::Object(answer)
    }
}

pub(super) fn lines(script: &str) -> impl DoubleEndedIterator<Item = Step> {
    script.split('\n').map(|line| Step::Line(line.to_owned()))
}
