use std::time::Duration;

use serde::{Deserialize, Serialize};
use tiller_machine::Moment;
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_store::{Ending, Job};

use super::{
    first_layer::{FirstLayer, Motion, SECOND_LAYER},
    happening::{Happening, Spent, WhyPaused},
};
use crate::print::{
    Reading, Sight,
    recorder::{Recorder, Step},
};

const WORTH_SAYING_HOW_LONG_AGO: Duration = Duration::from_mins(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
struct Told {
    pause: bool,
    first_layer: bool,
    share: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Kept {
    job: Job,
    seen_at: f64,
    told: Told,
}

#[derive(Clone, Copy, Debug)]
pub struct Patience {
    pub keep_every: Duration,
    pub too_old: Duration,
    pub pause_lasts: Duration,
}

#[derive(Clone, Debug)]
pub struct Shown {
    pub shut_down_because: String,
    pub why_paused: WhyPaused,
    pub height: f64,
    pub first_layer_height: Option<f64>,
    pub share: u8,
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub sight: Sight,
    pub shown: Shown,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Interest {
    pub first_layer: bool,
    pub shares: Vec<u8>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub happenings: Vec<Happening>,
    pub must_be_saved: bool,
    pub look_again_in: Option<Duration>,
}

#[derive(Debug)]
struct Following {
    job: Job,
    seen_at: f64,
    told: Told,
    layer: FirstLayer,
    paused_since: Option<Duration>,
}

#[derive(Debug)]
pub struct Watcher {
    recorder: Recorder,
    print: Option<Following>,
    has_looked: bool,
    is_new_here: bool,
    knows_of_shutdown: bool,
    patience: Patience,
}

impl Watcher {
    pub fn after_a_start(kept: Option<Kept>, patience: Patience) -> Self {
        let left_open = kept.as_ref().map(|kept| (0, kept.job.clone()));

        Self {
            recorder: Recorder::new(left_open, patience.keep_every),
            print: kept.map(|Kept { job, seen_at, told }| Following {
                job,
                seen_at,
                told,
                layer: FirstLayer::default(),
                paused_since: None,
            }),
            has_looked: false,
            is_new_here: false,
            knows_of_shutdown: false,
            patience,
        }
    }

    pub fn for_a_first_receiver(patience: Patience) -> Self {
        Self {
            is_new_here: true,
            ..Self::after_a_start(None, patience)
        }
    }

    pub fn kept(&self) -> Option<Kept> {
        let print = self.print.as_ref()?;

        Some(Kept {
            job: print.job.clone(),
            seen_at: print.seen_at,
            told: print.told,
        })
    }

    pub fn look(&mut self, seen: &Seen, interest: &Interest, now: Moment) -> Outcome {
        let mut outcome = Outcome::default();

        while let Some(entry) = self.recorder.look(&seen.sight, now.unix) {
            outcome.must_be_saved = true;

            match entry.step {
                Step::Begins => {
                    self.print = Some(Following {
                        told: self.told_before_it_was_seen(seen),
                        job: entry.job,
                        seen_at: now.unix,
                        layer: FirstLayer::default(),
                        paused_since: None,
                    });
                }

                Step::GoesOn => {
                    if let Some(print) = &mut self.print {
                        print.job = entry.job;
                        print.seen_at = now.unix;
                    }
                }

                Step::Ends => {
                    let ended = self.ended(entry.job, seen, now);

                    outcome.happenings.extend(ended);
                    self.print = None;
                }
            }
        }

        if let (Sight::Printing(reading), Some(print)) = (&seen.sight, &mut self.print) {
            print.follow(
                reading,
                seen,
                interest,
                now.since_start,
                self.patience.pause_lasts,
                &mut outcome,
            );
        }

        if let Sight::NotPrinting { klipper, .. } = &seen.sight {
            outcome.happenings.extend(self.shut_down(*klipper, seen));
        }

        self.has_looked |= !matches!(seen.sight, Sight::Unclear | Sight::LetGo);

        outcome
    }

    fn told_before_it_was_seen(&self, seen: &Seen) -> Told {
        if self.has_looked {
            return Told::default();
        }

        let Sight::Printing(Reading { stats, .. }) = &seen.sight else {
            return Told::default();
        };

        Told {
            pause: self.is_new_here && stats.state == JobState::Paused,
            first_layer: stats
                .info
                .current_layer
                .is_some_and(|layer| layer >= SECOND_LAYER),
            share: seen.shown.share,
        }
    }

    fn shut_down(&mut self, klipper: KlippyState, seen: &Seen) -> Option<Happening> {
        let is_shut_down = klipper == KlippyState::Shutdown;
        let is_news = is_shut_down && !self.knows_of_shutdown && self.has_looked;

        self.knows_of_shutdown = is_shut_down;

        is_news.then(|| Happening::KlipperShutDown {
            klippers_words: seen.shown.shut_down_because.clone(),
        })
    }

    fn ended(&mut self, job: Job, seen: &Seen, now: Moment) -> Option<Happening> {
        let how = job.end?.how;
        let too_old = self.patience.too_old;
        let last = match &seen.sight {
            Sight::NotPrinting { last, .. } => last.as_ref(),
            _ => None,
        };

        let ago = match (how, last) {
            (Ending::Completed | Ending::Cancelled | Ending::Error, Some(last)) => {
                since_the_end_of(&job, last)
            }

            _ => Duration::ZERO,
        };

        let was_seen_lately = self.has_looked
            || self
                .print
                .as_ref()
                .is_some_and(|print| now.unix - print.seen_at <= too_old.as_secs_f64());
        let may_have_ended_well = how == Ending::Interrupted
            && match &seen.sight {
                Sight::Printing(_) => true,

                Sight::NotPrinting { .. } => {
                    last.is_some_and(|last| last.stats.state != JobState::Standby)
                }

                Sight::LetGo | Sight::Unclear => false,
            };

        self.knows_of_shutdown |= how == Ending::KlippyShutdown;

        if ago > too_old || !was_seen_lately || may_have_ended_well {
            return None;
        }

        let klippers_words = match how {
            Ending::KlippyShutdown => seen.shown.shut_down_because.clone(),
            Ending::Error => last.map_or_default(|last| last.stats.message.clone()),
            _ => String::new(),
        };

        Some(Happening::Ended {
            spent: Spent {
                time: seconds(job.total_duration),
                filament: job.filament_used,
            },
            file: job.file,
            how,
            klippers_words,
            ago: (ago > WORTH_SAYING_HOW_LONG_AGO).then_some(ago),
        })
    }
}

impl Following {
    fn follow(
        &mut self,
        reading: &Reading,
        seen: &Seen,
        interest: &Interest,
        now: Duration,
        pause_lasts: Duration,
        outcome: &mut Outcome,
    ) {
        let told_before = self.told;
        let file = &self.job.file;
        let spent = Spent {
            time: seconds(reading.stats.total_duration),
            filament: reading.stats.filament_used,
        };

        if reading.stats.state == JobState::Paused {
            let since = *self.paused_since.get_or_insert(now);
            let left = (since + pause_lasts).saturating_sub(now);

            if !self.told.pause && left.is_zero() {
                self.told.pause = true;
                outcome.happenings.push(Happening::Paused {
                    file: file.clone(),
                    why: seen.shown.why_paused.clone(),
                    spent,
                });
            }

            outcome.look_again_in = (!self.told.pause).then_some(left);
        } else {
            self.paused_since = None;
            self.told.pause = false;
        }

        let motion = Motion {
            layer: reading.stats.info.current_layer,
            height: seen.shown.height,
            filament: reading.stats.filament_used,
        };

        if interest.first_layer
            && !self.told.first_layer
            && self.layer.is_done(motion, seen.shown.first_layer_height)
        {
            self.told.first_layer = true;
            outcome.happenings.push(Happening::FirstLayerDone {
                file: file.clone(),
                spent,
            });
        }

        let above = self.told.share;

        if seen.shown.share > above
            && interest
                .shares
                .iter()
                .any(|share| (above + 1..=seen.shown.share).contains(share))
        {
            outcome.happenings.push(Happening::ShareReached {
                file: file.clone(),
                above,
                now_at: seen.shown.share,
                spent,
            });
        }

        self.told.share = above.max(seen.shown.share);

        let has_told_something = !outcome.happenings.is_empty();
        let may_pause_again = told_before.pause && !self.told.pause;

        outcome.must_be_saved |= has_told_something || may_pause_again;
    }
}

fn since_the_end_of(job: &Job, last: &Reading) -> Duration {
    seconds(last.eventtime - job.start_by_klippers_clock - job.total_duration)
}

fn seconds(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use tiller_protocol::objects::PrintStats;

    use super::*;

    const PATIENCE: Patience = Patience {
        keep_every: Duration::from_mins(5),
        too_old: Duration::from_hours(6),
        pause_lasts: Duration::from_secs(10),
    };
    const NOTHING: [&str; 0] = [];
    const KLIPPERS_CLOCK_AT_THE_START: f64 = 1000.0;
    const WALL_CLOCK_AT_THE_START: f64 = 1_700_000_000.0;

    struct Printer {
        watcher: Watcher,
        interest: Interest,
        since_start: f64,
    }

    impl Printer {
        fn watched_by(watcher: Watcher) -> Self {
            Self {
                watcher,
                interest: Interest::default(),
                since_start: 0.0,
            }
        }

        fn new() -> Self {
            let mut printer = Self::watched_by(Watcher::after_a_start(None, PATIENCE));

            assert_eq!(printer.sees(&idle(), 0.0).happenings, []);
            printer
        }

        fn restarted(self) -> Self {
            let kept = serde_json::to_value(self.watcher.kept()).unwrap();
            let kept = serde_json::from_value(kept).unwrap();

            Self {
                watcher: Watcher::after_a_start(kept, PATIENCE),
                ..self
            }
        }

        fn sees(&mut self, sight: &Sight, at: f64) -> Outcome {
            self.sees_share(sight, 0, at)
        }

        fn sees_share(&mut self, sight: &Sight, share: u8, at: f64) -> Outcome {
            self.since_start = at;

            let seen = Seen {
                sight: sight.clone(),
                shown: Shown {
                    shut_down_because: "MCU 'mcu' shutdown".to_owned(),
                    why_paused: WhyPaused::NotTold,
                    height: 0.0,
                    first_layer_height: None,
                    share,
                },
            };
            let now = Moment {
                unix: WALL_CLOCK_AT_THE_START + at,
                since_start: Duration::from_secs_f64(at),
            };

            self.watcher.look(&seen, &self.interest, now)
        }

        fn told(&mut self, sight: &Sight, at: f64) -> Vec<String> {
            names(&self.sees(sight, at))
        }
    }

    fn names(outcome: &Outcome) -> Vec<String> {
        outcome
            .happenings
            .iter()
            .map(|happening| match happening {
                Happening::Ended { how, ago, .. } => match ago {
                    Some(ago) => format!("{how:?} {} s ago", ago.as_secs()),
                    None => format!("{how:?}"),
                },
                Happening::Paused { .. } => "Paused".to_owned(),
                Happening::ShareReached { above, now_at, .. } => format!("{above} to {now_at}"),
                Happening::FirstLayerDone { .. } => "First layer".to_owned(),
                Happening::KlipperShutDown { .. } => "Shut down".to_owned(),
                other => format!("{other:?}"),
            })
            .collect()
    }

    fn reading(state: JobState, lasted: f64, at: f64) -> Reading {
        Reading {
            file: "a.gcode".to_owned(),
            stats: PrintStats {
                filename: "a.gcode".to_owned(),
                total_duration: lasted,
                state,
                ..PrintStats::default()
            },
            eventtime: KLIPPERS_CLOCK_AT_THE_START + at,
        }
    }

    fn printing(lasted: f64) -> Sight {
        Sight::Printing(reading(JobState::Printing, lasted, lasted))
    }

    fn paused(lasted: f64) -> Sight {
        Sight::Printing(reading(JobState::Paused, lasted, lasted))
    }

    fn ended(state: JobState, lasted: f64, at: f64) -> Sight {
        Sight::NotPrinting {
            klipper: KlippyState::Ready,
            last: Some(reading(state, lasted, at)),
        }
    }

    fn idle() -> Sight {
        ended(JobState::Standby, 0.0, 0.0)
    }

    fn shut_down() -> Sight {
        Sight::NotPrinting {
            klipper: KlippyState::Shutdown,
            last: None,
        }
    }

    #[test]
    fn every_end_is_told_once() {
        for (state, told) in [
            (JobState::Complete, "Completed"),
            (JobState::Cancelled, "Cancelled"),
            (JobState::Error, "Error"),
        ] {
            let mut printer = Printer::new();

            assert_eq!(printer.told(&printing(1.0), 1.0), NOTHING);
            assert_eq!(printer.told(&ended(state, 60.0, 60.0), 60.0), [told]);
            assert_eq!(printer.told(&ended(state, 60.0, 90.0), 90.0), NOTHING);

            let mut printer = printer.restarted();

            assert_eq!(printer.told(&ended(state, 60.0, 99.0), 99.0), NOTHING);
        }
    }

    #[test]
    fn an_end_missed_over_a_restart_is_told_with_its_age_unless_it_is_old() {
        for (learnt_after, told) in [
            (30.0, vec!["Completed".to_owned()]),
            (3600.0, vec!["Completed 3600 s ago".to_owned()]),
            (7.0 * 3600.0, Vec::new()),
        ] {
            let mut printer = Printer::new();

            printer.sees(&printing(1.0), 1.0);

            let at = 60.0 + learnt_after;
            let mut printer = printer.restarted();

            assert_eq!(printer.told(&ended(JobState::Complete, 60.0, at), at), told);
        }
    }

    #[test]
    fn a_print_klipper_forgot_is_told_as_no_longer_on_and_one_followed_by_another_is_not() {
        let forgotten = || {
            let mut printer = Printer::new();

            printer.sees(&printing(100.0), 100.0);
            printer.restarted()
        };
        let another = Sight::Printing(Reading {
            file: "b.gcode".to_owned(),
            ..reading(JobState::Printing, 5.0, 500.0)
        });

        assert_eq!(forgotten().told(&idle(), 200.0), ["Interrupted"]);
        assert_eq!(forgotten().told(&idle(), 7.0 * 3600.0), NOTHING);
        assert_eq!(forgotten().told(&another, 500.0), NOTHING);
    }

    #[test]
    fn a_pause_is_told_once_it_lasts_and_again_after_going_on() {
        let mut printer = Printer::new();

        printer.sees(&printing(1.0), 1.0);

        let short = printer.sees(&paused(2.0), 2.0);

        assert_eq!(short.happenings, []);
        assert_eq!(short.look_again_in, Some(Duration::from_secs(10)));
        assert_eq!(printer.told(&printing(5.0), 5.0), NOTHING);
        assert_eq!(printer.told(&paused(20.0), 20.0), NOTHING);
        assert_eq!(printer.told(&paused(30.0), 30.0), ["Paused"]);
        assert_eq!(printer.told(&paused(50.0), 50.0), NOTHING);

        let mut printer = printer.restarted();

        assert_eq!(printer.told(&paused(70.0), 70.0), NOTHING);
        assert_eq!(printer.told(&paused(90.0), 90.0), NOTHING);
        assert_eq!(printer.told(&printing(100.0), 100.0), NOTHING);
        assert_eq!(printer.told(&paused(110.0), 110.0), NOTHING);
        assert_eq!(printer.told(&paused(120.0), 120.0), ["Paused"]);
    }

    #[test]
    fn a_first_receiver_added_during_a_pause_is_not_told_of_it() {
        let mut new_here = Printer::watched_by(Watcher::for_a_first_receiver(PATIENCE));
        let mut started = Printer::watched_by(Watcher::after_a_start(None, PATIENCE));

        for printer in [&mut new_here, &mut started] {
            assert_eq!(printer.told(&paused(20.0), 20.0), NOTHING);
        }

        assert_eq!(new_here.told(&paused(40.0), 40.0), NOTHING);
        assert_eq!(started.told(&paused(40.0), 40.0), ["Paused"]);
    }

    #[test]
    fn a_shutdown_is_told_once_whether_it_ends_a_print_or_not() {
        let mut in_a_print = Printer::new();
        let mut without = Printer::new();
        let mut from_the_start = Printer::watched_by(Watcher::after_a_start(None, PATIENCE));

        in_a_print.sees(&printing(1.0), 1.0);

        assert_eq!(in_a_print.told(&shut_down(), 5.0), ["KlippyShutdown"]);
        assert_eq!(in_a_print.told(&shut_down(), 6.0), NOTHING);
        assert_eq!(without.told(&shut_down(), 5.0), ["Shut down"]);
        assert_eq!(without.told(&shut_down(), 6.0), NOTHING);
        assert_eq!(without.told(&idle(), 7.0), NOTHING);
        assert_eq!(without.told(&shut_down(), 8.0), ["Shut down"]);
        assert_eq!(from_the_start.told(&shut_down(), 5.0), NOTHING);
        assert_eq!(from_the_start.told(&shut_down(), 6.0), NOTHING);
    }

    #[test]
    fn a_share_is_told_when_it_is_passed_and_not_for_one_chosen_too_late() {
        let mut printer = Printer::new();

        printer.interest.shares = vec![50];
        printer.sees_share(&printing(1.0), 1, 1.0);

        let before = printer.sees_share(&printing(40.0), 40, 40.0);
        let passed = printer.sees_share(&printing(60.0), 60, 60.0);

        printer.interest.shares = vec![20, 50, 61];

        let mut printer = printer.restarted();

        let again = printer.sees_share(&printing(60.5), 60, 60.5);
        let next = printer.sees_share(&printing(70.0), 70, 70.0);

        assert_eq!(names(&before), NOTHING);
        assert_eq!(names(&passed), ["40 to 60"]);
        assert!(passed.must_be_saved);
        assert_eq!(names(&again), NOTHING);
        assert_eq!(names(&next), ["60 to 70"]);
    }

    #[test]
    fn a_first_layer_is_told_once_and_not_for_a_print_found_under_way() {
        let on_layer = |layer, lasted| {
            let mut reading = reading(JobState::Printing, lasted, lasted);

            reading.stats.info.current_layer = Some(layer);
            Sight::Printing(reading)
        };
        let mut printer = Printer::new();
        let mut late = Printer::watched_by(Watcher::after_a_start(None, PATIENCE));

        printer.interest.first_layer = true;
        late.interest.first_layer = true;

        assert_eq!(printer.told(&on_layer(1, 1.0), 1.0), NOTHING);
        assert_eq!(printer.told(&on_layer(2, 60.0), 60.0), ["First layer"]);
        assert_eq!(printer.told(&on_layer(3, 90.0), 90.0), NOTHING);
        assert_eq!(late.told(&on_layer(7, 60.0), 60.0), NOTHING);
        assert_eq!(late.told(&on_layer(8, 90.0), 90.0), NOTHING);
    }
}
