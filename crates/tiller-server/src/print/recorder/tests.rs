use serde_json::json;
use tiller_config::{HistoryField, HistoryStrategy, ReportedTotals};
use tiller_protocol::objects::PrintStats;

use super::*;

const FILE: &str = "parts/hook.gcode";
const EVERY: Duration = Duration::from_mins(5);

fn reading(state: JobState, eventtime: f64, total_duration: f64) -> Reading {
    Reading {
        file: FILE.to_owned(),
        stats: PrintStats {
            filename: FILE.to_owned(),
            total_duration,
            print_duration: total_duration / 2.0,
            filament_used: total_duration * 3.0,
            state,
            ..PrintStats::default()
        },
        eventtime,
    }
}

fn printing(eventtime: f64, total_duration: f64) -> Sight {
    Sight::Printing(reading(JobState::Printing, eventtime, total_duration))
}

fn over(state: JobState, eventtime: f64, total_duration: f64) -> Sight {
    Sight::NotPrinting {
        klipper: KlippyState::Ready,
        last: Some(reading(state, eventtime, total_duration)),
    }
}

fn gone_to(klipper: KlippyState) -> Sight {
    Sight::NotPrinting {
        klipper,
        last: None,
    }
}

fn recorder() -> Recorder {
    Recorder::new(None, EVERY)
}

fn seen(recorder: &mut Recorder, sight: &Sight, now: f64) -> Vec<(Step, Job)> {
    let mut entries = Vec::new();

    while let Some(Entry { step, job, .. }) = recorder.look(sight, now) {
        entries.push((step, job));
    }

    entries
}

fn steps(entries: &[(Step, Job)]) -> Vec<(Step, Option<Ending>)> {
    entries
        .iter()
        .map(|(step, job)| (*step, job.end.map(|end| end.how)))
        .collect()
}

fn end_after(sights: &[Sight], from: Recorder) -> Option<JobEnd> {
    let mut recorder = from;

    sights
        .iter()
        .flat_map(|sight| seen(&mut recorder, sight, 1100.0))
        .filter(|(step, _)| *step == Step::Ends)
        .find_map(|(_, job)| job.end)
}

fn ending(sights: &[Sight]) -> Option<Ending> {
    end_after(sights, recorder()).map(|end| end.how)
}

fn after_a_restart() -> Recorder {
    let mut before = recorder();

    let begun = before.look(&printing(100.0, 10.0), 1000.0).unwrap();

    Recorder::new(Some((7, begun.job)), EVERY)
}

#[test]
fn a_job_has_klippers_numbers_and_begins_and_ends_by_them() {
    let mut recorder = recorder();

    let begun = seen(&mut recorder, &printing(100.0, 2.0), 1000.0);
    let ended = seen(
        &mut recorder,
        &over(JobState::Complete, 150.5, 52.0),
        1050.5,
    );

    assert_eq!(steps(&begun), [(Step::Begins, None)]);
    assert_eq!(steps(&ended), [(Step::Ends, Some(Ending::Completed))]);

    let job = &ended[0].1;

    assert_eq!(
        (job.start, job.total_duration, job.print_duration),
        (998.0, 52.0, 26.0)
    );
    assert_eq!(job.end.unwrap().at, Some(1050.0));
}

#[test]
fn a_print_going_on_is_kept_only_now_and_then() {
    let mut recorder = recorder();

    seen(&mut recorder, &printing(100.0, 0.0), 1000.0);

    let kept = (1_u32..=1200)
        .map(|quarter| f64::from(quarter) / 4.0)
        .filter(|passed| {
            !seen(
                &mut recorder,
                &printing(100.0 + passed, *passed),
                1000.0 + passed,
            )
            .is_empty()
        })
        .collect::<Vec<_>>();

    assert_eq!(kept, Vec::<f64>::new());
    assert_eq!(
        steps(&seen(&mut recorder, &printing(400.25, 300.25), 1300.25)),
        [(Step::GoesOn, None)]
    );
}

#[test]
fn a_new_start_of_the_same_file_is_a_new_job() {
    let mut recorder = recorder();

    seen(&mut recorder, &printing(100.0, 10.0), 1000.0);

    let replaced = seen(&mut recorder, &printing(100.5, 0.2), 1000.5);

    seen(&mut recorder, &over(JobState::Complete, 101.0, 0.7), 1001.0);

    let again = seen(&mut recorder, &printing(102.0, 0.2), 1002.0);

    assert_eq!(
        steps(&replaced),
        [(Step::Ends, Some(Ending::Cancelled)), (Step::Begins, None)]
    );
    assert_eq!(steps(&again), [(Step::Begins, None)]);
}

#[test]
fn a_print_too_short_to_be_seen_is_a_job_all_the_same() {
    let mut recorder = recorder();
    let was_over_before = over(JobState::Complete, 100.0, 10.0);
    let is_over = over(JobState::Complete, 120.0, 0.1);

    assert_eq!(seen(&mut recorder, &was_over_before, 1000.0), []);
    assert_eq!(
        steps(&seen(&mut recorder, &is_over, 1020.0)),
        [(Step::Begins, None), (Step::Ends, Some(Ending::Completed))]
    );
    assert_eq!(seen(&mut recorder, &is_over, 1021.0), []);
}

#[test]
fn a_job_ends_as_klipper_says_or_as_klipper_went() {
    let begun = || printing(100.0, 10.0);

    let last = |state| ending(&[begun(), over(state, 101.0, 10.5)]);
    let klipper = |state| ending(&[begun(), gone_to(state)]);

    assert_eq!(last(JobState::Complete), Some(Ending::Completed));
    assert_eq!(last(JobState::Cancelled), Some(Ending::Cancelled));
    assert_eq!(last(JobState::Error), Some(Ending::Error));
    assert_eq!(
        ending(&[begun(), over(JobState::Standby, 101.0, 0.0)]),
        Some(Ending::Cancelled)
    );
    assert_eq!(klipper(KlippyState::Shutdown), Some(Ending::KlippyShutdown));
    assert_eq!(
        klipper(KlippyState::Startup),
        Some(Ending::KlippyDisconnect)
    );
    assert_eq!(
        ending(&[begun(), Sight::LetGo]),
        Some(Ending::KlippyDisconnect)
    );
}

#[test]
fn a_print_only_out_of_reach_goes_on() {
    let begun = || printing(100.0, 10.0);

    assert_eq!(ending(&[begun(), Sight::Unclear]), None);
    assert_eq!(
        ending(&[begun(), Sight::Unclear, printing(200.0, 110.0)]),
        None
    );
    assert_eq!(
        ending(&[
            begun(),
            Sight::Unclear,
            over(JobState::Complete, 300.0, 150.0)
        ]),
        Some(Ending::Completed)
    );
    assert_eq!(
        ending(&[begun(), Sight::Unclear, over(JobState::Standby, 300.0, 0.0)]),
        Some(Ending::KlippyDisconnect)
    );
}

#[test]
fn a_restart_of_ours_goes_on_with_the_job_whatever_the_wall_clock_did() {
    let mut recorder = after_a_restart();

    let entry = recorder.look(&printing(400.0, 310.0), 9_999_999.0).unwrap();

    assert_eq!((entry.step, entry.id), (Step::GoesOn, Some(7)));
    assert_eq!((entry.job.start, entry.job.total_duration), (990.0, 310.0));
}

#[test]
fn a_job_that_ended_while_we_were_away_gets_the_best_end_that_is_known() {
    let end = |sights: &[Sight]| {
        let end = end_after(sights, after_a_restart()).unwrap();

        (end.how, end.at)
    };

    assert_eq!(
        end(&[Sight::Unclear, over(JobState::Complete, 900.0, 60.0)]),
        (Ending::Completed, Some(1050.0))
    );

    let unknown = (Ending::Interrupted, None);

    assert_eq!(end(&[over(JobState::Standby, 900.0, 0.0)]), unknown);
    assert_eq!(end(&[over(JobState::Complete, 900.0, 5.0)]), unknown);
    assert_eq!(end(&[gone_to(KlippyState::Startup)]), unknown);
    assert_eq!(end(&[Sight::LetGo]), unknown);
    assert_eq!(end(&[printing(500.0, 20.0)]), unknown);
}

#[test]
fn a_job_knows_every_spool_it_was_fed_from() {
    let mut recorder = recorder();

    recorder.is_fed_from(Some(7));

    let begun = seen(&mut recorder, &printing(100.0, 0.0), 1000.0);

    for spool in [Some(3), None, Some(7), Some(9)] {
        recorder.is_fed_from(spool);
    }

    let ended = seen(
        &mut recorder,
        &over(JobState::Complete, 110.0, 10.0),
        1010.0,
    );
    let next = seen(&mut recorder, &printing(200.0, 0.0), 1100.0);

    assert_eq!(begun[0].1.spools, Some(vec![7]));
    assert_eq!(ended[0].1.spools, Some(vec![7, 3, 9]));
    assert_eq!(next[0].1.spools, Some(vec![9]));
}

#[test]
fn a_job_says_nothing_of_spools_where_nobody_follows_them() {
    let begun = seen(&mut recorder(), &printing(100.0, 0.0), 1000.0);

    assert_eq!(begun[0].1.spools, None);
}

fn that_adds_up(exclude_paused: bool) -> Recorder {
    recorder().that_measures(vec![TrackedField {
        provider: "sensor plug".to_owned(),
        name: "sum".to_owned(),
        asked: HistoryField {
            parameter: "power".to_owned(),
            description: "power tracker".to_owned(),
            strategy: HistoryStrategy::Accumulate,
            units: None,
            init_tracker: false,
            exclude_paused,
            reports: ReportedTotals::default(),
            precision: None,
        },
    }])
}

#[test]
fn what_sensors_say_counts_only_while_the_print_is_seen_and_in_a_pause_as_asked() {
    for (exclude_paused, sum) in [(false, 1111.0), (true, 1011.0)] {
        let mut recorder = that_adds_up(exclude_paused);

        let mut hears_during = |sight: &Sight, value: f64| {
            let entries = seen(&mut recorder, sight, 1000.0);

            recorder.hears(&Measurement {
                provider: "sensor plug".to_owned(),
                parameter: "power".to_owned(),
                value: Some(value),
            });

            entries
        };

        hears_during(&over(JobState::Standby, 99.0, 0.0), 10_000.0);
        hears_during(&printing(100.0, 1.0), 1.0);
        hears_during(
            &Sight::Printing(reading(JobState::Paused, 101.0, 2.0)),
            100.0,
        );
        hears_during(&printing(102.0, 3.0), 10.0);
        hears_during(&Sight::Unclear, 10_000.0);
        hears_during(&printing(103.0, 4.0), 1000.0);

        let ended = hears_during(&over(JobState::Complete, 104.0, 5.0), 10_000.0);

        assert_eq!(steps(&ended), [(Step::Ends, Some(Ending::Completed))]);
        assert_eq!(ended[0].1.measured[0].value, json!(sum));
    }
}
