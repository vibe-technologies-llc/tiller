use tiller_protocol::objects::{JobState, PrintStats};

use super::*;

const FILE: &str = "parts/hook.gcode";
const NOZZLE: &str = "extruder";

fn reading(state: JobState, eventtime: f64, total_duration: f64) -> Reading {
    Reading {
        file: FILE.to_owned(),
        stats: PrintStats {
            filename: FILE.to_owned(),
            total_duration,
            state,
            ..PrintStats::default()
        },
        eventtime,
    }
}

fn moved_by(extruder: &str, position: f64, sight: Sight) -> Movement {
    Movement {
        extruder: extruder.to_owned(),
        position,
        sight,
    }
}

fn printing(position: f64, passed: f64) -> Movement {
    let sight = Sight::Printing(reading(JobState::Printing, 100.0 + passed, passed));

    moved_by(NOZZLE, position, sight)
}

fn over(position: f64, eventtime: f64, total_duration: f64) -> Movement {
    let sight = Sight::NotPrinting {
        klipper: KlippyState::Ready,
        last: Some(reading(JobState::Complete, eventtime, total_duration)),
    };

    moved_by(NOZZLE, position, sight)
}

fn idle(position: f64) -> Movement {
    let sight = Sight::NotPrinting {
        klipper: KlippyState::Ready,
        last: None,
    };

    moved_by(NOZZLE, position, sight)
}

fn with_a_spool(spool: i64) -> Ledger {
    let mut ledger = Ledger::default();

    ledger.activate(Some(spool));
    ledger
}

fn owed(ledger: &Ledger) -> Vec<(i64, f64)> {
    ledger
        .pending()
        .into_iter()
        .map(|report| (report.spool_id, report.filament_used))
        .collect()
}

fn started_again(before: &SpoolUse) -> Ledger {
    let read = serde_json::from_slice(&serde_json::to_vec(before).unwrap()).unwrap();

    Ledger::kept(read)
}

fn sends(ledger: &mut Ledger, used: f64) -> OwedLength {
    let due = ledger.due()[0];

    if !ledger.begin(due, used) {
        ledger.open_a_window(due.spool, used);

        assert!(ledger.begin(due, used));
    }

    due
}

#[test]
fn only_what_goes_beyond_the_furthest_point_is_used() {
    let mut ledger = with_a_spool(1);

    for position in [500.0, 510.0, 509.2, 508.0, 510.0, 512.5, 511.5] {
        ledger.follow(Some(&idle(position)));
    }

    assert_eq!(owed(&ledger), [(1, 12.5)]);
}

#[test]
fn nothing_is_owed_while_no_spool_is_active() {
    let mut ledger = Ledger::default();

    ledger.follow(Some(&idle(0.0)));
    ledger.follow(Some(&idle(10.0)));
    ledger.activate(Some(2));
    ledger.follow(Some(&idle(15.0)));
    ledger.activate(None);
    ledger.follow(Some(&idle(20.0)));

    assert_eq!(owed(&ledger), [(2, 5.0)]);
}

#[test]
fn a_changed_spool_settles_the_old_one_first_and_begins_where_the_filament_is() {
    let mut ledger = with_a_spool(1);

    ledger.follow(Some(&idle(0.0)));
    ledger.follow(Some(&idle(100.0)));
    ledger.follow(Some(&idle(40.0)));

    assert!(ledger.activate(Some(2)));
    assert!(!ledger.activate(Some(2)));

    ledger.follow(Some(&idle(90.0)));

    assert_eq!(owed(&ledger), [(1, 100.0), (2, 50.0)]);
    assert_eq!(ledger.due()[0].spool, 1);
}

#[test]
fn each_extruder_goes_on_from_where_it_was() {
    let mut ledger = with_a_spool(1);

    for (extruder, position) in [
        (NOZZLE, 0.0),
        ("extruder1", 0.0),
        (NOZZLE, 10.0),
        ("extruder1", 3.0),
        (NOZZLE, 10.0),
        (NOZZLE, 12.0),
    ] {
        ledger.follow(Some(&moved_by(extruder, position, idle(0.0).sight)));
    }

    assert_eq!(owed(&ledger), [(1, 15.0)]);
}

#[test]
fn a_print_that_outlives_the_link_or_us_is_counted_on() {
    let mut ledger = with_a_spool(1);

    ledger.follow(Some(&printing(0.0, 0.0)));
    ledger.follow(Some(&printing(10.0, 10.0)));
    ledger.follow(None);
    ledger.follow(Some(&printing(30.0, 30.0)));

    assert_eq!(owed(&ledger), [(1, 30.0)]);

    let mut goes_on = started_again(&ledger.to_keep());
    let mut has_ended = started_again(&ledger.to_keep());

    goes_on.follow(None);
    goes_on.follow(Some(&printing(50.0, 50.0)));
    has_ended.follow(Some(&over(70.0, 500.0, 70.0)));

    assert_eq!(owed(&goes_on), [(1, 50.0)]);
    assert_eq!(owed(&has_ended), [(1, 70.0)]);
}

#[test]
fn what_belongs_to_another_run_of_klippers_or_another_print_is_not_counted() {
    for (position, passed) in [(30.0, 5.0), (900.0, 5.0), (900.0, 200.0)] {
        let mut ledger = with_a_spool(1);
        let another = Movement {
            sight: Sight::Printing(reading(JobState::Printing, 1000.0 + passed, passed)),
            ..idle(position)
        };

        ledger.follow(Some(&printing(0.0, 0.0)));
        ledger.follow(Some(&printing(10.0, 10.0)));
        ledger.follow(None);
        ledger.follow(Some(&another));

        assert_eq!(owed(&ledger), [(1, 10.0)], "{position}");

        ledger.follow(Some(&idle(position + 1.0)));

        assert_eq!(owed(&ledger), [(1, 11.0)], "{position}");
    }
}

#[test]
fn a_spool_changed_while_klipper_is_out_of_sight_leaves_the_print_until_then_to_the_old_one() {
    let mut ledger = with_a_spool(1);

    ledger.follow(Some(&printing(0.0, 0.0)));
    ledger.follow(None);
    ledger.activate(Some(2));
    ledger.follow(Some(&printing(20.0, 20.0)));
    ledger.follow(Some(&printing(25.0, 25.0)));

    assert_eq!(owed(&ledger), [(1, 20.0), (2, 5.0)]);
}

#[test]
fn nothing_is_sent_before_the_disk_knows_of_it() {
    let mut ledger = with_a_spool(1);

    ledger.follow(Some(&idle(0.0)));
    ledger.follow(Some(&idle(10.0)));

    let due = ledger.due()[0];

    assert!(!ledger.begin(due, 3000.0));

    ledger.open_a_window(1, 3000.0);

    assert!(ledger.begin(due, 3000.0));

    ledger.follow(Some(&idle(12.0)));
    ledger.is_taken(3010.0);

    assert_eq!(owed(&ledger), [(1, 2.0)]);

    let due = ledger.due()[0];

    assert!(!ledger.begin(due, 2500.0));
    assert!(ledger.begin(due, 3010.0));

    ledger.is_taken(3012.0);

    assert_eq!(ledger.due(), []);

    ledger.close_the_window();
    ledger.follow(Some(&idle(15.0)));

    assert!(!ledger.begin(ledger.due()[0], 3012.0));
}

#[test]
fn a_sending_whose_answer_was_lost_counts_as_far_as_spoolman_says() {
    for (used_now, left) in [
        (3000.0, vec![(1, 12.0)]),
        (3010.0, vec![(1, 2.0)]),
        (9000.0, vec![(1, 2.0)]),
        (100.0, vec![(1, 12.0)]),
    ] {
        let mut ledger = with_a_spool(1);

        ledger.follow(Some(&idle(0.0)));
        ledger.follow(Some(&idle(10.0)));
        sends(&mut ledger, 3000.0);
        ledger.follow(Some(&idle(12.0)));

        let mut after_a_stop = started_again(&ledger.to_keep());

        ledger.settle(used_now);
        after_a_stop.settle(used_now);
        after_a_stop.follow(Some(&idle(12.0)));

        assert_eq!(owed(&ledger), left, "{used_now}");
        assert_eq!(owed(&after_a_stop), left, "{used_now}");
    }
}

#[test]
fn a_crash_after_many_sendings_counts_none_of_them_twice() {
    let mut ledger = with_a_spool(1);

    ledger.follow(Some(&printing(0.0, 0.0)));
    ledger.follow(Some(&printing(10.0, 10.0)));

    let on_disk = ledger.to_keep_before_sending(1, 3000.0);
    let print_goes_on = printing(100.0, 100.0);

    for is_klipper_met_first in [true, false] {
        let mut ledger = started_again(&on_disk);

        if is_klipper_met_first {
            ledger.follow(Some(&print_goes_on));
            ledger.settle(3080.0);
        } else {
            ledger.settle(3080.0);

            assert_eq!(ledger.due(), []);

            ledger.follow(Some(&print_goes_on));
        }

        assert_eq!(owed(&ledger), [(1, 20.0)]);
    }

    let mut after_a_power_cut = started_again(&on_disk);

    after_a_power_cut.settle(3080.0);
    after_a_power_cut.follow(Some(&idle(0.0)));
    after_a_power_cut.follow(Some(&idle(7.0)));

    assert_eq!(owed(&after_a_power_cut), [(1, 7.0)]);
}

#[test]
fn a_spool_that_is_gone_is_owed_nothing_and_not_active_any_more() {
    let mut ledger = with_a_spool(1);

    ledger.follow(Some(&idle(0.0)));
    ledger.follow(Some(&idle(10.0)));
    ledger.activate(Some(2));
    ledger.follow(Some(&idle(15.0)));
    sends(&mut ledger, 0.0);

    assert!(!ledger.forget(1));
    assert_eq!(ledger.unsettled(), None);
    assert_eq!(owed(&ledger), [(2, 5.0)]);

    assert!(ledger.forget(2));

    ledger.follow(Some(&idle(20.0)));

    assert_eq!(ledger.active(), None);
    assert_eq!(owed(&ledger), []);
}
