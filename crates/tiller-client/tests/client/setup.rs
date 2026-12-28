use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, LineKind, Offer, Phase, Reason, Session, SessionOptions, SetupBlank, SetupHead,
    SetupHint, SetupReason, SetupRow, SetupTick, SetupWork, ShownChange, ShownLine, StartLines,
    Tone, Topic,
};
use tiller_protocol::calls::server::ClientKind;

const LOOK: &str = "tiller.macros.look";
const SET_UP: &str = "tiller.macros.set_up";
const NOW: Duration = Duration::from_hours(499_475);
const PURGE: &str = "tiller-purge.cfg";
const TIMELAPSE: &str = "tiller-timelapse.cfg";
const PAUSE: &str = "tiller-pause.cfg";

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    setup: Value,
    outcome: Value,
    is_put_aside: bool,
    asked: Vec<(String, Value)>,
    state: &'static str,
}

impl Bench {
    fn beside(setup: Value) -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["tiller"],
            setup,
            outcome: told("done"),
            is_put_aside: false,
            asked: Vec::new(),
            state: "ready",
        }
    }

    fn open(setup: Value) -> Self {
        Self::beside(setup).connected()
    }

    fn bare() -> Self {
        Self::open(told("bare"))
    }

    fn connected(mut self) -> Self {
        self.session.opened(NOW);
        self.session.read_setup();
        self.converse();
        self
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            self.answer(&frame);
        }
    }

    fn answer(&mut self, frame: &str) {
        let request: Value = serde_json::from_str(frame).unwrap();
        let method = request["method"].as_str().unwrap().to_owned();
        let params = request["params"].clone();

        let mut answer = self.reply(&method, &params);

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = request["id"].clone();
        self.asked.push((method, params));
        self.session.received(NOW, &answer.to_string()).unwrap();
    }

    fn reply(&mut self, method: &str, params: &Value) -> Value {
        let result = match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": self.state,
                "moonraker_version": "v0.9.3",
                "components": self.components
            }),
            "printer.info" => json!({"state": self.state, "state_message": "why"}),
            "printer.objects.list" => json!({"objects": ["print_stats", "extruder"]}),

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": "standby", "filename": ""},
                "extruder": {"temperature": 20.0, "target": 0.0}
            }}),

            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),

            "server.database.post_item" => {
                self.is_put_aside = true;
                params.clone()
            }

            "server.database.get_item" if self.is_put_aside => {
                json!({"namespace": "tiller_setup", "key": ["put_aside"], "value": true})
            }

            "server.database.get_item" => {
                return json!({"error": {"code": -32601, "message": "It does not exist"}});
            }

            LOOK => ticked(&self.setup, &params["steps"]),

            SET_UP => {
                self.setup = self.outcome["setup"].clone();
                self.outcome.clone()
            }

            _ => json!("ok"),
        };

        json!({"result": result})
    }

    fn tell(&mut self, method: &str, params: &Value) {
        let notification = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.session
            .received(NOW, &notification.to_string())
            .unwrap();
    }

    fn a_file_changes(&mut self, root: &str) {
        self.tell(
            "notify_filelist_changed",
            &json!([{
                "action": "modify_file",
                "item": {"root": root, "path": "printer.cfg", "modified": 1.0, "size": 1,
                    "permissions": "rw"}
            }]),
        );
    }

    fn times_asked(&self, method: &str) -> usize {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .count()
    }

    fn tick(&mut self, name: &str, is_on: bool) {
        let step = SetupTick::all(&self.session)
            .into_iter()
            .find(|tick| tick.step.name == name)
            .unwrap()
            .step;

        self.session.tick_a_step(&step, is_on);
    }

    fn is_on(&self, name: &str) -> bool {
        SetupTick::all(&self.session)
            .iter()
            .any(|tick| tick.step.name == name && tick.is_on)
    }

    fn work(&self) -> Action {
        SetupWork::as_shown(&self.session)
    }

    fn offer(&self) -> Offer {
        self.session.offer(&self.work())
    }

    fn head(&self) -> SetupHead {
        SetupHead::of(&self.session).unwrap()
    }
}

fn told(which: &str) -> Value {
    let all: Value = serde_json::from_str(include_str!("../../fixtures/setup.json")).unwrap();

    all[which].clone()
}

fn ticked(setup: &Value, asked: &Value) -> Value {
    let mut setup = setup.clone();

    if let Some(asked) = asked.as_array() {
        for offered in setup["steps"].as_array_mut().unwrap() {
            let is_chosen = asked.contains(&offered["step"]);

            offered["is_chosen"] = json!(is_chosen);
        }

        setup["token"] = json!(format!("for {}", asked.len()));

        if asked.is_empty() {
            setup["changes"] = json!([]);
        }
    }

    setup
}

fn edited() -> Value {
    let mut setup = told("bare");

    setup["steps"] = json!([{
        "step": {"kind": "replace_edited", "name": PURGE},
        "words": "Replace tiller-purge.cfg.",
        "is_chosen": true,
        "needs_a_yes": true,
        "refused": null
    }, {
        "step": {"kind": "add_section", "name": "pause_resume"},
        "words": "Add [pause_resume] to printer.cfg.",
        "is_chosen": false,
        "needs_a_yes": false,
        "refused": "printer.cfg cannot be written"
    }]);
    setup["macros"][0]["state"] = json!("edited");
    setup["sections"] = json!([]);
    setup
}

fn refusal(reason: SetupReason) -> Offer {
    Offer::Refused(Reason::Setup(reason))
}

#[test]
fn a_bare_configuration_is_explained_and_set_up_with_one_press_and_a_restart() {
    let mut bench = Bench::bare();

    let rows = SetupRow::all(&bench.session);
    let missing = rows
        .iter()
        .filter(|row| row.state == "Missing")
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>();
    let changes = ShownChange::all(&bench.session);

    assert_eq!(bench.session.phase(), Phase::Live);
    assert_eq!(SetupBlank::of(&bench.session), None);
    assert_eq!(
        bench.head().headline,
        "Klipper's configuration lacks something"
    );
    assert_eq!(
        missing,
        [
            PURGE,
            "[virtual_sdcard]",
            "[pause_resume]",
            "[display_status]",
            "[exclude_object]"
        ]
    );
    assert_eq!(changes[0].summary, "A new file, 12 lines");
    assert_eq!(changes[1].summary, "11 lines added");
    assert_eq!(bench.offer(), Offer::Ready);

    let work = bench.work();
    let ticket = bench.session.press(NOW, &work, None).unwrap();

    bench.asked.clear();
    bench.converse();

    let head = bench.head();
    let (method, sent) = &bench.asked[0];

    assert!(matches!(ticket.outcome(), Some(Ok(_))));
    assert_eq!(method, SET_UP);
    assert_eq!(sent["token"], told("bare")["token"]);
    assert_eq!(sent["steps"].as_array().unwrap().len(), 5);
    assert_eq!(head.tone, Tone::Good);
    assert!(head.offers_a_restart);
    assert!(head.words.contains("printer-20261224_073652.cfg"));
    assert_eq!(bench.offer(), refusal(SetupReason::NothingToChange));

    bench.setup = told("running");
    bench.tell("notify_klippy_disconnected", &json!([]));
    bench.converse();
    bench.tell("notify_klippy_ready", &json!([]));
    bench.converse();

    let head = bench.head();

    assert_eq!(
        head.headline,
        "The macros are there, but no print calls them yet"
    );
    assert!(!head.offers_a_restart);
}

#[test]
fn the_time_lapse_is_offered_but_never_ticked_or_told_as_lacking() {
    let bench = Bench::bare();

    let hint = SetupHint::of(&bench.session).unwrap();
    let rows = SetupRow::all(&bench.session);

    assert!(!bench.is_on(TIMELAPSE));
    assert!(bench.is_on(PURGE));
    assert!(!hint.words.contains(TIMELAPSE));
    assert_eq!(rows[1].state, "Not installed");
    assert_eq!(rows[1].tone, Tone::Quiet);
}

#[test]
fn a_tick_shows_at_once_and_nothing_can_be_pressed_until_its_change_is_shown() {
    let mut bench = Bench::bare();

    let shown_before = bench.work();

    bench.asked.clear();
    bench.tick("pause_resume", false);

    assert!(!bench.is_on("pause_resume"));
    assert_eq!(bench.offer(), refusal(SetupReason::BeingWorkedOut));

    bench.converse();

    assert_eq!(bench.asked[0].1["steps"].as_array().unwrap().len(), 4);
    assert_eq!(bench.offer(), Offer::Ready);
    assert_eq!(
        bench.session.offer(&shown_before),
        refusal(SetupReason::Changed)
    );

    for name in [PURGE, "virtual_sdcard", "display_status", "exclude_object"] {
        bench.tick(name, false);
    }

    bench.converse();

    assert_eq!(bench.offer(), refusal(SetupReason::NothingToChange));
}

#[test]
fn an_answer_to_ticks_from_before_is_not_shown() {
    let mut bench = Bench::bare();

    bench.asked.clear();
    bench.tick("pause_resume", false);

    let first = bench.session.next_frame().unwrap();

    bench.tick("virtual_sdcard", false);

    assert_eq!(bench.session.next_frame(), None);

    bench.answer(&first);

    assert_eq!(bench.offer(), refusal(SetupReason::BeingWorkedOut));
    assert!(!bench.is_on("virtual_sdcard"));

    bench.converse();

    assert_eq!(bench.asked[1].1["steps"].as_array().unwrap().len(), 3);
    assert_eq!(bench.offer(), Offer::Ready);
}

#[test]
fn an_edited_copy_is_replaced_only_after_a_question_that_names_it() {
    let mut bench = Bench::open(edited());

    let ticks = SetupTick::all(&bench.session);
    let work = bench.work();
    let Offer::Ask(question) = bench.offer() else {
        panic!("nothing was asked");
    };

    assert_eq!(question.title, "Replace tiller-purge.cfg?");
    assert!(ticks[0].note.is_some());
    assert_eq!(
        ticks[1].refused.as_deref(),
        Some("Not possible: printer.cfg cannot be written.")
    );
    assert!(bench.session.press(NOW, &work, None).is_err());
    assert_eq!(bench.session.next_frame(), None);
    assert!(bench.session.press(NOW, &work, Some(&question)).is_ok());
    assert_eq!(SetupHint::of(&bench.session), None);
}

#[test]
fn what_changed_meanwhile_is_shown_anew_and_says_that_nothing_was_done() {
    let mut bench = Bench::bare();
    let mut now = ticked(&told("bare"), &json!([]));

    now["token"] = json!("another");
    now["steps"][0]["is_chosen"] = json!(true);
    bench.outcome = json!({
        "is_done": false,
        "words": "Nothing was changed: a file is not as it was when this was shown",
        "copies": [],
        "setup": now
    });

    let work = bench.work();
    let ticket = bench.session.press(NOW, &work, None).unwrap();

    bench.asked.clear();
    bench.converse();

    let head = bench.head();

    assert!(matches!(ticket.outcome(), Some(Err(_))));
    assert_eq!(head.headline, "Nothing was changed");
    assert!(
        head.words
            .starts_with("A file is not as it was when this was shown. ")
    );
    assert!(bench.is_on(PURGE));
    assert!(!bench.is_on("pause_resume"));

    bench.tick("pause_resume", true);
    bench.converse();

    assert_ne!(bench.head().headline, "Nothing was changed");
}

#[test]
fn a_file_changed_elsewhere_is_read_again_and_the_same_news_wakes_nobody() {
    let mut bench = Bench::bare();

    bench.asked.clear();
    bench.session.take_changes();
    bench.a_file_changes("gcodes");
    bench.converse();

    assert_eq!(bench.times_asked(LOOK), 0);

    bench.a_file_changes("config");
    bench.converse();

    assert_eq!(bench.times_asked(LOOK), 1);
    assert!(!bench.session.take_changes().is_about(Topic::Setup));

    bench.setup = told("running");
    bench.a_file_changes("config");
    bench.converse();

    assert!(bench.session.take_changes().is_about(Topic::Setup));
}

#[test]
fn the_hint_is_put_aside_for_good_for_everybody_at_this_printer() {
    let mut bench = Bench::bare();

    let hint = SetupHint::of(&bench.session).unwrap();

    assert!(hint.words.starts_with("tiller-purge.cfg, [virtual_sdcard]"));

    bench.session.put_the_setup_aside().unwrap();
    bench.converse();

    assert_eq!(SetupHint::of(&bench.session), None);

    let mut elsewhere = Bench::beside(told("bare"));

    elsewhere.is_put_aside = true;

    assert_eq!(SetupHint::of(&elsewhere.connected().session), None);
}

#[test]
fn another_server_is_never_asked_and_offers_no_page() {
    let mut bench = Bench::beside(told("bare"));

    bench.components = vec!["file_manager"];

    let bench = bench.connected();
    let blank = SetupBlank::of(&bench.session).unwrap();

    assert_eq!(bench.times_asked(LOOK), 0);
    assert!(!SetupHead::is_offered(&bench.session));
    assert_eq!(SetupHint::of(&bench.session), None);
    assert_eq!(blank.title, "Not on this server");
    assert_eq!(bench.offer(), refusal(SetupReason::NotServed));
}

#[test]
fn what_cannot_be_set_up_says_why() {
    let mut setup = told("bare");

    for part in ["steps", "macros", "sections", "changes"] {
        setup[part] = json!([]);
    }

    setup["trouble"] = json!("the configuration is elsewhere");

    let bench = Bench::open(setup);
    let blank = SetupBlank::of(&bench.session).unwrap();

    assert_eq!(blank.words, "The configuration is elsewhere.");
    assert!(blank.can_try_again);
    assert_eq!(SetupHead::of(&bench.session), None);
    assert_eq!(SetupHint::of(&bench.session), None);
}

#[test]
fn klipper_that_does_not_start_is_set_up_all_the_same() {
    let mut bench = Bench::beside(told("bare"));

    bench.state = "error";

    let bench = bench.connected();

    assert_eq!(bench.session.phase(), Phase::Waiting);
    assert_eq!(bench.offer(), Offer::Ready);
}

#[test]
fn a_lost_connection_keeps_what_was_shown_and_offers_nothing() {
    let mut bench = Bench::bare();

    let work = bench.work();
    let ticket = bench.session.press(NOW, &work, None).unwrap();

    bench.session.closed();

    assert!(matches!(ticket.outcome(), Some(Err(_))));
    assert_eq!(SetupBlank::of(&bench.session), None);
    assert_eq!(bench.offer(), Offer::Refused(Reason::NotConnected));

    bench.asked.clear();
    bench.session.opened(NOW);
    bench.converse();

    assert_eq!(bench.times_asked(SET_UP), 0);
    assert_eq!(bench.times_asked(LOOK), 1);
}

#[test]
fn each_line_says_whether_it_is_added_removed_or_left_out() {
    let mut setup = told("bare");
    let line = |change: &str, number: usize, text: &str| json!({"change": change, "number": number, "text": text});

    setup["changes"] = json!([{"path": "printer.cfg", "is_new": false, "lines": [
        line("kept", 1, "[printer]"),
        line("removed", 2, "[old]"),
        line("added", 2, ""),
        line("kept", 3, "\tx: 1"),
        line("kept", 9, "[last]")
    ]}]);

    let bench = Bench::open(setup);
    let change = ShownChange::all(&bench.session).remove(0);
    let kinds = change
        .lines
        .iter()
        .map(|line| line.kind)
        .collect::<Vec<_>>();
    let words = change
        .lines
        .iter()
        .map(ShownLine::in_words)
        .collect::<Vec<_>>();

    assert_eq!(change.summary, "1 line added, 1 removed");
    assert_eq!(
        kinds,
        [
            LineKind::Kept,
            LineKind::Removed,
            LineKind::Added,
            LineKind::Kept,
            LineKind::LeftOut,
            LineKind::Kept
        ]
    );
    assert_eq!(words[1], "Removed, line 2: [old]");
    assert_eq!(words[2], "Added, line 2, empty");
    assert_eq!(change.lines[3].text, "    x: 1");
}

#[test]
fn what_is_copied_for_the_start_of_a_print_leaves_out_what_goes() {
    let mut setup = told("bare");

    setup["start_macro"]["is_there"] = json!(true);
    setup["start_macro"]["lines"] = json!([
        {"change": "kept", "number": 1, "text": "gcode:"},
        {"change": "removed", "number": 2, "text": "  LINE_PURGE"},
        {"change": "added", "number": 2, "text": "  TILLER_PURGE"}
    ]);

    let start = StartLines::of(&Bench::open(setup).session).unwrap();
    let copied = start.copied.unwrap();

    assert_eq!(copied.text, "gcode:\n  TILLER_PURGE\n");
    assert_eq!(start.lines.len(), 3);

    let mut ready = told("running");

    ready["start_macro"]["is_ready"] = json!(true);
    ready["start_macro"]["lines"] = json!([]);

    let bench = Bench::open(ready);

    assert_eq!(StartLines::of(&bench.session).unwrap().copied, None);
    assert_eq!(bench.head().headline, "Klipper has all that tiller needs");
}

#[test]
fn the_macros_of_a_pause_are_offered_unticked_and_say_why_where_somebody_has_their_own() {
    let mut taken = told("bare");

    taken["steps"][2]["refused"] = json!("mainsail.cfg has PAUSE");
    taken["macros"][2]["state"] = json!("among_others");

    let pause_in = |bench: &Bench| {
        SetupTick::all(&bench.session)
            .into_iter()
            .find(|tick| tick.step.name == PAUSE)
            .unwrap()
    };
    let row_in = |bench: &Bench| SetupRow::all(&bench.session).remove(2);

    let (offered, taken) = (Bench::bare(), Bench::open(taken));

    assert!(!pause_in(&offered).is_on);
    assert_eq!(pause_in(&offered).refused, None);
    assert_eq!(row_in(&offered).state, "Not installed");
    assert_eq!(
        pause_in(&taken).refused.as_deref(),
        Some("Not possible: mainsail.cfg has PAUSE.")
    );
    assert_eq!(row_in(&taken).tone, Tone::Quiet);
}
