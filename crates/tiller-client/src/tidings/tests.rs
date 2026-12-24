use serde_json::{Value, json};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::*;
use crate::{Action, SessionOptions};

const START: Duration = Duration::from_secs(1_700_000_000);
const FILE: &str = "parts/benchy.gcode";
const RUNOUT: &str = "filament_switch_sensor runout";

struct Bench {
    session: Session,
    tidings: Tidings,
    now: Duration,
    klippy: &'static str,
    klippers_words: &'static str,
    status: Value,
}

impl Bench {
    fn unconnected(state: &str, spent: f64) -> Self {
        let options = SessionOptions {
            overview_only: true,
            ..SessionOptions::new("tiller-test", "0.1.0", ClientKind::Other)
        };

        Self {
            session: Session::new(options),
            tidings: Tidings::default(),
            now: START,
            klippy: "ready",
            klippers_words: "",
            status: json!({
                "webhooks": {"state": "ready", "state_message": ""},
                "print_stats": {
                    "state": state,
                    "filename": FILE,
                    "message": "",
                    "total_duration": spent
                },
                "pause_resume": {"is_paused": state == "paused"},
                RUNOUT: {"enabled": true, "filament_detected": true}
            }),
        }
    }

    fn at(state: &str, spent: f64) -> Self {
        let mut bench = Self::unconnected(state, spent);

        assert_eq!(bench.opens(), None);
        bench
    }

    fn passes(&mut self, seconds: u64) {
        self.now += Duration::from_secs(seconds);
    }

    fn looks(&mut self) -> Option<Tiding> {
        self.tidings.look(&self.session, self.now)
    }

    fn opens(&mut self) -> Option<Tiding> {
        self.session.opened(self.now);
        self.converses();
        self.looks()
    }

    fn converses(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.connection.identify" => json!({"connection_id": 1}),
                "server.info" => json!({"klippy_connected": true, "klippy_state": self.klippy}),

                "printer.info" => {
                    json!({"state": self.klippy, "state_message": self.klippers_words})
                }

                "printer.objects.list" => {
                    json!({"objects": self.status.as_object().unwrap().keys().collect::<Vec<_>>()})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": self.status}),
                _ => json!("ok"),
            };

            let answer = json!({"jsonrpc": "2.0", "id": request.id, "result": result});

            self.session
                .received(self.now, &answer.to_string())
                .unwrap();
        }
    }

    fn keeps(&mut self, news: &Value) {
        for (object, fields) in news.as_object().unwrap() {
            for (field, value) in fields.as_object().unwrap() {
                self.status[object][field] = value.clone();
            }
        }
    }

    fn reports(&mut self, news: &Value) -> Option<Tiding> {
        let frame = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [news, 1.0]
        });

        self.keeps(news);
        self.session.received(self.now, &frame.to_string()).unwrap();
        self.looks()
    }

    fn becomes(&mut self, state: &str) -> Option<Tiding> {
        self.reports(&json!({
            "print_stats": {"state": state},
            "pause_resume": {"is_paused": state == "paused"}
        }))
    }

    fn hears(&mut self, method: &str) -> Option<Tiding> {
        let frame = json!({"jsonrpc": "2.0", "method": method});

        self.session.received(self.now, &frame.to_string()).unwrap();
        self.looks()
    }

    fn loses_the_link(&mut self) -> Option<Tiding> {
        self.session.closed();
        self.looks()
    }
}

fn told(kind: TidingKind, title: &str, words: &str) -> Tiding {
    Tiding {
        kind,
        title: title.to_owned(),
        words: words.to_owned(),
    }
}

fn finished(words: &str) -> Tiding {
    told(TidingKind::Finished, "Finished: benchy.gcode", words)
}

fn paused() -> Tiding {
    told(
        TidingKind::Paused,
        "Paused: benchy.gcode",
        "It waits for you to resume it.",
    )
}

#[test]
fn a_print_that_finishes_is_told_once() {
    let mut bench = Bench::at("printing", 100.0);

    bench.passes(60);

    let news = bench.reports(&json!({
        "print_stats": {"state": "complete", "total_duration": 160.0}
    }));

    assert_eq!(news, Some(finished("It took 2 min 40 s.")));
    assert_eq!(bench.looks(), None);
    assert_eq!(bench.becomes("standby"), None);
}

#[test]
fn a_printer_already_standing_so_is_nothing_to_tell_on_connecting() {
    for state in [
        "standby",
        "printing",
        "paused",
        "complete",
        "cancelled",
        "error",
    ] {
        let mut bench = Bench::at(state, 100.0);

        bench.passes(30);

        assert_eq!(bench.looks(), None, "{state}");
        assert_eq!(bench.tidings.look_again_at(), None, "{state}");
    }
}

#[test]
fn a_failed_print_is_told_in_klippers_words_and_a_cancelled_one_is_not_told() {
    let mut failing = Bench::at("printing", 100.0);
    let mut silent = Bench::at("printing", 100.0);
    let mut cancelled = Bench::at("printing", 100.0);

    let news = failing.reports(&json!({
        "print_stats": {"state": "error", "message": "Move out of range:\n 250.0"}
    }));

    assert_eq!(
        news,
        Some(told(
            TidingKind::Failed,
            "Failed: benchy.gcode",
            "Klipper says: Move out of range: 250.0"
        ))
    );
    assert_eq!(
        silent.becomes("error").unwrap().words,
        "Klipper gave up the print and did not say why."
    );
    assert_eq!(cancelled.becomes("cancelled"), None);
}

#[test]
fn a_pause_is_told_once_it_has_lasted_and_a_short_one_is_not() {
    let mut bench = Bench::at("printing", 100.0);

    assert_eq!(bench.becomes("paused"), None);
    assert_eq!(
        bench.tidings.look_again_at(),
        Some(bench.now + Duration::from_secs(10))
    );

    bench.passes(3);

    assert_eq!(bench.becomes("printing"), None);
    assert_eq!(bench.tidings.look_again_at(), None);
    assert_eq!(bench.becomes("paused"), None);

    bench.passes(10);

    assert_eq!(bench.looks(), Some(paused()));

    bench.passes(600);

    assert_eq!(bench.looks(), None);
}

#[test]
fn a_second_pause_of_the_same_print_is_told_again() {
    let mut bench = Bench::at("printing", 100.0);

    bench.becomes("paused");
    bench.passes(10);
    bench.looks().unwrap();
    bench.becomes("printing");
    bench.passes(10);

    assert_eq!(bench.looks(), None);
    assert_eq!(bench.becomes("paused"), None);

    bench.passes(10);

    assert_eq!(bench.looks(), Some(paused()));
}

#[test]
fn filament_that_runs_out_is_one_thing_together_with_the_pause_it_causes() {
    let mut bench = Bench::at("printing", 100.0);

    assert_eq!(
        bench.reports(&json!({RUNOUT: {"filament_detected": false}})),
        None
    );

    bench.passes(1);

    assert_eq!(bench.becomes("paused"), None);

    bench.passes(9);

    assert_eq!(
        bench.looks(),
        Some(told(
            TidingKind::FilamentOut,
            "Out of filament: benchy.gcode",
            "The filament ran out, says the sensor Runout. It waits for you to resume it."
        ))
    );

    bench.passes(60);

    assert_eq!(bench.looks(), None);
}

#[test]
fn a_sensor_that_never_saw_filament_or_does_not_watch_says_nothing() {
    let mut empty = Bench::unconnected("printing", 100.0);
    let mut unwatched = Bench::unconnected("printing", 100.0);

    empty.keeps(&json!({RUNOUT: {"filament_detected": false}}));
    unwatched.keeps(&json!({RUNOUT: {"enabled": false}}));
    empty.opens();
    unwatched.opens();
    unwatched.reports(&json!({RUNOUT: {"filament_detected": false}}));

    for bench in [&mut empty, &mut unwatched] {
        bench.passes(60);

        assert_eq!(bench.looks(), None);
        assert_eq!(bench.tidings.look_again_at(), None);
    }
}

#[test]
fn a_print_that_ended_while_the_link_was_gone_is_told_once_on_return() {
    let mut bench = Bench::at("printing", 100.0);

    assert_eq!(bench.loses_the_link(), None);

    bench.passes(600);
    bench.keeps(&json!({"print_stats": {"state": "complete", "total_duration": 400.0}}));

    assert_eq!(
        bench.opens(),
        Some(finished("It took 6 min 40 s. That was 5 min 00 s ago."))
    );
    assert_eq!(bench.loses_the_link(), None);
    assert_eq!(bench.opens(), None);
}

#[test]
fn what_cannot_be_shown_to_be_the_same_print_is_not_told_on_return() {
    let another_file = json!({"print_stats": {"state": "complete", "filename": "cube.gcode"}});
    let shorter = json!({"print_stats": {"state": "complete", "total_duration": 50.0}});
    let longer = json!({"print_stats": {"state": "complete", "total_duration": 5000.0}});
    let reset = json!({"print_stats": {"state": "standby", "filename": ""}});

    for news in [another_file, shorter, longer, reset] {
        let mut bench = Bench::at("printing", 100.0);

        bench.loses_the_link();
        bench.passes(600);
        bench.keeps(&news);

        assert_eq!(bench.opens(), None, "{news}");
    }
}

#[test]
fn nothing_is_told_twice_after_a_reconnect() {
    let mut bench = Bench::at("printing", 100.0);

    bench.becomes("paused");
    bench.passes(10);

    assert_eq!(bench.looks(), Some(paused()));

    bench.loses_the_link();
    bench.passes(60);
    bench.keeps(&json!({"print_stats": {"total_duration": 170.0}}));

    assert_eq!(bench.opens(), None);

    bench.passes(60);

    assert_eq!(bench.looks(), None);
}

#[test]
fn a_print_found_paused_after_the_link_was_gone_is_told_if_it_is_the_same() {
    let mut same = Bench::at("printing", 100.0);
    let mut another = Bench::at("printing", 100.0);

    for (bench, spent) in [(&mut same, 150.0), (&mut another, 20.0)] {
        bench.loses_the_link();
        bench.passes(60);
        bench.keeps(&json!({
            "print_stats": {"state": "paused", "total_duration": spent},
            "pause_resume": {"is_paused": true}
        }));

        assert_eq!(bench.opens(), None);

        bench.passes(10);
    }

    assert_eq!(same.looks(), Some(paused()));
    assert_eq!(another.looks(), None);
}

#[test]
fn a_shutdown_during_a_print_waits_a_moment_for_klippers_words() {
    let mut told_at_once = Bench::at("printing", 100.0);
    let mut never_told = Bench::at("printing", 100.0);
    let mut idle = Bench::at("standby", 0.0);

    told_at_once.klippy = "shutdown";

    assert_eq!(told_at_once.hears("notify_klippy_shutdown"), None);

    told_at_once.klippers_words = "MCU 'mcu' shutdown: Timer too close\nTry again";
    told_at_once.converses();

    assert_eq!(
        told_at_once.looks(),
        Some(told(
            TidingKind::Failed,
            "Failed: benchy.gcode",
            "Klipper shut down: MCU 'mcu' shutdown: Timer too close. Try again"
        ))
    );
    assert_eq!(told_at_once.looks(), None);

    assert_eq!(never_told.hears("notify_klippy_shutdown"), None);
    assert_eq!(
        never_told.tidings.look_again_at(),
        Some(START + Duration::from_secs(3))
    );

    never_told.passes(3);

    assert_eq!(never_told.looks().unwrap().words, "Klipper shut down.");
    assert_eq!(idle.hears("notify_klippy_shutdown"), None);

    idle.passes(60);

    assert_eq!(idle.looks(), None);
}

#[test]
fn a_klipper_that_comes_back_without_its_print_is_told_and_one_reset_by_hand_is_not() {
    let mut restarted = Bench::at("printing", 100.0);
    let mut reset = Bench::at("printing", 100.0);

    assert_eq!(restarted.hears("notify_klippy_disconnected"), None);

    restarted.keeps(&json!({"print_stats": {"state": "standby", "filename": ""}}));
    restarted.passes(5);
    restarted.hears("notify_klippy_ready");
    restarted.converses();

    let news = restarted.looks().unwrap();

    assert_eq!(news.kind, TidingKind::Failed);
    assert_eq!(news.title, "No longer printing: benchy.gcode");
    assert_eq!(reset.becomes("standby"), None);
}

#[test]
fn what_the_person_did_in_this_app_is_not_told() {
    let mut pausing = Bench::at("printing", 100.0);
    let mut typing = Bench::at("printing", 100.0);
    let mut stopping = Bench::at("printing", 100.0);

    pausing
        .session
        .press(pausing.now, &Action::Pause, None)
        .unwrap();
    typing.session.send_typed(typing.now, "pause").unwrap();
    stopping.session.emergency_stop().unwrap();

    for bench in [&mut pausing, &mut typing] {
        bench.converses();
        bench.passes(2);

        assert_eq!(bench.becomes("paused"), None);

        bench.passes(10);

        assert_eq!(bench.looks(), None);
        assert_eq!(bench.tidings.look_again_at(), None);
    }

    assert_eq!(stopping.hears("notify_klippy_shutdown"), None);

    stopping.passes(3);

    assert_eq!(stopping.looks(), None);
    assert_eq!(stopping.tidings.look_again_at(), None);
}

#[test]
fn a_pause_klipper_refused_or_one_long_ago_explains_nothing() {
    let mut refused = Bench::at("printing", 100.0);
    let mut long_ago = Bench::at("printing", 100.0);

    for bench in [&mut refused, &mut long_ago] {
        bench
            .session
            .press(bench.now, &Action::Pause, None)
            .unwrap();
    }

    let request: Request = serde_json::from_str(&refused.session.next_frame().unwrap()).unwrap();
    let refusal = json!({
        "jsonrpc": "2.0",
        "id": request.id,
        "error": {"code": 400, "message": "Print already paused"}
    });

    refused
        .session
        .received(refused.now, &refusal.to_string())
        .unwrap();
    long_ago.converses();
    long_ago.passes(180);

    for bench in [&mut refused, &mut long_ago] {
        assert_eq!(bench.becomes("paused"), None);

        bench.passes(10);

        assert_eq!(bench.looks(), Some(paused()));
    }
}

#[test]
fn what_was_followed_and_done_outlives_the_connection_it_came_over() {
    let mut bench = Bench::at("printing", 100.0);

    bench
        .session
        .press(bench.now, &Action::Pause, None)
        .unwrap();
    bench.looks();

    let mut next = Bench::unconnected("paused", 105.0);

    next.passes(5);
    next.tidings = bench.tidings;

    assert_eq!(next.opens(), None);

    next.passes(20);

    assert_eq!(next.looks(), None);
    assert_eq!(next.becomes("complete").unwrap().kind, TidingKind::Finished);
}

#[test]
fn a_new_print_right_after_another_is_followed_as_its_own() {
    let mut bench = Bench::at("printing", 5000.0);

    bench.becomes("paused");
    bench.passes(10);
    bench.looks().unwrap();

    let restarted = json!({
        "print_stats": {"state": "printing", "total_duration": 1.0},
        "pause_resume": {"is_paused": false}
    });

    assert_eq!(bench.reports(&restarted), None);
    assert_eq!(bench.becomes("paused"), None);

    bench.passes(10);

    assert_eq!(bench.looks(), Some(paused()));
}

#[test]
fn names_are_plain_text_on_one_line_and_of_bounded_length() {
    let mut bench = Bench::unconnected("printing", 100.0);
    let name = format!("a\n\u{202e}<b>{}.gcode", "x".repeat(500));

    bench.keeps(&json!({"print_stats": {"filename": name}}));
    bench.opens();

    let news = bench
        .becomes("complete")
        .unwrap()
        .at_printer(&format!("Voron\n{}", "y".repeat(500)));

    assert!(news.title.starts_with("Voron yyy"));
    assert!(news.title.contains(" · Finished: a <b>xxx"));
    assert!(news.title.chars().count() < 250);
}

#[test]
fn lines_of_klipper_read_as_sentences_and_one_broken_in_the_middle_stays_whole() {
    let two = "Extrude below minimum temp\nSee the 'min_extrude_temp' config option for details";
    let broken =
        "Once corrected, use the\n\"FIRMWARE_RESTART\" command\n\nto reset.\nPrinter is halted";

    assert_eq!(
        in_klippers_words(two),
        "Extrude below minimum temp. See the 'min_extrude_temp' config option for details"
    );
    assert_eq!(
        in_klippers_words(broken),
        "Once corrected, use the \"FIRMWARE_RESTART\" command to reset. Printer is halted"
    );
}
