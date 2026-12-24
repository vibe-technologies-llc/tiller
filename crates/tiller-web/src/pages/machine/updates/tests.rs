use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{Action, MachineNote, UpdateDeed, UpdateRow};

use crate::{
    bench::Bench,
    controls::Controls,
    link::{Feed, Sent},
};

const STATUS: &str = "machine.update.status";
const LOSSES: &str = "tiller.updates.recovery";

fn status(behind: u32) -> Value {
    let commits: Vec<_> = (0..behind)
        .map(|number| {
            json!({
                "sha": format!("{number:040}"), "author": "Ada", "date": "1798106400",
                "subject": "Say it shorter", "message": "", "tag": null
            })
        })
        .collect();

    json!({"busy": false, "version_info": {"klipper": {
        "configured_type": "git_repo", "name": "klipper", "is_valid": true,
        "version": "v0.13.0-1", "remote_version": "v0.13.0-9", "rollback_version": "v0.12.0",
        "commits_behind": commits, "commits_behind_count": behind
    }}})
}

fn bench(state: &str) -> Bench {
    let server = json!({
        "klippy_connected": true, "klippy_state": "ready", "moonraker_version": "tiller-0.1.0",
        "components": ["tiller", "update_manager"]
    });
    let mut bench = Bench::beside(
        server,
        json!({"print_stats": {"filename": "benchy.gcode", "state": state}}),
    );

    bench.answers(STATUS, status(2));
    bench.answers(
        LOSSES,
        json!({"name": "klipper", "thrown_away": {"files": ["klippy/mine.py"], "commits": []}}),
    );
    bench.link.read_updates();
    bench.answer_everything();
    bench
}

fn step(bench: &Bench, message: &str, complete: bool) {
    bench.hear(&json!({
        "jsonrpc": "2.0", "method": "notify_update_response", "params": [{
            "application": "klipper", "proc_id": 1, "message": message, "complete": complete
        }]
    }));
}

fn forward() -> Action {
    UpdateDeed::Forward {
        name: "klipper".to_owned(),
    }
    .into()
}

fn recover() -> Action {
    UpdateDeed::Recover {
        name: "klipper".to_owned(),
        is_hard: false,
    }
    .into()
}

#[test]
fn an_update_is_asked_about_sent_once_and_followed_to_its_failure() {
    let bench = bench("standby");
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let run = super::follow_the_run(bench.link);

    assert_eq!(run.get_untracked(), None);

    controls.press(&forward(), sent);

    let question = controls.question().unwrap();

    assert_eq!(question.title, "Update klipper?");
    assert_eq!(bench.answer_everything(), []);

    controls.answer_yes();
    step(&bench, "Restarting klipper...", false);

    assert!(run.get_untracked().unwrap().is_under_way);

    step(
        &bench,
        "Error: klipper is as it was before, since it failed: pip gave up",
        true,
    );

    assert_eq!(
        run.get_untracked().unwrap().headline,
        "The update of klipper failed, and all is as it was before"
    );

    let asked = bench.answer_everything();
    let updates = asked
        .iter()
        .filter(|(method, _)| method == "machine.update.klipper");

    assert_eq!(updates.count(), 1);
}

#[test]
fn the_question_of_a_recovery_fills_in_what_is_lost_and_only_then_takes_a_yes() {
    let bench = bench("standby");
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);

    controls.press(&recover(), sent);
    controls.answer_yes();

    let early = controls.question();

    controls.press(&recover(), sent);

    let asked = bench.answer_everything();

    controls.show_what_was_looked_up(
        bench
            .link
            .read(|session| session.offer(&recover()).question().cloned()),
    );

    let question = controls.question().unwrap();

    assert_eq!(early, None);
    assert!(asked.iter().all(|(method, _)| method == LOSSES));
    assert!(question.consequence.contains("klippy/mine.py"));

    controls.answer_yes();

    assert_eq!(bench.answer_everything()[0].0, "machine.update.recover");
}

#[test]
fn a_print_greys_every_deed_out_with_its_reason() {
    let bench = bench("printing");

    for action in [forward(), recover(), UpdateDeed::Look.into()] {
        let refused = bench
            .link
            .read(|session| session.offer(&action).reason().map(ToString::to_string));

        assert_eq!(refused.as_deref(), Some("Not during a print"));
    }
}

#[test]
fn a_reading_that_changes_nothing_shown_draws_nothing() {
    let bench = bench("standby");
    let times = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&times);

    let rows = bench
        .link
        .follow(Feed::Printer, |session| UpdateRow::all(session, |_| 0));
    let drawn = Memo::new(move |_| {
        let _drawn_from = rows.read();

        counting.fetch_add(1, Ordering::Relaxed);
    });

    drawn.get_untracked();
    bench.link.check_now();
    bench.answer_everything();
    bench.hear(&json!({
        "jsonrpc": "2.0", "method": "notify_update_refreshed", "params": [status(2)]
    }));
    step(&bench, "Fetching", false);
    drawn.get_untracked();

    assert_eq!(times.load(Ordering::Relaxed), 1);

    bench.hear(&json!({
        "jsonrpc": "2.0", "method": "notify_update_refreshed", "params": [status(0)]
    }));

    let headline = rows.get_untracked()[0].headline.clone();

    drawn.get_untracked();

    assert_eq!(headline, "Up to date");
    assert_eq!(times.load(Ordering::Relaxed), 2);
    assert_eq!(rows.get_untracked()[0].headline, "Up to date");
}

#[test]
fn an_update_that_waits_marks_nothing() {
    let bench = bench("standby");

    assert_eq!(bench.link.read(MachineNote::mark), None);
}
