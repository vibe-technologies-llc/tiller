use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{
    Endstops, Load, MachineBlank, MachineDeed, MachineNote, Plot, PowerRow, ServiceRow, Session,
    Topic,
};

use crate::{
    bench::Bench,
    controls::Controls,
    link::{Feed, Link, Sent},
};

const PLOT: Plot = Plot {
    width: 300.0,
    height: 48.0,
    span: Load::SPAN,
};

fn bench(state: &str) -> Bench {
    let server = json!({
        "klippy_connected": true,
        "klippy_state": "ready",
        "moonraker_version": "tiller-0.1.0",
        "components": ["tiller", "power"],
        "warnings": ["something is amiss"]
    });

    let mut bench = Bench::beside(
        server,
        json!({"print_stats": {"filename": "benchy.gcode", "state": state}}),
    );

    bench.answers(
        "machine.system_info",
        json!({"system_info": {
            "provider": "systemd_dbus",
            "cpu_info": {"cpu_count": 4, "total_memory": 4_000_000},
            "available_services": ["klipper", "crowsnest"],
            "service_state": {
                "klipper": running(),
                "crowsnest": {"active_state": "failed", "sub_state": "failed"}
            },
            "instance_ids": {"moonraker": "tillerd", "klipper": "klipper"}
        }}),
    );
    bench.answers("machine.proc_stats", stats(12.0));
    bench.answers(
        "machine.device_power.devices",
        json!({"devices": [device("psu", "on", true), device("lamp", "off", false)]}),
    );
    bench.answers("machine.device_power.post_device", json!({"lamp": "on"}));
    bench.answers(
        "printer.query_endstops.status",
        json!({"x": "TRIGGERED", "y": "open"}),
    );
    bench.link.read_computer();
    bench.answer_everything();
    bench
}

fn running() -> Value {
    json!({"active_state": "active", "sub_state": "running"})
}

fn device(name: &str, status: &str, is_locked: bool) -> Value {
    json!({
        "device": name,
        "status": status,
        "locked_while_printing": is_locked,
        "type": "gpio"
    })
}

fn stats(processor: f64) -> Value {
    json!({
        "system_cpu_usage": {"cpu": processor},
        "system_memory": {"total": 4_000_000, "used": 1_000_000}
    })
}

fn tell(bench: &Bench, method: &str, params: &Value) {
    bench.hear(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
}

fn restart(name: &str) -> MachineDeed {
    MachineDeed::RestartService {
        name: name.to_owned(),
    }
}

fn counted<T>(
    link: Link,
    feed: Feed,
    read: impl Fn(&Session) -> T + Send + Sync + 'static,
) -> (Memo<T>, Memo<()>, Arc<AtomicUsize>)
where
    T: PartialEq + Send + Sync + 'static,
{
    let times = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&times);

    let shown = link.follow(feed, read);
    let drawn = Memo::new(move |_| {
        shown.track();
        counting.fetch_add(1, Ordering::Relaxed);
    });

    drawn.get_untracked();
    (shown, drawn, times)
}

#[test]
fn the_page_is_filled_once_the_computer_has_answered() {
    let bench = bench("standby");
    let link = bench.link;

    let blank = link.follow(Feed::Printer, MachineBlank::of);
    let load = link.follow(Feed::Topic(Topic::Load), |session| Load::of(session, PLOT));
    let marked = link.follow(Feed::Printer, MachineNote::mark);

    assert_eq!(blank.get_untracked(), None);
    assert_eq!(load.get_untracked().unwrap().curves.len(), 2);
    assert_eq!(marked.get_untracked().as_deref(), Some("1 warning"));
}

#[test]
fn a_service_that_starts_is_drawn_and_the_same_word_twice_is_not() {
    let bench = bench("standby");
    let (rows, drawn, times) = counted(bench.link, Feed::Printer, ServiceRow::all);

    let state_of = |name: &str| {
        rows.get_untracked()
            .into_iter()
            .flatten()
            .find(|row| row.name == name)
            .unwrap()
            .headline
    };

    assert_eq!(state_of("crowsnest"), "Failed");

    for _ in 0..2 {
        tell(
            &bench,
            "notify_service_state_changed",
            &json!([{"crowsnest": running()}]),
        );
        drawn.get_untracked();
    }

    assert_eq!(state_of("crowsnest"), "Running");
    assert_eq!(times.load(Ordering::Relaxed), 2);
}

#[test]
fn a_second_of_load_draws_nothing_of_what_stands_beside_it() {
    let bench = bench("standby");
    let (_, services, times) = counted(bench.link, Feed::Printer, ServiceRow::all);
    let load = bench
        .link
        .follow(Feed::Topic(Topic::Load), |session| Load::of(session, PLOT));

    assert_eq!(load.get_untracked().unwrap().curves[0].now, "12 %");

    tell(&bench, "notify_proc_stat_update", &json!([stats(60.0)]));
    services.get_untracked();

    assert_eq!(load.get_untracked().unwrap().curves[0].now, "60 %");
    assert_eq!(times.load(Ordering::Relaxed), 1);
}

#[test]
fn a_restart_of_klipper_is_greyed_out_with_the_reason_during_a_print() {
    let bench = bench("printing");
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);

    let refused = |deed: MachineDeed| {
        bench.link.read(|session| {
            session
                .offer(&deed.action())
                .reason()
                .map(ToString::to_string)
        })
    };

    assert_eq!(
        refused(restart("klipper")).as_deref(),
        Some("Not during a print")
    );
    assert_eq!(refused(restart("crowsnest")), None);
    assert_eq!(
        bench.link.read(MachineDeed::shared_refusal).as_deref(),
        Some("Not during a print")
    );

    controls.press(&restart("klipper").action(), sent);

    assert_eq!(controls.question(), None);
    assert_eq!(bench.answer_everything(), []);
}

#[test]
fn a_relay_is_switched_and_shown_as_somebody_else_leaves_it() {
    let bench = bench("standby");
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let rows = bench.link.follow(Feed::Printer, PowerRow::all);

    let lamp = || {
        rows.get_untracked()
            .into_iter()
            .flatten()
            .find(|row| row.name == "lamp")
            .unwrap()
    };

    controls.press(&lamp().next().unwrap().action(), sent);

    assert_eq!(controls.question(), None);
    assert_eq!(
        bench.answer_everything(),
        [(
            "machine.device_power.post_device".to_owned(),
            json!({"device": "lamp", "action": "on"})
        )]
    );
    assert_eq!(lamp().is_on, Some(true));

    controls.press(&lamp().next().unwrap().action(), sent);

    assert_eq!(controls.question().unwrap().title, "Switch lamp off?");

    tell(
        &bench,
        "notify_power_changed",
        &json!([device("lamp", "off", false)]),
    );

    assert_eq!(lamp().is_on, Some(false));
}

#[test]
fn the_endstops_are_asked_on_a_press_and_not_before() {
    let bench = bench("standby");
    let controls = Controls::new(bench.link);
    let asked = bench
        .link
        .follow(Feed::Printer, |session| Endstops::of(session, |_| 0));

    assert_eq!(asked.get_untracked(), None);

    controls.press(&MachineDeed::AskEndstops.action(), RwSignal::new(None));
    bench.answer_everything();

    let shown = asked.get_untracked().unwrap();

    assert_eq!(shown.rows[0].state, "Triggered");
    assert_eq!(shown.rows[1].state, "Open");
}

#[test]
fn coming_back_to_the_page_asks_for_what_may_have_changed_and_not_for_the_devices() {
    let bench = bench("standby");

    bench.link.check_now();

    let mut asked: Vec<_> = bench
        .answer_everything()
        .into_iter()
        .map(|(method, _)| method)
        .collect();

    asked.sort_unstable();

    assert_eq!(
        asked,
        [
            "machine.device_power.devices",
            "machine.system_info",
            "server.info",
            "server.info"
        ]
    );
}
