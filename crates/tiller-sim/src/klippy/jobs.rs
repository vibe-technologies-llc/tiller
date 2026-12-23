use std::{collections::VecDeque, time::Duration};

use serde_json::{Map, Value, json};
use tiller_protocol::objects::JobState;

use super::{Departure, Event, Klippy};
use crate::{
    connection::ConnectionId, heater::HeaterName, mesh::Grid, position::Axis, refusal::Refusal,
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
