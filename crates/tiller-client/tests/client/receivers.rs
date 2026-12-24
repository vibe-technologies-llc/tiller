use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, CallError, Phone, Reason, ReceiverDeed, ReceiverForm, ReceiverReason, ReceiverRow,
    ReceiverText, Session, SessionOptions, ShownReceivers,
};
use tiller_protocol::calls::server::ClientKind;

const NOW: Duration = Duration::from_hours(499_475);
const LIST: &str = "tiller.notices.list";
const ADD: &str = "tiller.notices.add";
const CHANGE: &str = "tiller.notices.change";
const REMOVE: &str = "tiller.notices.remove";
const TEST: &str = "tiller.notices.test";
const TOPIC: &str = "k3b9qhunter2topic";
const TOKEN: &str = "tk_AgQdq7mVBoFD37zQVN29Rhu";
const BOT_TOKEN: &str = "123456:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";
const HOOK: &str = "https://hook.example/in/aSecretPartOfThePath";

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    job: &'static str,
    receivers: Vec<Value>,
    test: Value,
    refusal: Option<&'static str>,
    is_silent: bool,
    asked: Vec<(String, Value)>,
}

fn receiver(id: &str, name: &str, service: &str) -> Value {
    json!({
        "id": id, "name": name, "service": service, "enabled": true,
        "events": ["finished", "failed", "paused"], "shares": [50],
        "quiet": {"enabled": false, "from": "22:00", "until": "07:00"},
        "picture": "none", "opens": null, "address": "https://ntfy.sh", "to": null,
        "has_token": false
    })
}

fn subscription() -> Value {
    json!({
        "server": "https://ntfy.sh",
        "topic": TOPIC,
        "address": format!("https://ntfy.sh/{TOPIC}"),
        "qr_code_for_android": format!("ntfy://ntfy.sh/{TOPIC}?display=voron"),
        "qr_code_for_iphone": format!("https://ntfy.sh/{TOPIC}"),
        "warnings": ["Whoever knows this address reads the notices. Show it to nobody else."]
    })
}

impl Bench {
    fn new() -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["tiller"],
            job: "standby",
            receivers: Vec::new(),
            test: json!({"arrived": true, "outcome": "ntfy.sh took the notice"}),
            refusal: None,
            is_silent: false,
            asked: Vec::new(),
        }
    }

    fn with(mut self, receivers: Vec<Value>) -> Self {
        self.receivers = receivers;
        self
    }

    fn open(mut self) -> Self {
        self.session.opened(NOW);
        self.session.read_receivers();
        self.converse();
        self
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Value = serde_json::from_str(&frame).unwrap();
            let method = request["method"].as_str().unwrap().to_owned();

            self.asked.push((method.clone(), request["params"].clone()));

            if self.is_silent && method.starts_with("tiller.notices.") {
                continue;
            }

            let mut answer = self.answer(&method, &request["params"]);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = request["id"].clone();

            self.session.received(NOW, &answer.to_string()).unwrap();
        }
    }

    fn answer(&mut self, method: &str, params: &Value) -> Value {
        if let Some(words) = self.refusal.filter(|_| method == CHANGE || method == ADD) {
            return json!({"error": {"code": 400, "message": words}});
        }

        let status = json!({"print_stats": {"state": self.job, "filename": "a.gcode"}});

        let result = match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready",
                "components": self.components, "moonraker_version": "v0.9.3"
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": status}),

            LIST => json!({
                "receivers": self.receivers,
                "opens_unless_chosen": "http://192.168.1.20:7125"
            }),

            ADD => {
                let id = format!("id{}", self.receivers.len() + 1);
                let service = params["service"].as_str().unwrap_or("ntfy").to_owned();
                let name = params["name"].as_str().unwrap_or(&service).to_owned();

                let added = receiver(&id, &name, &service);

                self.receivers.push(added.clone());

                if service == "ntfy" {
                    json!({"receiver": added, "subscription": subscription()})
                } else {
                    json!({"receiver": added})
                }
            }

            CHANGE => {
                let id = params["id"].clone();
                let known = self
                    .receivers
                    .iter_mut()
                    .find(|receiver| receiver["id"] == id)
                    .unwrap();

                for field in ["name", "enabled", "events", "shares", "quiet", "picture"] {
                    if !params[field].is_null() {
                        known[field] = params[field].clone();
                    }
                }

                json!({"receiver": known})
            }

            REMOVE => {
                let id = params["id"].clone();
                let at = self
                    .receivers
                    .iter()
                    .position(|receiver| receiver["id"] == id)
                    .unwrap();

                json!({"receiver": self.receivers.remove(at)})
            }

            TEST => {
                let mut test = self.test.clone();

                test["id"] = params["id"].clone();
                test
            }

            _ => return json!({"error": {"code": -32601, "message": "Method not found"}}),
        };

        json!({"result": result})
    }

    fn shown(&self) -> Option<ShownReceivers> {
        ShownReceivers::of(&self.session)
    }

    fn row(&self) -> ReceiverRow {
        self.shown().unwrap().rows.remove(0)
    }

    fn press(&mut self, action: &Action) {
        let question = self.session.offer(action).question().cloned();

        self.session.press(NOW, action, question.as_ref()).unwrap();
        self.converse();
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .map(|(_, params)| params)
            .collect()
    }

    fn enter(&mut self, form: &mut ReceiverForm) -> Option<Action> {
        let action = form.enter(&self.session)?;

        self.press(&action);
        Some(action)
    }
}

type Typed = &'static [(ReceiverText, &'static str)];
type Case = (usize, Typed, Typed, Value);

fn form_of(bench: &Bench, service: usize) -> ReceiverForm {
    let mut form = ReceiverForm::new(&bench.session);

    form.choose_service(service);
    form
}

fn problems(form: &ReceiverForm) -> Vec<(ReceiverText, String)> {
    use ReceiverText::{Address, From, Name, Opens, Shares, To, Token, Until};

    [Name, Address, Token, To, Shares, From, Until, Opens]
        .into_iter()
        .filter_map(|slot| Some((slot, form.problem(slot)?)))
        .collect()
}

const NTFY: usize = 0;
const DISCORD: usize = 1;
const TELEGRAM: usize = 2;
const MATRIX: usize = 3;
const JSON: usize = 4;
const WEBHOOK: usize = 5;

#[test]
fn a_server_without_the_calls_is_told_nothing_about() {
    let mut stock = Bench::new();

    stock.components = vec!["database"];

    let mut bench = stock.open();

    assert_eq!(bench.shown(), None);
    assert_eq!(bench.sent(LIST).len(), 0);

    let set_up = ReceiverDeed::Add(Box::default()).into();

    assert_eq!(
        bench.session.offer(&set_up).reason(),
        Some(&Reason::Receiver(ReceiverReason::NotServed))
    );

    assert!(bench.session.press(NOW, &set_up, None).is_err());

    bench.converse();

    assert_eq!(bench.sent(ADD).len(), 0);
}

#[test]
fn one_press_sets_ntfy_up_and_its_code_is_shown_once() {
    let mut bench = Bench::new().open();

    let shown = bench.shown().unwrap();

    assert_eq!(shown.nothing, Some(ShownReceivers::NOTHING));
    assert_eq!(shown.rows, []);
    assert_eq!(shown.refused, None);

    bench.press(&shown.set_up);

    assert_eq!(bench.sent(ADD), [&json!({"service": "ntfy"})]);

    let code = bench.session.receivers().code().unwrap().clone();

    assert_eq!(code.address(), format!("https://ntfy.sh/{TOPIC}"));
    assert_eq!(code.own_server(), None);
    assert_eq!(code.warnings.len(), 1);

    for phone in Phone::ALL {
        let qr = code.qr(phone).unwrap();

        assert!(qr.side() >= 29);
        assert!(
            qr.dark()
                .all(|(x, y)| { x >= 4 && y >= 4 && x < qr.side() - 4 && y < qr.side() - 4 })
        );
    }

    assert_ne!(code.qr(Phone::Android), code.qr(Phone::Iphone));
    assert!(bench.shown().unwrap().nothing.is_none());

    bench.session.forget_the_code();

    assert_eq!(bench.session.receivers().code(), None);
}

#[test]
fn an_answer_that_comes_after_the_page_was_left_shows_no_code() {
    let mut bench = Bench::new().open();

    let set_up = bench.shown().unwrap().set_up;

    bench.session.press(NOW, &set_up, None).unwrap();
    bench.session.forget_the_code();
    bench.converse();

    assert_eq!(bench.session.receivers().code(), None);
    assert_eq!(bench.shown().unwrap().rows.len(), 1);
}

#[test]
fn nothing_of_a_secret_is_printed_anywhere() {
    let mut bench = Bench::new().open();

    let mut form = form_of(&bench, NTFY);

    form.type_text(ReceiverText::Token, TOKEN.to_owned());

    let action = bench.enter(&mut form).unwrap();
    let code = bench.session.receivers().code().unwrap();
    let printed = format!(
        "{action:?} {form:?} {:?} {code:?} {:?} {:?} {:?}",
        bench.session.receivers(),
        code.qr(Phone::Android),
        bench.session,
        bench.shown()
    );

    assert!(!printed.contains(TOPIC), "{printed}");
    assert!(!printed.contains(TOKEN), "{printed}");
}

#[test]
fn each_service_says_what_is_missing_and_sends_what_is_right() {
    let cases: [Case; 6] = [
        (
            NTFY,
            &[(ReceiverText::Address, "https://ntfy.lan/topic")],
            &[(ReceiverText::Address, "http://ntfy.lan")],
            json!({"service": "ntfy", "address": "http://ntfy.lan"}),
        ),
        (
            DISCORD,
            &[(
                ReceiverText::Address,
                "https://example.com/api/webhooks/1/x",
            )],
            &[(
                ReceiverText::Address,
                "https://discord.com/api/webhooks/1/x",
            )],
            json!({"service": "discord", "address": "https://discord.com/api/webhooks/1/x"}),
        ),
        (
            TELEGRAM,
            &[(ReceiverText::Token, "abc"), (ReceiverText::To, "me")],
            &[
                (ReceiverText::Token, BOT_TOKEN),
                (ReceiverText::To, "-100123"),
            ],
            json!({"service": "telegram", "token": BOT_TOKEN, "to": "-100123"}),
        ),
        (
            MATRIX,
            &[(ReceiverText::To, "#room:example.com")],
            &[
                (ReceiverText::Address, "https://matrix.example.com"),
                (ReceiverText::Token, TOKEN),
                (ReceiverText::To, "!room:example.com"),
            ],
            json!({
                "service": "matrix", "address": "https://matrix.example.com",
                "token": TOKEN, "to": "!room:example.com"
            }),
        ),
        (
            JSON,
            &[(ReceiverText::Address, "ftp://hook.example")],
            &[(ReceiverText::Address, HOOK)],
            json!({"service": "apprise_json", "address": HOOK}),
        ),
        (
            WEBHOOK,
            &[(ReceiverText::Address, "https://ada:hunter2@hook.example")],
            &[(ReceiverText::Address, HOOK), (ReceiverText::Token, TOKEN)],
            json!({"service": "webhook", "address": HOOK, "token": TOKEN}),
        ),
    ];

    for (service, wrong, right, expected) in cases {
        let mut bench = Bench::new().open();

        let mut form = form_of(&bench, service);

        if service != NTFY {
            assert_eq!(bench.enter(&mut form), None, "{service}");
            assert!(!problems(&form).is_empty(), "{service}");
        }

        for (slot, text) in wrong {
            form.type_text(*slot, (*text).to_owned());
        }

        assert_eq!(bench.enter(&mut form), None, "{service}");

        for (slot, _) in wrong {
            assert!(form.problem(*slot).is_some(), "{service} {slot:?}");
        }

        for (slot, text) in right {
            form.type_text(*slot, (*text).to_owned());
        }

        assert!(
            bench.enter(&mut form).is_some(),
            "{service}: {:?}",
            problems(&form)
        );

        let mut sent = bench.sent(ADD)[0].clone();

        let sent = sent.as_object_mut().unwrap();

        sent.remove("events");
        sent.remove("picture");

        assert_eq!(Value::Object(sent.clone()), expected, "{service}");
    }
}

#[test]
fn what_is_shared_by_every_service_is_checked_too() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "ntfy", "ntfy")])
        .open();

    let mut form = form_of(&bench, NTFY);

    form.type_text(ReceiverText::Name, "ntfy".to_owned());
    form.tick_event(5, true);
    form.type_text(ReceiverText::Shares, "50, 100".to_owned());
    form.set_quiet(true);
    form.type_text(ReceiverText::From, "noon".to_owned());
    form.type_text(ReceiverText::Opens, "javascript:alert(1)".to_owned());

    assert_eq!(bench.enter(&mut form), None);

    let slots: Vec<_> = problems(&form).into_iter().map(|(slot, _)| slot).collect();

    assert_eq!(
        slots,
        [
            ReceiverText::Name,
            ReceiverText::Shares,
            ReceiverText::From,
            ReceiverText::Opens
        ]
    );

    form.type_text(ReceiverText::Name, "Anna".to_owned());
    form.type_text(ReceiverText::Shares, "90% 25".to_owned());
    form.type_text(ReceiverText::From, "07:00".to_owned());
    form.type_text(ReceiverText::Opens, String::new());

    assert_eq!(bench.enter(&mut form), None);
    assert_eq!(
        form.problem(ReceiverText::Until).as_deref(),
        Some("It ends at another time than it begins")
    );

    form.type_text(ReceiverText::From, "21:30".to_owned());
    bench.enter(&mut form).unwrap();

    let sent = bench.sent(ADD)[0];

    assert_eq!(sent["shares"], json!([25, 90]));
    assert_eq!(
        sent["quiet"],
        json!({"enabled": true, "from": "21:30", "until": "07:00"})
    );
}

#[test]
fn a_change_sends_only_what_was_changed_and_reads_no_token_back() {
    let mut kept = receiver("id1", "Matrix", "matrix");

    kept["address"] = json!("https://matrix.example.com");
    kept["to"] = json!("!room:example.com");
    kept["has_token"] = json!(true);

    let mut bench = Bench::new().with(vec![kept]).open();

    let row = bench.row();

    let mut form = ReceiverForm::of(&bench.session, &row.receiver);

    assert_eq!(form.services(), None);
    assert_eq!(form.text(ReceiverText::Token), "");
    assert_eq!(form.text(ReceiverText::Address), "");
    assert_eq!(
        form.field(ReceiverText::Token).example,
        "Kept. Type to give another"
    );

    form.type_text(ReceiverText::Name, "Workshop".to_owned());
    bench.enter(&mut form).unwrap();

    assert_eq!(
        bench.sent(CHANGE),
        [&json!({"id": "id1", "name": "Workshop"})]
    );
    assert_eq!(bench.row().name, "Workshop");

    let mut form = ReceiverForm::of(&bench.session, &bench.row().receiver);

    form.type_text(ReceiverText::Token, TOKEN.to_owned());
    bench.enter(&mut form).unwrap();

    assert_eq!(bench.sent(CHANGE)[1], &json!({"id": "id1", "token": TOKEN}));
}

#[test]
fn a_receiver_is_switched_and_the_list_says_what_it_tells() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "ntfy", "ntfy")])
        .open();

    let row = bench.row();

    assert_eq!(row.words, "finished, failed, paused");
    assert_eq!(row.leads_to, "https://ntfy.sh");

    bench.press(&row.switch);

    assert_eq!(
        bench.sent(CHANGE),
        [&json!({"id": "id1", "enabled": false})]
    );
    assert!(!bench.row().is_on);
}

#[test]
fn a_test_says_how_it_went_beside_the_receiver_until_the_next_change() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "ntfy", "ntfy")])
        .open();

    let row = bench.row();

    bench.is_silent = true;
    bench.press(&row.test);

    let under_way = bench.row();

    assert!(under_way.tested.as_ref().unwrap().is_under_way);
    assert_eq!(
        under_way.test_refused.as_deref(),
        Some("A test is under way")
    );

    bench.session.closed();

    let tested = bench.row().tested.unwrap();

    assert!(tested.is_trouble);
    assert_eq!(tested.words, CallError::Lost.to_string());

    bench.is_silent = false;
    bench.session.opened(NOW);
    bench.converse();
    bench.press(&row.test);

    let tested = bench.row().tested.unwrap();

    assert!(!tested.is_trouble);
    assert_eq!(tested.words, "ntfy.sh took the notice");

    bench.test = json!({"arrived": false, "outcome": "ntfy.sh refused the notice: 403"});
    bench.press(&row.test);

    let tested = bench.row().tested.unwrap();

    assert!(tested.is_trouble);
    assert_eq!(tested.words, "ntfy.sh refused the notice: 403");

    bench.press(&row.switch);

    assert_eq!(bench.row().tested, None);
}

#[test]
fn a_refusal_leaves_the_list_as_it_was() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "ntfy", "ntfy")])
        .open();

    let row = bench.row();

    bench.refusal = Some("there is a receiver of notices called 'x' already");
    bench.press(&row.switch);

    assert!(bench.row().is_on);
    assert_eq!(bench.sent(LIST).len(), 2);
}

#[test]
fn removing_asks_first_and_also_works_during_a_print() {
    let mut bench = Bench::new().with(vec![receiver("id1", "Anna", "ntfy")]);

    bench.job = "printing";

    let mut bench = bench.open();

    let row = bench.row();

    assert_eq!(row.switch_refused, None);

    let question = bench.session.offer(&row.removal).question().cloned();

    assert_eq!(question.unwrap().title, "Remove Anna?");
    assert!(bench.session.press(NOW, &row.removal, None).is_err());

    bench.press(&row.removal);

    assert_eq!(bench.sent(REMOVE), [&json!({"id": "id1"})]);
    assert_eq!(
        bench.shown().unwrap().nothing,
        Some(ShownReceivers::NOTHING)
    );
}

#[test]
fn nothing_is_offered_while_the_link_is_down_and_the_list_stays() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "ntfy", "ntfy")])
        .open();

    bench.session.closed();

    let shown = bench.shown().unwrap();

    assert_eq!(shown.rows.len(), 1);
    assert_eq!(
        shown.refused.as_deref(),
        Some("Not connected to the printer")
    );
}

#[test]
fn a_receiver_removed_or_switched_while_changed_waits_for_its_answer() {
    let mut bench = Bench::new()
        .with(vec![
            receiver("id1", "Anna", "ntfy"),
            receiver("id2", "Bob", "ntfy"),
        ])
        .open();

    let rows = bench.shown().unwrap().rows;
    let anna = rows[0].clone();
    let bob = rows[1].clone();
    let mut form = ReceiverForm::of(&bench.session, &anna.receiver);

    form.type_text(ReceiverText::Name, "Workshop".to_owned());

    let change = form.enter(&bench.session).unwrap();
    let question = bench
        .session
        .offer(&anna.removal)
        .question()
        .cloned()
        .unwrap();

    let changed = bench.session.press(NOW, &change, None).unwrap();
    let switched = bench.session.press(NOW, &anna.switch, None).unwrap();
    let removed = bench
        .session
        .press(NOW, &anna.removal, Some(&question))
        .unwrap();

    let first: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first["method"], CHANGE);
    assert_eq!(first["params"]["id"], json!("id1"));
    assert_eq!(bench.session.next_frame(), None);

    let bob_switched = bench.session.press(NOW, &bob.switch, None).unwrap();
    let other: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(other["method"], CHANGE);
    assert_eq!(other["params"]["id"], json!("id2"));
    assert_eq!(bench.session.next_frame(), None);

    let mut reply_change = bench.answer(CHANGE, &first["params"]);

    reply_change["jsonrpc"] = json!("2.0");
    reply_change["id"] = first["id"].clone();
    bench
        .session
        .received(NOW, &reply_change.to_string())
        .unwrap();

    let second: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(second["method"], CHANGE);
    assert_eq!(second["params"]["enabled"], json!(false));
    assert!(matches!(changed.outcome(), Some(Ok(_))));
    assert!(switched.is_waiting());
    assert!(removed.is_waiting());

    let frames: Vec<Value> = std::iter::from_fn(|| bench.session.next_frame())
        .map(|frame| serde_json::from_str(&frame).unwrap())
        .collect();

    assert!(!frames.iter().any(|frame| frame["method"] == REMOVE));

    for frame in [other, second].into_iter().chain(frames) {
        let mut reply = bench.answer(frame["method"].as_str().unwrap(), &frame["params"]);

        reply["jsonrpc"] = json!("2.0");
        reply["id"] = frame["id"].clone();
        bench.session.received(NOW, &reply.to_string()).unwrap();
    }

    let third: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(third["method"], REMOVE);
    assert_eq!(third["params"]["id"], json!("id1"));
    assert!(matches!(switched.outcome(), Some(Ok(_))));
    assert!(removed.is_waiting());

    let mut reply_remove = bench.answer(REMOVE, &third["params"]);

    reply_remove["jsonrpc"] = json!("2.0");
    reply_remove["id"] = third["id"].clone();
    bench
        .session
        .received(NOW, &reply_remove.to_string())
        .unwrap();
    bench.converse();

    assert!(matches!(removed.outcome(), Some(Ok(_))));
    assert!(matches!(bob_switched.outcome(), Some(Ok(_))));
    assert_eq!(bench.shown().unwrap().rows.len(), 1);
    assert_eq!(bench.row().id, "id2");
    assert!(!bench.row().is_on);
}

#[test]
fn a_refused_receiver_change_is_told_and_a_removal_behind_it_still_runs() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "Anna", "ntfy")])
        .open();

    let anna = bench.row();
    let mut form = ReceiverForm::of(&bench.session, &anna.receiver);

    form.type_text(ReceiverText::Name, "Workshop".to_owned());

    let change = form.enter(&bench.session).unwrap();
    let question = bench
        .session
        .offer(&anna.removal)
        .question()
        .cloned()
        .unwrap();

    let changed = bench.session.press(NOW, &change, None).unwrap();
    let removed = bench
        .session
        .press(NOW, &anna.removal, Some(&question))
        .unwrap();

    let first: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first["method"], CHANGE);
    assert_eq!(bench.session.next_frame(), None);

    let refused = json!({
        "jsonrpc": "2.0",
        "id": first["id"],
        "error": {"code": 400, "message": "there is a receiver of notices called 'x' already"}
    });

    bench.session.received(NOW, &refused.to_string()).unwrap();

    let news = bench.session.take_changes();
    let second: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert!(matches!(
        changed.outcome(),
        Some(Err(CallError::Refused(problem))) if problem.message.contains("already")
    ));
    assert!(
        news.answers
            .iter()
            .any(|answer| answer.call == changed.id() && answer.problem.is_some())
    );
    assert_eq!(second["method"], REMOVE);

    let mut reply = bench.answer(REMOVE, &second["params"]);

    reply["jsonrpc"] = json!("2.0");
    reply["id"] = second["id"].clone();
    bench.session.received(NOW, &reply.to_string()).unwrap();
    bench.converse();

    assert!(matches!(removed.outcome(), Some(Ok(_))));
    assert_eq!(bench.shown().unwrap().rows, []);
}

#[test]
fn a_receiver_press_waiting_when_the_link_drops_is_lost_and_never_sent_again() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "Anna", "ntfy")])
        .open();

    let anna = bench.row();
    let mut form = ReceiverForm::of(&bench.session, &anna.receiver);

    form.type_text(ReceiverText::Name, "Workshop".to_owned());

    let change = form.enter(&bench.session).unwrap();
    let question = bench
        .session
        .offer(&anna.removal)
        .question()
        .cloned()
        .unwrap();

    let changed = bench.session.press(NOW, &change, None).unwrap();
    let removed = bench
        .session
        .press(NOW, &anna.removal, Some(&question))
        .unwrap();

    assert!(bench.session.next_frame().is_some());
    assert_eq!(bench.session.next_frame(), None);

    bench.session.closed();

    assert!(matches!(changed.outcome(), Some(Err(CallError::Lost))));
    assert!(matches!(removed.outcome(), Some(Err(CallError::Lost))));

    bench.asked.clear();
    bench.session.opened(NOW);
    bench.converse();

    assert_eq!(bench.sent(CHANGE).len(), 0);
    assert_eq!(bench.sent(REMOVE).len(), 0);
    assert_eq!(bench.shown().unwrap().rows.len(), 1);
}

#[test]
fn a_switch_waiting_behind_a_removal_of_the_same_receiver_is_refused() {
    let mut bench = Bench::new()
        .with(vec![receiver("id1", "Anna", "ntfy")])
        .open();

    let anna = bench.row();
    let question = bench
        .session
        .offer(&anna.removal)
        .question()
        .cloned()
        .unwrap();

    let removed = bench
        .session
        .press(NOW, &anna.removal, Some(&question))
        .unwrap();
    let switched = bench.session.press(NOW, &anna.switch, None).unwrap();

    let first: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first["method"], REMOVE);
    assert_eq!(bench.session.next_frame(), None);

    let mut reply = bench.answer(REMOVE, &first["params"]);

    reply["jsonrpc"] = json!("2.0");
    reply["id"] = first["id"].clone();
    bench.session.received(NOW, &reply.to_string()).unwrap();
    bench.converse();

    assert!(matches!(removed.outcome(), Some(Ok(_))));
    assert!(matches!(
        switched.outcome(),
        Some(Err(CallError::Refused(problem)))
            if problem.message == ReceiverReason::NotThere.to_string()
    ));
    assert_eq!(bench.sent(CHANGE).len(), 0);
}
