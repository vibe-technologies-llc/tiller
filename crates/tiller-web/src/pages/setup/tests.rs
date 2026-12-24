use serde_json::{Value, json};
use tiller_client::{Action, SetupHint, SetupTick, SetupWork, ShownChange};
use tiller_protocol::calls::macros::SetupStep;

use super::*;
use crate::{bench::Bench, controls::Controls, link::Sent};

const LOOK: &str = "tiller.macros.look";
const SET_UP: &str = "tiller.macros.set_up";

fn told(which: &str) -> Value {
    let all: Value = serde_json::from_str(include_str!(
        "../../../../tiller-client/fixtures/setup.json"
    ))
    .unwrap();

    all[which].clone()
}

fn bench(setup: Value) -> Bench {
    let mut bench = Bench::beside_tillerd(json!({
        "print_stats": {"filename": "", "state": "standby"},
        "extruder": {"temperature": 20.0, "target": 0.0}
    }));

    bench.answers(LOOK, setup);
    bench.answers(SET_UP, told("done"));
    bench.link.read_setup();
    bench.answer_everything();
    bench
}

fn asked(bench: &Bench) -> Vec<String> {
    bench
        .answer_everything()
        .into_iter()
        .map(|(method, _)| method)
        .collect()
}

fn step(bench: &Bench, name: &str) -> SetupStep {
    bench
        .link
        .read(SetupTick::all)
        .into_iter()
        .find(|tick| tick.step.name == name)
        .unwrap()
        .step
}

#[test]
fn a_bare_configuration_is_set_up_with_one_press_and_then_a_restart_is_offered() {
    let mut bench = bench(told("bare"));

    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let head = follow_the_setup(bench.link, SetupHead::of);
    let changes = follow_the_setup(bench.link, ShownChange::all);

    assert_eq!(changes.get_untracked().len(), 2);
    assert!(!head.get_untracked().unwrap().offers_a_restart);

    controls.press(&bench.link.read(SetupWork::as_shown), sent);

    assert_eq!(controls.question(), None);
    assert_eq!(asked(&bench), [SET_UP]);
    assert_eq!(changes.get_untracked(), []);
    assert!(head.get_untracked().unwrap().offers_a_restart);

    controls.press(&Action::RestartKlipper, sent);

    assert_eq!(controls.question().unwrap().title, "Restart Klipper?");

    controls.answer_yes();

    assert_eq!(asked(&bench), ["printer.restart"]);

    bench.answers(LOOK, told("running"));
    bench.hear(&json!({"jsonrpc": "2.0", "method": "notify_klippy_disconnected"}));
    bench.hear(&json!({"jsonrpc": "2.0", "method": "notify_klippy_ready"}));
    bench.answer_everything();

    assert!(!head.get_untracked().unwrap().offers_a_restart);
}

#[test]
fn a_tick_is_asked_about_at_once_and_nothing_is_sent_meanwhile() {
    let bench = bench(told("bare"));
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let work = follow_the_setup(bench.link, SetupWork::as_shown);

    bench.link.tick_a_step(&step(&bench, "pause_resume"), false);
    controls.press(&work.get_untracked(), sent);

    assert!(sent.read_untracked().is_none());
    assert_eq!(asked(&bench), [LOOK]);
}

#[test]
fn an_edited_copy_is_asked_about_by_name() {
    let mut setup = told("bare");

    setup["steps"][0]["step"]["kind"] = json!("replace_edited");
    setup["steps"][0]["needs_a_yes"] = json!(true);

    let bench = bench(setup);
    let controls = Controls::new(bench.link);

    controls.press(
        &bench.link.read(SetupWork::as_shown),
        RwSignal::new(None::<Sent>),
    );

    assert_eq!(asked(&bench), Vec::<String>::new());
    assert_eq!(
        controls.question().unwrap().title,
        "Replace tiller-purge.cfg?"
    );

    controls.answer_yes();

    assert_eq!(asked(&bench), [SET_UP]);
}

#[test]
fn a_look_that_shows_the_same_and_a_temperature_draw_nothing_again() {
    let mut bench = bench(told("bare"));

    let ticks = follow_the_setup(bench.link, SetupTick::all);
    let changes = follow_the_setup(bench.link, ShownChange::all);
    let drawn = StoredValue::new(0);

    let drawing = Memo::new(move |_| {
        ticks.with(|_| ());
        changes.with(|_| ());
        drawn.update_value(|drawn| *drawn += 1);
        drawn.get_value()
    });

    drawing.get_untracked();
    bench.report(&json!({"extruder": {"temperature": 210.0}}));
    bench.link.check_now();

    assert!(asked(&bench).contains(&LOOK.to_owned()));

    drawing.get_untracked();

    assert_eq!(drawn.get_value(), 1);

    bench.answers(LOOK, told("running"));
    bench.link.check_now();
    bench.answer_everything();
    drawing.get_untracked();

    assert_eq!(drawn.get_value(), 2);
}

#[test]
fn the_hint_goes_for_good_once_it_is_put_aside() {
    let mut bench = bench(told("bare"));

    bench.answers(
        "server.database.get_item",
        json!({"namespace": "tiller_setup", "key": ["put_aside"], "value": false}),
    );
    bench.link.check_now();
    bench.answer_everything();

    let hint = bench.link.follow(Feed::Topic(Topic::Setup), SetupHint::of);

    assert!(hint.get_untracked().is_some());

    bench.link.put_the_setup_aside().unwrap();

    assert_eq!(asked(&bench), ["server.database.post_item"]);
    assert_eq!(hint.get_untracked(), None);
}

#[test]
fn a_stock_moonraker_is_offered_no_page() {
    let bench = Bench::beside(
        json!({
            "klippy_connected": true,
            "klippy_state": "ready",
            "moonraker_version": "v0.9.3",
            "components": ["file_manager", "history"]
        }),
        json!({"print_stats": {"filename": "", "state": "standby"}}),
    );

    bench.link.read_setup();

    let is_offered = bench.link.follow(Feed::Printer, SetupHead::is_offered);
    let blank = follow_the_setup(bench.link, SetupBlank::of);

    assert_eq!(asked(&bench), Vec::<String>::new());
    assert!(!is_offered.get_untracked());
    assert_eq!(blank.get_untracked().unwrap().title, "Not on this server");
}
