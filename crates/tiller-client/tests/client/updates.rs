use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, CallError, MachineNote, Phase, Question, Reason, Session, SessionError, SessionOptions,
    ShownRun, UpdateDeed, UpdateReason, UpdateRow, UpdatesBlank, UpdatesHead,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(499_475);
const STATUS: &str = "machine.update.status";
const LOSSES: &str = "tiller.updates.recovery";
const NOTHING_ASKED: [Value; 0] = [];

#[derive(PartialEq, Eq)]
enum Beside {
    Ours,
    Stock,
}

struct Bench {
    session: Session,
    now: Duration,
    beside: Beside,
    has_updates: bool,
    is_printing: bool,
    is_busy: bool,
    warnings: Vec<&'static str>,
    programs: Value,
    losses: Value,
    holds: Vec<&'static str>,
    held: Vec<Request>,
    refusals: Vec<(&'static str, &'static str)>,
    asked: Vec<(String, Value)>,
}

fn commit(number: u32, subject: &str) -> Value {
    json!({
        "sha": format!("{number:08x}aaaaaaaa"), "author": "Ada", "date": "1798106400",
        "subject": subject, "message": "", "tag": null
    })
}

fn repository(name: &str, behind: u32) -> Value {
    let commits: Vec<_> = (0..behind)
        .map(|number| commit(number, "Say it shorter"))
        .collect();

    json!({
        "configured_type": "git_repo", "name": name, "is_valid": true, "version": "v0.13.0-1",
        "remote_version": if behind > 0 { "v0.13.0-9" } else { "v0.13.0-1" },
        "rollback_version": "v0.13.0-1", "branch": "master", "repo_detected": true,
        "commits_behind": commits, "commits_behind_count": behind
    })
}

fn release(kind: &str, version: &str, newest: &str) -> Value {
    json!({
        "configured_type": kind, "name": "a", "version": version, "remote_version": newest,
        "is_valid": true
    })
}

fn forward(name: &str) -> Action {
    UpdateDeed::Forward {
        name: name.to_owned(),
    }
    .into()
}

fn back(name: &str) -> Action {
    UpdateDeed::Back {
        name: name.to_owned(),
    }
    .into()
}

fn recover(name: &str, is_hard: bool) -> Action {
    UpdateDeed::Recover {
        name: name.to_owned(),
        is_hard,
    }
    .into()
}

impl Bench {
    fn new() -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            now: NOW,
            beside: Beside::Ours,
            has_updates: true,
            is_printing: false,
            is_busy: false,
            warnings: Vec::new(),
            programs: json!({"klipper": repository("klipper", 2)}),
            losses: json!({
                "name": "klipper", "branch": "master", "version": "v0.13.0-1",
                "thrown_away": {"files": ["klippy/extras/mine.py"], "commits": ["aaaaaaaa Mine"]}
            }),
            holds: Vec::new(),
            held: Vec::new(),
            refusals: Vec::new(),
            asked: Vec::new(),
        }
    }

    fn stock(mut self) -> Self {
        self.beside = Beside::Stock;
        self
    }

    fn with(mut self, name: &str, program: Value) -> Self {
        self.programs[name] = program;
        self
    }

    fn told_of_klipper(mut self, key: &str, value: Value) -> Self {
        self.programs["klipper"][key] = value;
        self
    }

    fn printing(mut self) -> Self {
        self.is_printing = true;
        self
    }

    fn open(mut self) -> Self {
        self.connect();
        self
    }

    fn connect(&mut self) {
        self.session.opened(self.now);
        self.session.read_updates();
        self.converse();

        assert_eq!(self.session.phase(), Phase::Live);
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let params = serde_json::to_value(&request).unwrap()["params"].clone();

            self.asked.push((request.method.clone(), params));

            if self.holds.contains(&request.method.as_str()) {
                self.held.push(request);
            } else {
                self.answer(&request);
            }
        }
    }

    fn answer_what_was_held(&mut self) {
        self.holds.clear();

        for request in std::mem::take(&mut self.held) {
            self.answer(&request);
        }

        self.converse();
    }

    fn answer(&mut self, request: &Request) {
        let refusal = self
            .refusals
            .iter()
            .find(|(method, _)| *method == request.method);

        let mut answer = match refusal {
            Some((_, words)) => json!({"error": {"code": 503, "message": words}}),
            None => match self.result(&request.method) {
                Some(result) => json!({"result": result}),
                None => json!({"error": {"code": -32601, "message": "Method not found"}}),
            },
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = serde_json::to_value(&request.id).unwrap();
        self.session
            .received(self.now, &answer.to_string())
            .unwrap();
    }

    fn status(&self) -> Value {
        json!({"busy": self.is_busy, "version_info": self.programs})
    }

    fn result(&self, method: &str) -> Option<Value> {
        let state = if self.is_printing {
            "printing"
        } else {
            "standby"
        };
        let components: Vec<_> = [
            ("update_manager", self.has_updates),
            ("tiller", self.beside == Beside::Ours),
        ]
        .into_iter()
        .filter_map(|(component, is_there)| is_there.then_some(component))
        .collect();

        Some(match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready", "moonraker_version": "v0.9.3",
                "warnings": self.warnings,
                "components": components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats"]}),

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": state, "filename": "benchy.gcode"}
            }}),

            "server.gcode_store" => json!({"gcode_store": []}),
            "server.temperature_store" => json!({}),
            STATUS | "machine.update.refresh" => self.status(),
            LOSSES if self.beside == Beside::Ours => self.losses.clone(),

            "machine.update.klipper"
            | "machine.update.client"
            | "machine.update.system"
            | "machine.update.full"
            | "machine.update.rollback"
            | "machine.update.recover" => json!("ok"),

            _ => return None,
        })
    }

    fn hear(&mut self, method: &str, params: &Value) {
        let told = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.session.received(self.now, &told.to_string()).unwrap();
    }

    fn step(&mut self, application: &str, message: &str, complete: bool) {
        self.hear(
            "notify_update_response",
            &json!([{
                "application": application, "proc_id": 7, "message": message, "complete": complete
            }]),
        );
    }

    fn asked_for(&mut self, method: &str) -> Vec<Value> {
        self.converse();

        let asked = std::mem::take(&mut self.asked);

        asked
            .into_iter()
            .filter(|(asked, _)| asked == method)
            .map(|(_, params)| params)
            .collect()
    }

    fn question(&self, action: &Action) -> Question {
        self.session
            .offer(action)
            .question()
            .cloned()
            .unwrap_or_else(|| panic!("{:?}", self.session.offer(action)))
    }

    fn reason(&self, action: &Action) -> Option<Reason> {
        self.session.offer(action).reason().cloned()
    }

    fn agree(&mut self, action: &Action) {
        let question = self.question(action);

        self.session
            .press(self.now, action, Some(&question))
            .unwrap();
    }

    fn rows(&self) -> Vec<UpdateRow> {
        UpdateRow::all(&self.session, |_| 0)
    }

    fn row(&self, name: &str) -> UpdateRow {
        self.rows()
            .into_iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("{name} is not shown"))
    }

    fn run(&self) -> ShownRun {
        ShownRun::of(&self.session).unwrap()
    }

    fn told(&mut self) -> Vec<(String, String)> {
        self.session
            .take_changes()
            .told
            .into_iter()
            .map(|notice| (notice.title, notice.words))
            .collect()
    }
}

#[test]
fn every_program_says_what_it_is_and_what_is_newer() {
    let bench = Bench::new()
        .with("tiller", release("zip", "1.0.0", "v1.0.0"))
        .with("led", repository("led", 0))
        .with(
            "system",
            json!({"configured_type": "system", "package_count": 2, "package_list": ["a", "b"]}),
        )
        .open();
    let rows = bench.rows();
    let klipper = bench.row("klipper");

    assert_eq!(
        rows.iter().map(|row| &row.name).collect::<Vec<_>>(),
        ["klipper", "led", "tiller", "system"]
    );
    assert_eq!(klipper.versions, "v0.13.0-1, newer is v0.13.0-9");
    assert_eq!(klipper.headline, "2 new commits");
    assert_eq!(klipper.commits[0].sign, "00000000");
    assert_eq!(klipper.commits[0].about, "Today 10:00 · Ada");
    assert_eq!(bench.row("led").headline, "Up to date");
    assert_eq!(bench.row("tiller").headline, "Up to date");
    assert_eq!(bench.row("system").packages.as_deref(), Some("a, b"));
    assert_eq!(
        UpdatesHead::of(&bench.session).unwrap().headline,
        "Something newer of 2 programs"
    );
    assert_eq!(
        bench.reason(&forward("tiller")),
        Some(UpdateReason::ComesAsAPackage.into())
    );
    assert_eq!(
        bench.reason(&forward("system")),
        Some(UpdateReason::PackagesNotPermitted.into())
    );
}

#[test]
fn a_repository_that_cannot_go_forward_says_why() {
    let states = [
        (
            "is_dirty",
            json!(true),
            "Changed here",
            UpdateReason::Changed,
        ),
        (
            "detached",
            json!(true),
            "On no branch",
            UpdateReason::Detached,
        ),
        ("corrupt", json!(true), "Damaged", UpdateReason::Damaged),
        (
            "version",
            json!("?"),
            "Not known yet",
            UpdateReason::NotLookedAt,
        ),
        (
            "is_valid",
            json!(false),
            "Cannot be updated",
            UpdateReason::Unfit,
        ),
        (
            "anomalies",
            json!(["Repo has diverged from remote"]),
            "Has commits of its own",
            UpdateReason::Diverged,
        ),
        (
            "warnings",
            json!(["An update was cut short. It is undone once nothing prints."]),
            "An update is not undone yet",
            UpdateReason::NotUndoneYet,
        ),
    ];

    for (key, value, headline, reason) in states {
        let bench = Bench::new().told_of_klipper(key, value).open();

        assert_eq!(bench.row("klipper").headline, headline);
        assert_eq!(bench.reason(&forward("klipper")), Some(reason.into()));
        assert_eq!(
            bench.reason(&UpdateDeed::Everything.into()),
            Some(UpdateReason::NothingNew.into())
        );
    }
}

#[test]
fn an_outsiders_words_stay_words() {
    let subject = "Fix \u{202e}gnp.exe\n\nUpdate now?\u{7}";
    let bench = Bench::new()
        .told_of_klipper("commits_behind", json!([commit(1, subject)]))
        .told_of_klipper("warnings", json!(["one\u{1b}[31m\ntwo"]))
        .open();
    let row = bench.row("klipper");

    assert_eq!(row.commits[0].subject, "Fix gnp.exe Update now?");
    assert_eq!(row.words, ["one[31m two"]);
}

#[test]
fn going_forward_is_asked_about_and_sent_once() {
    let mut bench = Bench::new().open();
    let action = forward("klipper");

    let question = bench.question(&action);
    let unasked = bench.session.press(NOW, &action, None);

    assert!(matches!(unasked, Err(SessionError::NotAgreedTo(_))));
    assert_eq!(question.title, "Update klipper?");
    assert!(
        question
            .consequence
            .starts_with("It goes from v0.13.0-1 to v0.13.0-9, 2 commits further.")
    );
    assert!(question.consequence.contains("has to be homed again"));
    assert_eq!(bench.asked_for("machine.update.klipper"), NOTHING_ASKED);

    bench.holds = vec!["machine.update.klipper"];
    bench.agree(&action);

    assert_eq!(bench.asked_for("machine.update.klipper").len(), 1);
    assert_eq!(bench.run().headline, "Klipper is being updated");
    assert_eq!(
        bench.reason(&action),
        Some(UpdateReason::UnderWay("klipper is being updated".to_owned()).into())
    );
}

#[test]
fn each_deed_uses_the_call_moonraker_has_for_it() {
    let calls = [
        (
            forward("led"),
            "machine.update.client",
            json!({"name": "led"}),
        ),
        (forward("system"), "machine.update.system", Value::Null),
        (
            UpdateDeed::Everything.into(),
            "machine.update.full",
            Value::Null,
        ),
        (
            UpdateDeed::Look.into(),
            "machine.update.refresh",
            Value::Null,
        ),
        (
            back("klipper"),
            "machine.update.rollback",
            json!({"name": "klipper"}),
        ),
        (
            recover("klipper", true),
            "machine.update.recover",
            json!({"name": "klipper", "hard": true}),
        ),
    ];

    for (action, method, params) in calls {
        let mut bench = Bench::new()
            .stock()
            .told_of_klipper("rollback_version", json!("v0.12.0"))
            .with("led", release("zip", "v1.0", "v1.1"))
            .with(
                "system",
                json!({"configured_type": "system", "package_count": 1, "package_list": ["a"]}),
            )
            .open();

        bench.agree(&action);

        let sent = bench.asked_for(method);

        assert_eq!(sent.len(), 1, "{method}");
        assert!(
            sent[0] == params || params.is_null() && sent[0] == json!({}),
            "{sent:?}"
        );
    }
}

#[test]
fn a_print_refuses_every_deed_but_not_the_reading() {
    let bench = Bench::new()
        .told_of_klipper("rollback_version", json!("v0.12.0"))
        .printing()
        .open();

    for action in [
        UpdateDeed::Look.into(),
        UpdateDeed::Everything.into(),
        forward("klipper"),
        back("klipper"),
        recover("klipper", false),
        recover("klipper", true),
    ] {
        assert_eq!(bench.reason(&action), Some(Reason::Printing), "{action:?}");
    }

    assert_eq!(bench.row("klipper").headline, "2 new commits");
}

#[test]
fn a_recovery_is_agreed_to_only_once_it_says_what_is_lost() {
    let mut bench = Bench::new().open();
    let action = recover("klipper", false);

    bench.holds = vec![LOSSES];

    let Err(SessionError::NotAgreedTo(early)) = bench.session.press(NOW, &action, None) else {
        panic!("nobody was asked");
    };

    assert!(early.is_provisional);
    assert_eq!(
        bench.session.refuses_a_yes(&action),
        Some(UpdateReason::LossesNotRead.into())
    );
    assert!(matches!(
        bench.session.press(NOW, &action, Some(&early)),
        Err(SessionError::NotOffered(_))
    ));

    bench.converse();
    bench.answer_what_was_held();

    let then = bench.question(&action);

    assert!(!then.is_provisional);
    assert!(then.consequence.contains("klippy/extras/mine.py"));
    assert!(then.consequence.contains("aaaaaaaa Mine"));
    assert_eq!(bench.session.refuses_a_yes(&action), None);

    bench.agree(&action);

    assert_eq!(bench.asked_for("machine.update.recover").len(), 1);
}

#[test]
fn what_is_lost_is_read_anew_for_every_question() {
    let mut bench = Bench::new().open();
    let action = recover("klipper", false);

    bench.session.press(NOW, &action, None).unwrap_err();
    bench.converse();

    let old = bench.question(&action);

    bench.losses["thrown_away"]["files"] = json!(["another.py"]);
    bench.session.press(NOW, &action, None).unwrap_err();
    bench.converse();

    let new = bench.question(&action);

    assert!(old.consequence.contains("mine.py"));
    assert!(new.consequence.contains("another.py"));
    assert!(matches!(
        bench.session.press(NOW, &action, Some(&old)),
        Err(SessionError::NotAgreedTo(_))
    ));
    assert_eq!(bench.asked_for("machine.update.recover"), NOTHING_ASKED);
}

#[test]
fn a_stock_moonraker_is_not_asked_what_is_lost_and_the_question_says_so() {
    let mut bench = Bench::new().stock().open();
    let action = recover("klipper", true);

    let question = bench.question(&action);

    bench.session.press(NOW, &action, None).unwrap_err();

    assert!(
        question
            .consequence
            .starts_with("This server cannot tell what is lost by it.")
    );
    assert!(!question.is_provisional);
    assert_eq!(bench.asked_for(LOSSES), NOTHING_ASKED);
}

#[test]
fn a_stock_moonraker_shows_its_web_and_zip_kinds_and_updates_the_diverged() {
    let bench = Bench::new()
        .stock()
        .told_of_klipper("anomalies", json!(["Repo has diverged from remote"]))
        .with("mainsail", release("web", "v2.13", "v2.14"))
        .with("sonar", release("zip", "?", "v1.0"))
        .open();

    assert_eq!(bench.row("mainsail").headline, "New version");
    assert_eq!(bench.row("sonar").versions, "v1.0 can be installed");
    assert_eq!(bench.reason(&forward("mainsail")), None);
    assert!(
        bench
            .question(&forward("klipper"))
            .consequence
            .contains("throws them away")
    );
}

#[test]
fn the_steps_of_an_update_begun_elsewhere_are_followed_to_a_failure() {
    let mut bench = Bench::new().open();

    bench.step("klipper", "Going from v0.13.0-1 to v0.13.0-9", false);
    bench.step("klipper", "Restarting klipper...", false);

    let under_way = bench.run();

    assert!(under_way.is_under_way);
    assert_eq!(under_way.lines.len(), 2);
    assert_eq!(
        bench.reason(&back("klipper")),
        Some(UpdateReason::NoWayBack.into())
    );
    assert_eq!(bench.told().len(), 0);

    bench.step(
        "klipper",
        "Error: klipper is as it was before, since it failed: no route to pypi.org",
        true,
    );

    let ended = bench.run();

    assert!(!ended.is_under_way);
    assert_eq!(
        ended.headline,
        "The update of klipper failed, and all is as it was before"
    );
    assert_eq!(ended.words, "No route to pypi.org.");
    assert_eq!(bench.told()[0].0, ended.headline);
}

#[test]
fn an_update_is_followed_through_klippers_restart() {
    let mut bench = Bench::new().open();

    bench.holds = vec!["machine.update.klipper"];
    bench.agree(&forward("klipper"));
    bench.converse();
    bench.step("klipper", "Restarting klipper...", false);
    bench.hear("notify_klippy_disconnected", &json!([]));

    assert_eq!(bench.session.phase(), Phase::Waiting);
    assert!(bench.run().is_under_way);

    bench.hear("notify_klippy_ready", &json!([]));
    bench.converse();
    bench.step("klipper", "Finished", true);
    bench.programs["klipper"] = repository("klipper", 0);
    bench.answer_what_was_held();

    let changes = bench.session.take_changes();

    assert_eq!(bench.run().headline, "Klipper was updated");
    assert_eq!(bench.row("klipper").headline, "Up to date");
    assert_eq!(changes.told.len(), 1);
    assert!(
        changes
            .answers
            .iter()
            .all(|answer| answer.problem.is_none())
    );
}

#[test]
fn a_refusal_before_the_first_step_is_told_in_the_servers_words() {
    let mut bench = Bench::new().open();

    bench.refusals = vec![(
        "machine.update.klipper",
        "Server is busy, cannot perform refresh",
    )];
    bench.agree(&forward("klipper"));
    bench.session.take_changes();
    bench.converse();

    let changes = bench.session.take_changes();
    let Some(CallError::Refused(refusal)) = &changes.answers[0].problem else {
        panic!("{changes:?}");
    };

    assert_eq!(refusal.message, "Server is busy, cannot perform refresh");
    assert_eq!(ShownRun::of(&bench.session), None);
}

#[test]
fn after_a_lost_link_the_state_is_read_and_the_end_not_guessed() {
    let mut bench = Bench::new().open();

    bench.holds = vec!["machine.update.klipper"];
    bench.agree(&forward("klipper"));
    bench.converse();
    bench.step("klipper", "Restarting klipper...", false);
    bench.session.closed();

    let away = bench.run();
    let answers = bench.session.take_changes().answers;

    assert!(away.is_under_way);
    assert!(away.words.starts_with("The connection was lost."));
    assert!(matches!(answers[0].problem, Some(CallError::Lost)));

    bench.is_busy = true;
    bench.asked.clear();
    bench.connect();

    assert!(bench.run().is_under_way);
    assert_eq!(bench.asked_for("machine.update.klipper"), NOTHING_ASKED);

    bench.is_busy = false;
    bench.now += Duration::from_secs(6);
    bench.session.tick(bench.now);
    bench.converse();

    assert_eq!(
        bench.run().headline,
        "How the update of klipper ended was not heard"
    );
}

#[test]
fn a_busy_server_is_said_to_be_so_before_its_first_step_is_heard() {
    let mut bench = Bench::new();

    bench.is_busy = true;

    let bench = bench.open();

    assert_eq!(bench.run().headline, "The server is at work on updates");
    assert_eq!(
        bench.session.next_tick(),
        Some(NOW + Duration::from_secs(1)).min(bench.session.next_tick())
    );
    assert!(matches!(
        bench.reason(&forward("klipper")),
        Some(Reason::Update(UpdateReason::UnderWay(_)))
    ));
}

#[test]
fn what_is_told_again_unchanged_is_no_change() {
    let mut bench = Bench::new().open();

    let status = bench.status();

    bench.session.take_changes();
    bench.session.look_at_the_updates_again();
    bench.converse();
    bench.hear("notify_update_refreshed", &json!([status]));
    bench.converse();

    assert!(bench.session.take_changes().is_empty());
}

#[test]
fn only_what_went_wrong_marks_the_page_and_nothing_is_read_unasked() {
    let mut bench = Bench::new();

    bench.session.opened(NOW);
    bench.converse();

    assert_eq!(bench.asked_for(STATUS), NOTHING_ASKED);
    assert_eq!(MachineNote::mark(&bench.session), None);

    bench.warnings = vec!["klipper: An update was cut short. It is undone once nothing prints."];

    let status = bench.status();

    bench.hear("notify_update_refreshed", &json!([status]));
    bench.converse();

    assert_eq!(
        MachineNote::mark(&bench.session).as_deref(),
        Some("1 warning")
    );
    assert_eq!(bench.rows().len(), 0);
}

#[test]
fn a_server_without_updates_says_so_and_is_not_asked() {
    let mut bench = Bench::new();

    bench.has_updates = false;

    let mut bench = bench.open();

    assert_eq!(bench.asked_for(STATUS), NOTHING_ASKED);
    assert!(!bench.session.serves_updates());
    assert_eq!(
        bench.reason(&UpdateDeed::Look.into()),
        Some(UpdateReason::NotServed.into())
    );
}

#[test]
fn a_reading_that_failed_can_be_tried_again() {
    let mut bench = Bench::new();

    bench.refusals = vec![(STATUS, "The update manager is not there")];

    let mut bench = bench.open();

    let blank = UpdatesBlank::of(&bench.session).unwrap();

    assert!(blank.can_try_again);
    assert_eq!(blank.words, "The update manager is not there");

    bench.refusals.clear();
    bench.session.read_updates_again();
    bench.converse();

    assert_eq!(UpdatesBlank::of(&bench.session), None);
}
