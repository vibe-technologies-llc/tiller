use tiller_config::Config;
use tiller_store::Ending;

use super::*;

const NOW: f64 = 100.0;
const MOST: usize = 5;

fn job(id: &str) -> Job {
    Job {
        id: id.to_owned(),
        file: RelativePath::parse(&format!("{id}.gcode")).unwrap(),
        version: FileVersion {
            size: 10,
            modified: 1.0,
        },
        user: None,
        added: 40.0,
    }
}

fn jobs(ids: &[&str]) -> Vec<Job> {
    ids.iter().map(|id| job(id)).collect()
}

fn queue(is_automatic: bool, loads_on_startup: bool) -> Queue {
    queue_after_a_restart(is_automatic, loads_on_startup, &[])
}

fn queue_after_a_restart(is_automatic: bool, loads_on_startup: bool, kept: &[&str]) -> Queue {
    let mut section = Config::default().job_queue;

    section.automatic_transition = is_automatic;
    section.load_on_startup = loads_on_startup;

    Queue::new(&section, MOST, jobs(kept))
}

fn with(ids: &[&str], mut queue: Queue, a_print_goes_on: bool) -> Queue {
    queue.add(jobs(ids), false, a_print_goes_on, NOW).unwrap();
    queue.take_news();
    queue
}

fn during_a_print(ids: &[&str]) -> Queue {
    with(ids, queue(true, false), true)
}

fn loading(ids: &[&str]) -> (Queue, Load) {
    let mut queue = during_a_print(ids);

    queue.a_print_is_complete();
    queue.take_news();

    let load = queue.load().unwrap();

    (queue, load)
}

fn starts(queue: &mut Queue, load: Load, id: &str) -> bool {
    queue.give_away_next(load).is_some_and(|job| job.id == id) && queue.may_start(load, id)
}

fn kept(queue: &Queue) -> Vec<String> {
    queue.jobs_to_keep().into_iter().map(|job| job.id).collect()
}

fn ids(queue: &Queue) -> Vec<String> {
    queue
        .status(NOW)
        .queued_jobs
        .into_iter()
        .map(|job| job.job_id)
        .collect()
}

fn told(queue: &mut Queue) -> Vec<(JobQueueAction, QueueState, Option<usize>)> {
    queue
        .take_news()
        .into_iter()
        .filter_map(|news| match news {
            News::Changed(change) => Some((
                change.action,
                change.queue_state,
                change.updated_queue.map(|jobs| jobs.len()),
            )),
            News::Halted(_) => None,
        })
        .collect()
}

fn troubles() -> [Halt; 6] {
    [
        Halt::Ended {
            file: "a.gcode".to_owned(),
            how: Ending::Cancelled,
        },
        Halt::KlipperLeft(tiller_protocol::KlippyState::Shutdown),
        Halt::KlipperNotHeard,
        Halt::EmergencyStop,
        Halt::CancelPressed,
        Halt::NotStarted {
            file: "a.gcode".to_owned(),
            error: ApiError::QueuedFileGone,
        },
    ]
}

#[test]
fn a_complete_print_is_followed_by_the_next_job_and_each_step_is_told() {
    let mut queue = during_a_print(&["b", "c"]);

    queue.a_print_is_complete();

    let load = queue.load().unwrap();

    assert_eq!(load.cause, Cause::Completion);
    assert_eq!(queue.due_in(load), Some(job("b")));
    assert!(starts(&mut queue, load, "b"));

    queue.is_started(load, "b", NOW);

    assert_eq!(
        told(&mut queue),
        [
            (JobQueueAction::StateChanged, QueueState::Loading, None),
            (JobQueueAction::StateChanged, QueueState::Starting, None),
            (JobQueueAction::JobLoaded, QueueState::Ready, Some(1)),
        ]
    );

    queue.a_print_is_complete();

    let load = queue.load().unwrap();

    assert!(starts(&mut queue, load, "c"));

    queue.is_started(load, "c", NOW);

    assert_eq!(queue.state(), QueueState::Paused);
    assert_eq!(ids(&queue), Vec::<String>::new());
}

#[test]
fn without_automatic_transition_only_a_person_starts_a_job() {
    let mut queue = with(&["b", "c"], queue(false, false), true);

    queue.a_print_is_complete();

    assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));

    queue.start(Printer::Busy, 0);

    assert_eq!(queue.state(), QueueState::Paused);

    queue.start(Printer::Idle, 0);

    let load = queue.load().unwrap();

    assert_eq!(load.cause, Cause::Person);
    assert!(starts(&mut queue, load, "b"));

    queue.is_started(load, "b", NOW);

    assert_eq!(queue.state(), QueueState::Paused);
}

#[test]
fn after_any_trouble_the_queue_waits_until_a_person_starts_it() {
    for trouble in troubles() {
        let mut queue = during_a_print(&["b"]);

        queue.halt(&trouble, true);

        assert!(matches!(
            queue.take_news().as_slice(),
            [News::Changed(_), News::Halted(why)] if *why == trouble.to_string()
        ));

        queue.a_print_is_complete();
        queue.klipper_started_afresh();
        queue.add(jobs(&["c"]), false, true, NOW).unwrap();
        queue.a_print_is_complete();

        assert_eq!(
            (queue.state(), queue.load()),
            (QueueState::Paused, None),
            "{trouble}"
        );

        queue.start(Printer::Busy, queue.times_called_off());

        assert_eq!(queue.state(), QueueState::Ready);
    }
}

#[test]
fn any_trouble_calls_off_a_job_that_is_loading() {
    for trouble in troubles() {
        let (mut queue, load) = loading(&["b"]);

        queue.halt(&trouble, false);

        assert_eq!(queue.load(), None, "{trouble}");
        assert_eq!(queue.due_in(load), None, "{trouble}");
        assert!(!queue.may_start(load, "b"), "{trouble}");
        assert_eq!(ids(&queue), ["b"]);
    }
}

#[test]
fn a_pause_a_deletion_and_another_print_call_off_a_job_that_is_loading() {
    let interruptions: [fn(&mut Queue); 5] = [
        Queue::pause,
        |queue| queue.remove(|id| id == "b", NOW),
        |queue| queue.remove(|_| true, NOW),
        |queue| queue.add(jobs(&["d"]), true, false, NOW).unwrap(),
        |queue| queue.a_print_begins("x.gcode"),
    ];

    for interrupt in interruptions {
        let (mut queue, load) = loading(&["b", "c"]);

        interrupt(&mut queue);

        assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));
        assert!(!queue.may_start(load, "b"));
        assert!(!queue.may_start(load, "c"));
    }
}

#[test]
fn a_load_that_was_called_off_never_starts_what_a_later_one_loads() {
    let (mut queue, first) = loading(&["b"]);

    queue.pause();
    queue.start(Printer::Idle, queue.times_called_off());

    let second = queue.load().unwrap();

    assert!(!queue.may_start(first, "b"));
    assert!(starts(&mut queue, second, "b"));
}

#[test]
fn deleting_a_later_job_leaves_the_one_that_is_loading() {
    let (mut queue, load) = loading(&["b", "c"]);

    queue.remove(|id| id == "c", NOW);

    assert!(starts(&mut queue, load, "b"));
}

#[test]
fn a_job_jumped_ahead_while_loading_is_the_one_that_starts() {
    let (mut queue, load) = loading(&["b", "c"]);

    queue.jump("c", NOW).unwrap();

    assert_eq!(
        told(&mut queue),
        [(JobQueueAction::StateChanged, QueueState::Loading, Some(2))]
    );
    assert!(!queue.may_start(load, "b"));
    assert_eq!(queue.due_in(load), Some(job("c")));
    assert!(starts(&mut queue, load, "c"));
    assert!(matches!(
        queue.jump("x", NOW),
        Err(ApiError::QueuedJobMissing(_))
    ));
}

#[test]
fn a_pause_that_comes_once_the_start_is_with_klipper_holds_the_jobs_after_it() {
    let (mut queue, load) = loading(&["b", "c"]);

    assert!(starts(&mut queue, load, "b"));

    queue.pause();

    assert_eq!(queue.load(), Some(load));

    queue.is_started(load, "b", NOW);
    queue.a_print_is_complete();

    assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));
    assert_eq!(ids(&queue), ["c"]);
}

#[test]
fn a_start_asked_for_before_the_queue_was_called_off_is_not_carried_out_after() {
    let mut queue = with(&["b"], queue(true, false), false);

    let when_asked = queue.times_called_off();

    queue.pause();
    queue.start(Printer::Idle, when_asked);

    assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));
}

#[test]
fn a_start_is_not_kept_for_a_printer_that_cannot_print_now() {
    for printer in [Printer::Away, Printer::PerhapsPrinting] {
        let mut queue = with(&["b"], queue(true, false), false);

        queue.start(printer, 0);

        assert_eq!(
            (queue.state(), queue.load()),
            (QueueState::Paused, None),
            "{printer:?}"
        );
    }
}

#[test]
fn a_queue_a_person_paused_stays_so_whatever_is_added_and_however_empty_it_was() {
    let mut queue = queue(true, true);

    queue.pause();
    queue.a_print_begins("a.gcode");
    queue.add(jobs(&["b"]), false, true, NOW).unwrap();
    queue.a_print_is_complete();
    queue.klipper_started_afresh();

    assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));
}

#[test]
fn startup_loads_what_was_queued_while_klipper_was_away_and_nothing_older() {
    let mut fresh = with(&["b"], queue(true, true), false);

    fresh.klipper_started_afresh();

    assert_eq!(fresh.load().unwrap().cause, Cause::Startup);

    let mut asked_not_to = with(&["b"], queue(true, false), false);

    asked_not_to.klipper_started_afresh();

    assert_eq!(asked_not_to.load(), None);

    let mut cut_off = queue(true, true);

    cut_off.halt(&Halt::EmergencyStop, true);
    cut_off.add(jobs(&["b"]), false, false, NOW).unwrap();
    cut_off.klipper_started_afresh();

    assert_eq!(cut_off.load(), None);
}

#[test]
fn trouble_is_forgotten_once_another_print_begins_with_nothing_queued() {
    let mut queue = queue(true, false);

    queue.halt(&Halt::EmergencyStop, true);
    queue.a_print_begins("a.gcode");
    queue.add(jobs(&["b"]), false, true, NOW).unwrap();

    assert_eq!(queue.state(), QueueState::Ready);
}

#[test]
fn a_queue_that_is_full_takes_nothing_and_loses_nothing() {
    let mut queue = with(&["a", "b", "c"], queue(true, false), false);

    let refused = queue.add(jobs(&["d", "e", "f"]), false, false, NOW);

    assert!(matches!(refused, Err(ApiError::JobQueueFull(MOST))));
    assert_eq!(ids(&queue), ["a", "b", "c"]);

    queue.add(jobs(&["d", "e", "f"]), true, false, NOW).unwrap();

    assert_eq!(ids(&queue), ["d", "e", "f"]);
}

#[test]
fn what_changed_nothing_is_not_told() {
    let mut queue = with(&["b", "c"], queue(true, false), false);

    queue.remove(|id| id == "x", NOW);
    queue.jump("b", NOW).unwrap();
    queue.pause();
    queue.add(Vec::new(), false, false, NOW).unwrap();

    assert_eq!(told(&mut queue), []);
}

#[test]
fn a_job_starts_only_after_it_was_given_away_and_is_not_kept_from_then_on() {
    let (mut queue, load) = loading(&["b", "c"]);

    assert!(!queue.may_start(load, "b"));
    assert_eq!(kept(&queue), ["b", "c"]);
    assert_eq!(queue.give_away_next(load), Some(job("b")));
    assert_eq!(kept(&queue), ["c"]);
    assert_eq!(ids(&queue), ["b", "c"]);
    assert!(queue.may_start(load, "b"));

    queue.pause();

    assert_eq!(kept(&queue), ["c"]);

    queue.is_started(load, "b", NOW);

    assert_eq!(kept(&queue), ["c"]);
    assert_eq!(ids(&queue), ["c"]);
}

#[test]
fn a_job_given_away_that_did_not_start_is_kept_again() {
    let not_to_be: [fn(&mut Queue, Load); 3] = [
        |queue, _| queue.pause(),
        |queue, _| queue.a_print_begins("x.gcode"),
        |queue, load| {
            assert!(queue.may_start(load, "b"));

            queue.is_not_started(load, &Halt::EmergencyStop);
        },
    ];

    for call_off in not_to_be {
        let (mut queue, load) = loading(&["b", "c"]);

        queue.give_away_next(load).unwrap();
        call_off(&mut queue, load);

        assert_eq!(kept(&queue), ["b", "c"]);
    }
}

#[test]
fn a_job_jumped_ahead_of_the_one_given_away_is_given_away_in_its_place() {
    let (mut queue, load) = loading(&["b", "c"]);

    queue.give_away_next(load).unwrap();
    queue.jump("c", NOW).unwrap();

    assert!(!queue.may_start(load, "b"));
    assert!(!queue.may_start(load, "c"));
    assert!(starts(&mut queue, load, "c"));
    assert_eq!(kept(&queue), ["b"]);
}

#[test]
fn jobs_from_before_a_restart_wait_for_a_person_whatever_else_happens() {
    let mut queue = queue_after_a_restart(true, true, &["b", "c"]);

    queue.klipper_started_afresh();
    queue.a_print_begins("x.gcode");
    queue.add(jobs(&["d"]), false, true, NOW).unwrap();
    queue.a_print_is_complete();
    queue.klipper_started_afresh();

    assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));
    assert_eq!(ids(&queue), ["b", "c", "d"]);

    queue.start(Printer::Idle, queue.times_called_off());

    let load = queue.load().unwrap();

    assert!(starts(&mut queue, load, "b"));

    queue.is_started(load, "b", NOW);

    assert_eq!(queue.state(), QueueState::Ready);
}

#[test]
fn why_jobs_from_before_a_restart_wait_is_said_once_and_only_while_they_do() {
    let said = |queue: &mut Queue| {
        queue.say_what_a_restart_left_waiting();
        queue.take_news()
    };
    let why = [News::Halted("tillerd started again".to_owned())];

    let mut waiting = queue_after_a_restart(true, true, &["b"]);
    let mut started = queue_after_a_restart(true, true, &["b"]);
    let mut emptied = queue_after_a_restart(true, true, &["b"]);
    let mut empty = queue(true, true);

    started.start(Printer::Idle, 0);
    started.take_news();
    emptied.remove(|_| true, NOW);
    emptied.take_news();

    assert_eq!(said(&mut waiting), why);

    for queue in [&mut waiting, &mut started, &mut emptied, &mut empty] {
        assert_eq!(said(queue), []);
    }
}

fn named(ids: &[&str]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn a_new_order_keeps_every_job_as_it_was_and_starts_none() {
    let mut queue = with(&["b", "c", "d"], queue(true, true), false);

    let mut before = queue.jobs_to_keep();

    queue
        .order(&named(&["b", "c", "d"]), &named(&["d", "b", "c"]), NOW)
        .unwrap();

    assert_eq!(ids(&queue), ["d", "b", "c"]);
    assert_eq!((queue.state(), queue.load()), (QueueState::Paused, None));
    assert_eq!(
        told(&mut queue),
        [(JobQueueAction::StateChanged, QueueState::Paused, Some(3))]
    );

    before.rotate_right(1);

    assert_eq!(queue.jobs_to_keep(), before);

    let as_it_is = named(&["d", "b", "c"]);

    queue.order(&as_it_is, &as_it_is, NOW).unwrap();

    assert_eq!(told(&mut queue), []);
}

#[test]
fn an_order_made_from_another_queue_or_not_of_all_its_jobs_changes_nothing() {
    let mut queue = with(&["b", "c", "d"], queue(true, false), false);

    let present = queue.status(NOW);

    for seen in [&["b", "c"][..], &["c", "b", "d"], &["b", "c", "d", "e"]] {
        let refusal = queue.order(&named(seen), &named(&["d", "c", "b"]), NOW);

        assert!(matches!(refusal, Err(ApiError::JobQueueChanged(told)) if told == present));
    }

    for wanted in [
        &["d", "c"][..],
        &["d", "d", "c"],
        &["d", "c", "x"],
        &["b", "c", "d", "d"],
    ] {
        let refusal = queue.order(&named(&["b", "c", "d"]), &named(wanted), NOW);

        assert!(matches!(refusal, Err(ApiError::JobOrderIncomplete)));
    }

    assert_eq!(queue.status(NOW), present);
    assert_eq!(told(&mut queue), []);
}

#[test]
fn a_job_with_klipper_keeps_its_place_while_those_after_it_change_theirs() {
    let (mut queue, load) = loading(&["b", "c", "d"]);
    let seen = named(&["b", "c", "d"]);

    assert!(starts(&mut queue, load, "b"));

    queue.pause();

    assert!(matches!(
        queue.order(&seen, &named(&["c", "b", "d"]), NOW),
        Err(ApiError::QueuedJobStarting(file)) if file == "b.gcode"
    ));

    queue.order(&seen, &named(&["b", "d", "c"]), NOW).unwrap();
    queue.is_started(load, "b", NOW);

    assert_eq!(ids(&queue), ["d", "c"]);
}

#[test]
fn an_order_changed_while_the_next_job_is_loading_starts_the_one_now_in_front() {
    let (mut queue, load) = loading(&["b", "c"]);

    queue.give_away_next(load).unwrap();
    queue
        .order(&named(&["b", "c"]), &named(&["c", "b"]), NOW)
        .unwrap();

    assert_eq!(kept(&queue), ["c"]);
    assert!(!queue.may_start(load, "b"));
    assert!(starts(&mut queue, load, "c"));
    assert_eq!(kept(&queue), ["b"]);
}
