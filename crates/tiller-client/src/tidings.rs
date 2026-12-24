mod hold;

use std::{collections::BTreeSet, time::Duration};

use tiller_protocol::{KlippyState, objects::JobState};

use self::hold::Hold;
use crate::{FilamentSensor, Job, Phase, Session, format, readable::readable, session::OwnDeeds};

const LONGEST_NAME: usize = 120;
const LONGEST_PRINTER: usize = 60;
const LONGEST_WORDS: usize = 600;
const OUR_DEED_EXPLAINS_FOR: Duration = Duration::from_mins(2);
const KLIPPERS_WORDS_MAY_TAKE: Duration = Duration::from_secs(3);
const CLOCKS_DIFFER_BY: Duration = Duration::from_secs(2);
const A_PRINT_MAY_SEEM_LONGER_BY: Duration = Duration::from_mins(1);
const NEWS_IS_OLD_AFTER: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum TidingKind {
    Finished,
    Failed,
    Paused,
    FilamentOut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tiding {
    pub kind: TidingKind,
    pub title: String,
    pub words: String,
}

#[derive(Debug, Default)]
pub struct Tidings {
    has_looked: bool,
    link_was_lost: bool,
    klipper_was_gone: bool,
    down_since: Option<Duration>,
    print: Option<FollowedPrint>,
    ours: OwnDeeds,
}

#[derive(Debug)]
struct FollowedPrint {
    file: String,
    spent: Duration,
    seen: Duration,
    loaded: BTreeSet<String>,
    hold: Hold,
}

impl TidingKind {
    pub const ALL: [Self; 4] = [
        Self::Finished,
        Self::Failed,
        Self::Paused,
        Self::FilamentOut,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Finished => "A print has finished",
            Self::Failed => "A print has failed",
            Self::Paused => "A print is paused",
            Self::FilamentOut => "The filament has run out",
        }
    }
}

impl Tiding {
    fn about(kind: TidingKind, headline: &str, file: &str, words: &str) -> Self {
        Self {
            kind,
            title: format!(
                "{headline}: {}",
                readable(crate::printer::file_name(file), LONGEST_NAME)
            ),
            words: words.to_owned(),
        }
    }

    #[must_use]
    pub fn at_printer(self, name: &str) -> Self {
        Self {
            title: format!("{} · {}", readable(name, LONGEST_PRINTER), self.title),
            ..self
        }
    }
}

impl FollowedPrint {
    fn begun(job: &Job, now: Duration, is_held_already: bool) -> Self {
        Self {
            file: job.file.clone(),
            spent: job.elapsed_with_pauses,
            seen: now,
            loaded: BTreeSet::new(),
            hold: Hold::starting(is_held_already),
        }
    }

    fn may_be(&self, job: &Job, now: Duration) -> bool {
        let passed = now.saturating_sub(self.seen);
        let shortest = self.spent.saturating_sub(CLOCKS_DIFFER_BY);
        let longest = self.spent + passed + A_PRINT_MAY_SEEM_LONGER_BY;

        self.file == job.file && (shortest..=longest).contains(&job.elapsed_with_pauses)
    }

    fn ended_ago(&self, job: &Job, now: Duration) -> Duration {
        let went_on_for = job.elapsed_with_pauses.saturating_sub(self.spent);

        now.saturating_sub(self.seen + went_on_for)
    }

    fn goes_on(&mut self, job: &Job, now: Duration) {
        self.spent = job.elapsed_with_pauses;
        self.seen = now;
    }

    fn sensor_that_ran_out<'a>(
        &mut self,
        sensors: &'a [FilamentSensor],
    ) -> Option<&'a FilamentSensor> {
        for sensor in sensors.iter().filter(|sensor| sensor.has_filament) {
            if !self.loaded.contains(&sensor.object) {
                self.loaded.insert(sensor.object.clone());
            }
        }

        sensors.iter().find(|sensor| {
            sensor.is_enabled && !sensor.has_filament && self.loaded.contains(&sensor.object)
        })
    }
}

impl Tidings {
    pub fn look(&mut self, session: &Session, now: Duration) -> Option<Tiding> {
        self.ours.add(session.own_deeds());

        let klippy = session.printer().klippy();
        let is_down = matches!(klippy.state, KlippyState::Shutdown | KlippyState::Error);

        match session.phase() {
            Phase::Offline => {
                self.link_was_lost = true;
                self.down_since = None;
                None
            }

            Phase::Opening | Phase::Refused => None,

            Phase::Waiting if is_down && !self.link_was_lost => {
                self.klipper_went_down(&klippy.message, now)
            }

            Phase::Waiting => {
                self.klipper_was_gone = true;
                None
            }

            Phase::Live => {
                let told = if is_down {
                    self.stands_while_down(session, now)
                } else {
                    self.stands_while_ready(session, now)
                };

                self.has_looked = true;
                self.link_was_lost = false;
                self.klipper_was_gone = false;
                told
            }
        }
    }

    pub fn look_again_at(&self) -> Option<Duration> {
        let words_are_due = self.down_since.map(|since| since + KLIPPERS_WORDS_MAY_TAKE);
        let hold_counts = self
            .print
            .as_ref()
            .and_then(|print| print.hold.settles_at());

        words_are_due.into_iter().chain(hold_counts).min()
    }

    fn stands_while_down(&mut self, session: &Session, now: Duration) -> Option<Tiding> {
        let job = session.printer().job();

        if self.link_was_lost
            && self
                .print
                .as_ref()
                .is_some_and(|print| !print.may_be(job, now))
        {
            self.print = None;
        }

        self.klipper_went_down(&session.printer().klippy().message, now)
    }

    fn klipper_went_down(&mut self, message: &str, now: Duration) -> Option<Tiding> {
        let print = self.print.as_ref()?;
        let since = *self.down_since.get_or_insert(now);
        let words = in_klippers_words(message);

        if words.is_empty() && now < since + KLIPPERS_WORDS_MAY_TAKE {
            return None;
        }

        let was_ours = self
            .ours
            .stop
            .as_ref()
            .is_some_and(|stop| stop.explains(since, OUR_DEED_EXPLAINS_FOR));
        let words = if words.is_empty() {
            "Klipper shut down.".to_owned()
        } else {
            format!("Klipper shut down: {words}")
        };
        let tiding = Tiding::about(TidingKind::Failed, "Failed", &print.file, &words);

        self.print = None;
        self.down_since = None;
        (!was_ours).then_some(tiding)
    }

    fn stands_while_ready(&mut self, session: &Session, now: Duration) -> Option<Tiding> {
        let job = session.printer().job();

        self.down_since = None;

        if session.printer().has_a_job() {
            self.goes_on(session, now)
        } else {
            let print = self.print.take()?;

            self.has_ended(&print, job, now)
        }
    }

    fn goes_on(&mut self, session: &Session, now: Duration) -> Option<Tiding> {
        let printer = session.printer();
        let job = printer.job();
        let was_there_before_us = !self.has_looked || self.link_was_lost;

        if self
            .print
            .as_ref()
            .is_none_or(|print| !print.may_be(job, now))
        {
            self.print = Some(FollowedPrint::begun(
                job,
                now,
                was_there_before_us && printer.is_paused(),
            ));
        }

        let print = self.print.as_mut()?;
        let ran_out = print.sensor_that_ran_out(printer.filament_sensors());
        let is_held = printer.is_paused() || ran_out.is_some();

        print.goes_on(job, now);

        let since = print.hold.now_counts(is_held, now)?;
        let was_ours = self
            .ours
            .pause
            .as_ref()
            .is_some_and(|pause| pause.explains(since, OUR_DEED_EXPLAINS_FOR));

        if was_ours {
            return None;
        }

        let waits = printer
            .is_paused()
            .then_some("It waits for you to resume it.");

        Some(match ran_out {
            Some(sensor) => {
                let name = readable(&sensor.name, LONGEST_NAME);
                let why = format!("The filament ran out, says the sensor {name}.");

                Tiding::about(
                    TidingKind::FilamentOut,
                    "Out of filament",
                    &job.file,
                    &sentences([Some(why.as_str()), waits]),
                )
            }

            None => Tiding::about(
                TidingKind::Paused,
                "Paused",
                &job.file,
                &sentences([waits, None]),
            ),
        })
    }

    fn has_ended(&self, print: &FollowedPrint, job: &Job, now: Duration) -> Option<Tiding> {
        if self.link_was_lost && !print.may_be(job, now) {
            return None;
        }

        let was_ours = self
            .ours
            .stop
            .as_ref()
            .is_some_and(|stop| stop.explains(now, OUR_DEED_EXPLAINS_FOR));
        let ago = print.ended_ago(job, now);
        let ago = (self.link_was_lost && ago >= NEWS_IS_OLD_AFTER)
            .then(|| format!("That was {} ago.", format::duration(ago)));
        let tell = |kind, headline, words: &str| {
            Tiding::about(
                kind,
                headline,
                &print.file,
                &sentences([Some(words), ago.as_deref()]),
            )
        };

        match job.state {
            JobState::Complete => {
                let took = format!("It took {}.", format::duration(job.elapsed_with_pauses));
                let took = if job.elapsed_with_pauses.is_zero() {
                    ""
                } else {
                    &took
                };

                Some(tell(TidingKind::Finished, "Finished", took))
            }

            JobState::Error => {
                let words = in_klippers_words(&job.message);
                let words = if words.is_empty() {
                    "Klipper gave up the print and did not say why.".to_owned()
                } else {
                    format!("Klipper says: {words}")
                };

                Some(tell(TidingKind::Failed, "Failed", &words))
            }

            JobState::Standby if self.klipper_was_gone && !self.link_was_lost && !was_ours => {
                Some(tell(
                    TidingKind::Failed,
                    "No longer printing",
                    "Klipper does not know how it ended, as after a power cut or a restart.",
                ))
            }

            JobState::Standby | JobState::Cancelled | JobState::Printing | JobState::Paused => None,
        }
    }
}

fn sentences(parts: [Option<&str>; 2]) -> String {
    parts.into_iter().flatten().fold(String::new(), add)
}

fn add(mut said: String, next: &str) -> String {
    let next = next.trim();

    if said.is_empty() || next.is_empty() {
        said.push_str(next);
        return said;
    }

    if !said.ends_with(['.', ':', ',', ';', '!', '?']) && begins_a_sentence(next) {
        said.push('.');
    }

    said.push(' ');
    said.push_str(next);
    said
}

fn begins_a_sentence(line: &str) -> bool {
    let mut letters = line.chars();

    letters.next().is_some_and(char::is_uppercase) && letters.next().is_some_and(char::is_lowercase)
}

fn in_klippers_words(message: &str) -> String {
    let lines = message.lines().fold(String::new(), add);

    readable(&lines, LONGEST_WORDS)
}

#[cfg(test)]
mod tests;
