use std::{collections::BTreeMap, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    Action, Offer, Phase, Question, QueueBlank, QueueDeed, QueueHead, QueueReason, QueueRow,
    QueueWork, Reason, Session, SessionError, SessionOptions, Tone, Topic,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(499_475);
const PIXELS: u32 = 64;
const HOUR: f64 = 3600.0;

struct Bench {
    session: Session,
    has_tiller: bool,
    has_a_queue: bool,
    is_automatic: bool,
    jobs: Vec<(String, String)>,
    people: BTreeMap<String, &'static str>,
    state: &'static str,
    files: BTreeMap<&'static str, Value>,
    print: Value,
    console: Value,
    refusals: BTreeMap<&'static str, &'static str>,
    next_id: usize,
    asked: Vec<(String, Value)>,
}

impl Bench {
    fn lined_up(files: &[&str]) -> Self {
        let mut bench = Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            has_tiller: true,
            has_a_queue: true,
            is_automatic: true,
            jobs: Vec::new(),
            people: BTreeMap::new(),
            state: "paused",
            files: BTreeMap::from([
                ("benchy.gcode", a_file(HOUR, Some(12.0))),
                ("clip.gcode", a_file(600.0, Some(1.5))),
                ("parts/lid.gcode", a_file(2.0 * HOUR, Some(30.0))),
                ("old.gcode", json!({"size": 1, "modified": 1.0})),
            ]),
            print: json!({"state": "standby", "filename": ""}),
            console: json!([]),
            refusals: BTreeMap::new(),
            next_id: 0,
            asked: Vec::new(),
        };

        for file in files {
            bench.line_up(file);
        }

        bench
    }

    fn open(files: &[&str]) -> Self {
        let mut bench = Self::lined_up(files);

        bench.connect();
        bench
    }

    fn at_a_stock_server(files: &[&str]) -> Self {
        let mut bench = Self::lined_up(files);

        bench.has_tiller = false;
        bench.connect();
        bench
    }

    fn printing(mut self, file: &str) -> Self {
        self.print = json!({"state": "printing", "filename": file});
        self
    }

    fn connected(mut self) -> Self {
        self.connect();
        self
    }

    fn connect(&mut self) {
        self.session.opened(NOW);
        self.session.read_queue();
        self.converse();

        assert_eq!(self.session.phase(), Phase::Live);
    }

    fn line_up(&mut self, file: &str) {
        self.next_id += 1;
        self.jobs
            .push((format!("id{}", self.next_id), file.to_owned()));
    }

    fn queued_by(&mut self, id: &str, name: &'static str) {
        self.people.insert(id.to_owned(), name);
    }

    fn named_beside(&self) -> Vec<Option<String>> {
        self.rows().into_iter().map(|row| row.by).collect()
    }

    fn converse(&mut self) {
        while self.answer_one() {}
    }

    fn answer_one(&mut self) -> bool {
        let Some(frame) = self.session.next_frame() else {
            return false;
        };

        self.answer(&frame);
        true
    }

    fn answer(&mut self, frame: &str) {
        let request: Request = serde_json::from_str(frame).unwrap();
        let params = serde_json::to_value(&request).unwrap()["params"].clone();

        let mut answer = match self.refusals.get(request.method.as_str()) {
            Some(words) => json!({"error": {"code": 409, "message": words}}),
            None => match self.result(&request.method, &params) {
                Some(result) => json!({"result": result}),
                None => json!({"error": {"code": 404, "message": "It does not exist"}}),
            },
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = serde_json::to_value(&request.id).unwrap();

        self.asked.push((request.method, params));
        self.session.received(NOW, &answer.to_string()).unwrap();
    }

    fn result(&mut self, method: &str, asked: &Value) -> Option<Value> {
        let mut components = vec!["file_manager"];

        components.extend(self.has_tiller.then_some("tiller"));
        components.extend(self.has_a_queue.then_some("job_queue"));

        Some(match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "moonraker_version": "v0.9.3",
                "components": components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats", "virtual_sdcard"]}),

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": self.print,
                "virtual_sdcard": {"is_active": false, "progress": 0.0}
            }}),

            "server.config" => json!({
                "config": {"job_queue": {"automatic_transition": self.is_automatic}},
                "orig": {},
                "files": []
            }),

            "server.files.metadata" => {
                let name = asked["filename"].as_str().unwrap();
                let mut file = self.files.get(name)?.clone();

                file["filename"] = json!(name);
                file
            }

            "server.gcode_store" => json!({"gcode_store": self.console}),
            "server.temperature_store" => json!({}),

            "server.job_queue.status" => self.status(),
            "tiller.queue.people" => json!({"people": self.people}),
            "server.job_queue.pause" => self.now_in("paused"),
            "server.job_queue.start" => self.now_in("loading"),

            "server.job_queue.post_job" => {
                for file in asked["filenames"].as_array().unwrap() {
                    self.line_up(file.as_str().unwrap());
                }

                self.status()
            }

            "server.job_queue.delete_job" => {
                let gone = words(&asked["job_ids"]);

                self.jobs.retain(|(id, _)| !gone.contains(id));
                self.status()
            }

            "server.job_queue.jump" => {
                let id = asked["job_id"].as_str().unwrap();
                let place = self.jobs.iter().position(|(there, _)| there == id)?;
                let job = self.jobs.remove(place);

                self.jobs.insert(0, job);
                self.status()
            }

            "tiller.queue.order" => {
                let wanted = words(&asked["wanted"]);

                assert_eq!(words(&asked["seen"]), self.ids());

                self.jobs
                    .sort_by_key(|(id, _)| wanted.iter().position(|there| there == id));
                self.status()
            }

            _ => json!("ok"),
        })
    }

    fn now_in(&mut self, state: &'static str) -> Value {
        self.state = state;
        self.status()
    }

    fn ids(&self) -> Vec<String> {
        self.jobs.iter().map(|(id, _)| id.clone()).collect()
    }

    fn listed(&self) -> Value {
        self.jobs
            .iter()
            .map(|(id, file)| {
                json!({
                    "filename": file, "job_id": id, "time_added": 1.0, "time_in_queue": 1.0
                })
            })
            .collect()
    }

    fn status(&self) -> Value {
        json!({"queued_jobs": self.listed(), "queue_state": self.state})
    }

    fn tell(&mut self, method: &str, params: &Value) {
        let notification = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.session
            .received(NOW, &notification.to_string())
            .unwrap();
    }

    fn announce(&mut self, action: &str) {
        let change = json!([{
            "action": action, "updated_queue": self.listed(), "queue_state": self.state
        }]);

        self.tell("notify_job_queue_changed", &change);
    }

    fn told_as_ours_are(&mut self) {
        self.converse();
        self.announce("state_changed");
        self.converse();
    }

    fn rows(&self) -> Vec<QueueRow> {
        QueueRow::of_those(&self.session, 0..usize::MAX, PIXELS, NOW, |_| 0)
    }

    fn shown(&self) -> Vec<(String, usize)> {
        self.rows()
            .into_iter()
            .map(|row| (row.name, row.count))
            .collect()
    }

    fn head(&self) -> QueueHead {
        QueueHead::of(&self.session, NOW, |_| 0).unwrap()
    }

    fn deed(&self, deed: QueueDeed, id: &str) -> Action {
        deed.action(self.session.queue(), id).unwrap()
    }

    fn question(&self, action: &Action) -> Question {
        self.session.offer(action).question().unwrap().clone()
    }

    fn refusal(&self, action: &Action) -> Reason {
        self.session.offer(action).reason().unwrap().clone()
    }

    fn press(&mut self, action: &Action) {
        let question = self.session.offer(action).question().cloned();
        let ticket = self.session.press(NOW, action, question.as_ref()).unwrap();

        self.asked.clear();
        self.told_as_ours_are();

        assert!(matches!(ticket.outcome(), Some(Ok(_))), "{action:?}");
    }

    fn asked_for(&self, method: &str) -> Vec<&Value> {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .map(|(_, params)| params)
            .collect()
    }

    fn drain(&mut self) -> Vec<String> {
        std::iter::from_fn(|| self.session.next_frame()).collect()
    }
}

fn a_file(seconds: f64, grams: Option<f64>) -> Value {
    json!({
        "size": 1000,
        "modified": 5.0,
        "estimated_time": seconds,
        "filament_total": seconds,
        "filament_weight_total": grams,
        "thumbnails": [
            {"width": 64, "height": 64, "size": 100, "relative_path": ".thumbs/it-64x64.png"}
        ]
    })
}

fn words(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap().to_owned())
        .collect()
}

fn named(rows: &[(&str, usize)]) -> Vec<(String, usize)> {
    rows.iter()
        .map(|(name, count)| ((*name).to_owned(), *count))
        .collect()
}

const FIVE: [&str; 5] = [
    "benchy.gcode",
    "benchy.gcode",
    "clip.gcode",
    "parts/lid.gcode",
    "benchy.gcode",
];

#[test]
fn equal_prints_in_a_row_are_one_row_with_what_all_of_them_take_and_when_they_would_end() {
    let bench = Bench::open(&FIVE);

    let rows = bench.rows();

    assert_eq!(
        bench.shown(),
        named(&[
            ("benchy.gcode", 2),
            ("clip.gcode", 1),
            ("lid.gcode", 1),
            ("benchy.gcode", 1)
        ])
    );
    assert_eq!(rows[0].time, "2 h 00 min");
    assert_eq!(rows[0].time_each.as_deref(), Some("1 h 00 min"));
    assert_eq!(rows[0].filament, "24.0 g");
    assert_eq!(rows[0].ends, "≈ 13:00");
    assert_eq!(rows[1].ends, "≈ 13:10");
    assert_eq!(rows[0].note, Some("Next"));
    assert_eq!(rows[2].folder, "parts");
    assert_eq!(
        rows[2].picture.as_deref(),
        Some("/server/files/gcodes/parts/.thumbs/it-64x64.png?modified=5")
    );
    assert_eq!(rows[0].in_short, "×2 · 2 h 00 min · done ≈ 13:00 · 24.0 g");
    assert_eq!(
        rows[0].in_words,
        "benchy.gcode. Next, 2 times, takes 2 h 00 min, 24.0 g, done about 13:00"
    );
    assert_eq!(rows[2].in_words.split('.').next(), Some("lid"));

    let facts: Vec<_> = bench
        .head()
        .facts
        .into_iter()
        .map(|fact| (fact.label, fact.value))
        .collect();

    assert_eq!(
        facts,
        [
            ("Prints", "5".to_owned()),
            ("Time", "5 h 10 min".to_owned()),
            ("Filament", "67.5 g".to_owned()),
            ("Done", "≈ 16:10".to_owned())
        ]
    );
}

#[test]
fn what_a_file_does_not_tell_is_left_open_and_so_is_every_end_after_it() {
    let bench = Bench::open(&["clip.gcode", "old.gcode", "benchy.gcode"]);

    let rows = bench.rows();
    let facts = bench.head().facts;

    assert_eq!(rows[0].ends, "≈ 11:10");
    assert_eq!((rows[1].time.as_str(), rows[1].ends.as_str()), ("–", "–"));
    assert_eq!(rows[2].time, "1 h 00 min");
    assert_eq!(rows[2].ends, "–");
    assert_eq!(facts[1].value, "at least 1 h 10 min");
    assert!(facts.iter().all(|fact| fact.label != "Done"));
}

#[test]
fn only_the_rows_in_sight_are_made() {
    let bench = Bench::open(&FIVE);

    let seen = QueueRow::of_those(&bench.session, 1..3, PIXELS, NOW, |_| 0);

    assert_eq!(seen, bench.rows()[1..3]);
    assert_eq!(bench.session.queue().count_of_rows(), 4);
    assert_eq!(bench.session.queue().row_of("id2"), Some(0));
    assert_eq!(bench.session.queue().id_of_row(3), Some("id5"));
}

#[test]
fn our_own_server_takes_any_order_together_with_the_one_that_was_seen() {
    let mut bench = Bench::open(&FIVE);

    let down = bench.deed(QueueDeed::Down, "id1");

    bench.press(&down);

    assert_eq!(
        bench.asked_for("tiller.queue.order"),
        [&json!({
            "seen": ["id1", "id2", "id3", "id4", "id5"],
            "wanted": ["id3", "id1", "id2", "id4", "id5"]
        })]
    );
    assert_eq!(
        bench.session.queue().place_in_words("id2"),
        "benchy.gcode is number 2 of 4 now"
    );

    let to_the_end = bench.deed(QueueDeed::ToEnd, "id1");

    bench.press(&to_the_end);

    assert_eq!(bench.ids(), ["id3", "id4", "id5", "id1", "id2"]);
    assert_eq!(
        bench.shown(),
        named(&[("clip.gcode", 1), ("lid.gcode", 1), ("benchy.gcode", 3)])
    );
}

#[test]
fn a_row_dropped_before_another_goes_there_and_one_dropped_where_it_is_goes_nowhere() {
    let mut bench = Bench::open(&FIVE);
    let place = |bench: &Bench, id, next| QueueWork::before(bench.session.queue(), id, next);

    let where_it_is = [
        place(&bench, "id1", Some("id2")).unwrap(),
        place(&bench, "id1", Some("id3")).unwrap(),
        place(&bench, "id5", None).unwrap(),
        bench.deed(QueueDeed::Up, "id1"),
        bench.deed(QueueDeed::Down, "id5"),
    ];

    for action in where_it_is {
        assert_eq!(
            bench.refusal(&action),
            Reason::AlreadyThere("benchy.gcode".to_owned())
        );
    }

    assert_eq!(place(&bench, "gone", None), None);
    assert_eq!(place(&bench, "id1", Some("gone")), None);

    let queue = bench.session.queue();

    assert_eq!(QueueWork::into_gap(queue, "id3", 1), None);
    assert_eq!(QueueWork::into_gap(queue, "id3", 2), None);
    assert_eq!(
        QueueWork::into_gap(queue, "id5", 1),
        place(&bench, "id5", Some("id3"))
    );
    assert_eq!(
        QueueWork::into_gap(queue, "id1", 4),
        place(&bench, "id1", None)
    );
    assert_eq!(
        [-3.0, 0.4, 1.6, 99.0].map(|down| queue.gap_at(down)),
        [0, 0, 2, 4]
    );

    let up = place(&bench, "id5", Some("id3")).unwrap();

    bench.press(&up);

    assert_eq!(bench.ids(), ["id1", "id2", "id5", "id3", "id4"]);
    assert_eq!(bench.rows()[0].count, 3);
}

#[test]
fn a_stock_server_brings_a_row_to_the_front_and_nothing_else() {
    let mut bench = Bench::at_a_stock_server(&[
        "clip.gcode",
        "parts/lid.gcode",
        "benchy.gcode",
        "benchy.gcode",
    ]);

    let refused = [
        (QueueDeed::Down, "id1"),
        (QueueDeed::ToEnd, "id1"),
        (QueueDeed::Up, "id3"),
    ];

    for (deed, id) in refused {
        assert_eq!(
            bench.refusal(&bench.deed(deed, id)),
            QueueReason::OnlyToTheFront.into()
        );
    }

    let to_the_front = bench.deed(QueueDeed::ToFront, "id3");

    bench.press(&to_the_front);

    assert_eq!(
        bench.asked_for("server.job_queue.jump"),
        [&json!({"job_id": "id4"}), &json!({"job_id": "id3"})]
    );
    assert_eq!(bench.asked_for("tiller.queue.order").len(), 0);
    assert_eq!(bench.asked_for("server.job_queue.post_job").len(), 0);
    assert_eq!(bench.ids(), ["id3", "id4", "id1", "id2"]);
    assert_eq!(bench.session.queue().row_of("id3"), Some(0));
}

#[test]
fn a_jump_nobody_announces_is_read_again() {
    let mut bench = Bench::at_a_stock_server(&["clip.gcode", "benchy.gcode"]);

    let up = bench.deed(QueueDeed::Up, "id2");

    bench.session.press(NOW, &up, None).unwrap();
    bench.converse();

    assert_eq!(
        bench.shown(),
        named(&[("benchy.gcode", 1), ("clip.gcode", 1)])
    );
}

#[test]
fn an_order_made_for_a_queue_that_has_changed_is_not_sent_and_a_refused_one_reads_it_again() {
    let mut bench = Bench::open(&FIVE);

    let up = bench.deed(QueueDeed::Up, "id4");

    bench.line_up("clip.gcode");
    bench.announce("jobs_added");
    bench.converse();

    assert_eq!(bench.refusal(&up), QueueReason::Changed.into());

    let up = bench.deed(QueueDeed::Up, "id4");
    let ticket = bench.session.press(NOW, &up, None).unwrap();

    bench.line_up("old.gcode");
    bench
        .refusals
        .insert("tiller.queue.order", "The queue was changed meanwhile");
    bench.converse();

    assert!(matches!(ticket.outcome(), Some(Err(_))));
    assert_eq!(bench.session.queue().jobs().len(), 7);
}

#[test]
fn one_more_goes_behind_its_row_and_one_less_takes_the_last_of_it() {
    let mut bench = Bench::open(&FIVE);

    let more = bench.deed(QueueDeed::OneMore, "id1");

    assert_eq!(bench.session.offer(&more), Offer::Ready);

    bench.press(&more);

    assert_eq!(bench.ids(), ["id1", "id2", "id6", "id3", "id4", "id5"]);
    assert_eq!(bench.rows()[0].count, 3);

    let less = bench.deed(QueueDeed::OneLess, "id1");

    assert_eq!(bench.session.offer(&less), Offer::Ready);

    bench.press(&less);

    assert_eq!(bench.ids(), ["id1", "id2", "id3", "id4", "id5"]);

    let last_one = bench.deed(QueueDeed::OneLess, "id3");

    assert_eq!(
        bench.question(&last_one).title,
        "Take clip.gcode out of the queue?"
    );

    bench.press(&last_one);

    assert_eq!(bench.ids(), ["id1", "id2", "id4", "id5"]);
}

#[test]
fn a_stock_server_is_asked_for_one_more_only_of_the_last_row() {
    let mut bench = Bench::at_a_stock_server(&["clip.gcode", "benchy.gcode"]);

    assert_eq!(
        bench.refusal(&bench.deed(QueueDeed::OneMore, "id1")),
        QueueReason::OnlyAtTheEnd.into()
    );

    let more = bench.deed(QueueDeed::OneMore, "id2");

    bench.press(&more);

    assert_eq!(
        bench.shown(),
        named(&[("clip.gcode", 1), ("benchy.gcode", 2)])
    );
}

#[test]
fn taking_out_and_emptying_name_what_goes_and_ask_again_once_that_has_changed() {
    let mut bench = Bench::open(&FIVE);

    let remove = bench.deed(QueueDeed::Remove, "id2");
    let clear = QueueWork::clear(bench.session.queue());

    assert_eq!(
        bench.question(&remove).consequence,
        "Both prints of it go. Its file stays."
    );
    assert_eq!(
        bench.question(&clear).consequence,
        "All 5 prints in it go. Their files stay."
    );
    assert!(matches!(
        bench.session.press(NOW, &clear, None),
        Err(SessionError::NotAgreedTo(_))
    ));

    bench.jobs.remove(0);
    bench.announce("jobs_removed");
    bench.converse();

    assert_eq!(bench.refusal(&remove), QueueReason::Changed.into());

    let remove = bench.deed(QueueDeed::Remove, "id2");

    bench.press(&remove);

    assert_eq!(bench.ids(), ["id3", "id4", "id5"]);

    bench.press(&QueueWork::clear(bench.session.queue()));

    assert_eq!(bench.ids().len(), 0);
    assert_eq!(QueueHead::of(&bench.session, NOW, |_| 0), None);
}

#[test]
fn starting_asks_as_starting_a_print_does_and_says_what_follows() {
    let mut bench = Bench::open(&["clip.gcode", "benchy.gcode", "benchy.gcode"]);
    let start = Action::Queue(QueueWork::Start);

    let of_a_print = bench.question(&Action::Start {
        file: "clip.gcode".to_owned(),
    });
    let of_the_queue = bench.question(&start);

    assert_eq!(of_the_queue.title, "Print clip.gcode?");
    assert!(
        of_the_queue
            .consequence
            .starts_with(&of_a_print.consequence)
    );
    assert!(
        of_the_queue
            .consequence
            .contains("The other 2 prints follow by themselves")
    );
    assert_eq!(bench.head().deed.action, start);

    bench.press(&start);

    assert_eq!(bench.asked_for("server.job_queue.start").len(), 1);
    assert_eq!(bench.head().headline, "Starting clip.gcode");
    assert_eq!(bench.head().deed.action, Action::Queue(QueueWork::Pause));
    assert_eq!(
        bench.refusal(&start),
        QueueReason::BeingStarted("clip.gcode".to_owned()).into()
    );

    bench.press(&Action::Queue(QueueWork::Pause));

    assert_eq!(bench.head().headline, "Paused");
    assert_eq!(
        bench.refusal(&Action::Queue(QueueWork::Pause)),
        QueueReason::PausedAlready.into()
    );
}

#[test]
fn during_a_print_the_queue_is_only_let_go_on_where_it_does_so_by_itself() {
    let start = Action::Queue(QueueWork::Start);
    let bench = Bench::lined_up(&["clip.gcode"])
        .printing("benchy.gcode")
        .connected();

    let question = bench.question(&start);

    assert_eq!(question.title, "Print clip.gcode after this print?");
    assert!(
        question
            .consequence
            .starts_with("It starts by itself once benchy.gcode is complete.")
    );

    let mut by_hand = Bench::lined_up(&["clip.gcode"]).printing("benchy.gcode");

    by_hand.is_automatic = false;
    by_hand.connect();

    assert_eq!(by_hand.refusal(&start), QueueReason::NeverByItself.into());
    assert_eq!(
        by_hand.head().words,
        "It does not go on by itself. Start it once this print is over."
    );
}

#[test]
fn a_print_being_started_stands_alone_and_keeps_its_place() {
    let mut bench = Bench::lined_up(&FIVE);

    bench.state = "starting";
    bench.connect();

    let pinned = Reason::from(QueueReason::BeingStarted("benchy.gcode".to_owned()));

    assert_eq!(bench.rows()[0].note, Some("Being started"));
    assert_eq!((bench.rows()[0].count, bench.rows()[1].count), (1, 1));

    for deed in [QueueDeed::Down, QueueDeed::Remove, QueueDeed::OneLess] {
        assert_eq!(bench.refusal(&bench.deed(deed, "id1")), pinned, "{deed:?}");
    }

    let over_it = QueueWork::before(bench.session.queue(), "id3", Some("id1")).unwrap();
    let to_the_front = bench.deed(QueueDeed::ToFront, "id4");

    assert_eq!(bench.refusal(&over_it), pinned);

    bench.press(&to_the_front);

    assert_eq!(bench.ids(), ["id1", "id4", "id2", "id3", "id5"]);

    bench.press(&QueueWork::clear(bench.session.queue()));

    assert_eq!(bench.ids(), ["id1"]);
}

#[test]
fn why_it_waits_is_told_as_it_happens_and_from_the_console_and_not_longer_than_it_is_so() {
    let mut bench = Bench::lined_up(&FIVE);

    bench.console = json!([
        {"message": "SDCARD_PRINT_FILE FILENAME=\"clip.gcode\"", "time": 5.0, "type": "command"},
        {
            "message": "// Job queue paused: clip.gcode was cancelled",
            "time": 1_798_109_940.0,
            "type": "response"
        },
        {"message": "ok", "time": 1_798_109_950.0, "type": "response"}
    ]);
    bench.connect();

    assert_eq!(
        bench.head().why.as_deref(),
        Some("Today 10:59: clip.gcode was cancelled.")
    );
    assert_eq!(bench.head().tone, Tone::Warning);

    bench.now_in("ready");
    bench.announce("state_changed");

    assert_eq!(bench.head().why, None);

    bench.now_in("paused");
    bench.announce("state_changed");

    assert_eq!(bench.head().why, None);

    bench.tell(
        "notify_gcode_response",
        &json!(["// Job queue paused: Klipper shut down\n// for a reason"]),
    );

    assert_eq!(
        bench.head().why.as_deref(),
        Some("Today 11:00: Klipper shut down for a reason.")
    );
}

#[test]
fn a_reason_from_before_the_last_print_is_no_reason_anymore() {
    let mut bench = Bench::lined_up(&FIVE);

    bench.console = json!([
        {"message": "// Job queue paused: old", "time": 5.0, "type": "response"},
        {"message": "SDCARD_PRINT_FILE FILENAME=\"clip.gcode\"", "time": 6.0, "type": "command"}
    ]);
    bench.connect();

    assert_eq!(bench.head().why, None);
    assert_eq!(bench.head().tone, Tone::Quiet);
}

#[test]
fn what_is_heard_while_the_queue_is_read_is_not_overwritten_by_the_older_answer() {
    let mut bench = Bench::open(&["clip.gcode"]);

    bench.session.read_queue();

    let older = bench.status();
    let asked = bench.drain();

    bench.line_up("benchy.gcode");
    bench.announce("jobs_added");

    assert_eq!(bench.shown().len(), 2);

    let request: Request = serde_json::from_str(&asked[0]).unwrap();
    let answer = json!({"jsonrpc": "2.0", "id": request.id, "result": older});

    bench.session.received(NOW, &answer.to_string()).unwrap();

    assert_eq!(bench.shown().len(), 2);

    bench.asked.clear();
    bench.converse();

    assert_eq!(bench.asked_for("server.job_queue.status").len(), 1);
    assert_eq!(bench.shown().len(), 2);
}

#[test]
fn a_file_is_looked_up_once_however_often_it_is_lined_up_and_again_once_it_has_changed() {
    let mut bench = Bench::open(&FIVE);

    assert_eq!(bench.asked_for("server.files.metadata").len(), 3);

    bench.asked.clear();
    bench
        .files
        .insert("benchy.gcode", a_file(2.0 * HOUR, Some(1.0)));
    bench.tell(
        "notify_filelist_changed",
        &json!([{
            "action": "modify_file",
            "item": {
                "root": "gcodes", "path": "benchy.gcode", "size": 1, "modified": 6.0,
                "permissions": "rw"
            }
        }]),
    );
    bench.converse();

    assert_eq!(
        bench.asked_for("server.files.metadata"),
        [&json!({"filename": "benchy.gcode"})]
    );
    assert_eq!(bench.rows()[0].time_each.as_deref(), Some("2 h 00 min"));
}

#[test]
fn a_long_queue_does_not_ask_for_every_file_at_once() {
    let files: Vec<_> = (0..50).map(|number| format!("{number}.gcode")).collect();
    let mut bench = Bench::lined_up(&files.iter().map(String::as_str).collect::<Vec<_>>());

    bench.session.opened(NOW);
    bench.session.read_queue();

    let mut most = 0;

    loop {
        let waiting = bench.drain();

        if waiting.is_empty() {
            break;
        }

        let lookups = |frame: &&String| frame.contains("server.files.metadata");

        most = most.max(waiting.iter().filter(lookups).count());

        for frame in waiting {
            bench.answer(&frame);
        }
    }

    assert_eq!(most, 6);
    assert_eq!(bench.asked_for("server.files.metadata").len(), 50);
}

#[test]
fn nothing_is_read_before_somebody_looks_at_the_queue() {
    let mut bench = Bench::lined_up(&FIVE);

    bench.session.opened(NOW);
    bench.converse();
    bench.announce("jobs_added");
    bench.converse();

    assert_eq!(bench.asked_for("server.job_queue.status").len(), 0);
}

#[test]
fn a_temperature_is_no_news_about_the_queue() {
    let mut bench = Bench::open(&FIVE);

    bench.session.take_changes();
    bench.tell(
        "notify_status_update",
        &json!([{"extruder": {"temperature": 210.0}}, 2.0]),
    );

    assert!(!bench.session.take_changes().is_about(Topic::Queue));

    bench.announce("state_changed");

    assert!(bench.session.take_changes().is_about(Topic::Queue));
}

#[test]
fn a_lost_connection_loses_what_was_asked_keeps_what_was_seen_and_reads_it_again() {
    let mut bench = Bench::open(&FIVE);

    let up = bench.deed(QueueDeed::Up, "id4");
    let ticket = bench.session.press(NOW, &up, None).unwrap();

    bench.session.closed();

    assert!(matches!(ticket.outcome(), Some(Err(_))));
    assert_eq!(bench.shown().len(), 4);
    assert_eq!(bench.rows()[0].ends, "–");
    assert_eq!(bench.head().words, "Not connected to the printer.");
    assert_eq!(bench.refusal(&up), Reason::NotConnected);
    assert!(!bench.session.has_unsent());

    bench.jobs.truncate(2);
    bench.connect();

    assert_eq!(bench.shown(), named(&[("benchy.gcode", 2)]));
    assert_eq!(bench.asked_for("tiller.queue.order").len(), 0);
}

#[test]
fn a_page_without_rows_says_why() {
    let title = |bench: &Bench| QueueBlank::of(&bench.session).map(|blank| blank.title);

    assert_eq!(title(&Bench::lined_up(&FIVE)), Some("No queue to show"));
    assert_eq!(title(&Bench::open(&FIVE)), None);

    let empty = QueueBlank::of(&Bench::open(&[]).session).unwrap();

    assert_eq!(empty.title, "Nothing is lined up");
    assert!(empty.can_add && !empty.can_try_again);

    let mut without = Bench::lined_up(&FIVE);

    without.has_a_queue = false;
    without.connect();

    assert_eq!(title(&without), Some("No queue here"));
    assert_eq!(
        without.refusal(&Action::Queue(QueueWork::Start)),
        Reason::NoQueue
    );

    let mut failing = Bench::lined_up(&FIVE);

    failing
        .refusals
        .insert("server.job_queue.status", "Not now");
    failing.connect();

    let blank = QueueBlank::of(&failing.session).unwrap();

    assert_eq!(blank.words, "Not now");
    assert!(blank.can_try_again);

    failing.refusals.clear();
    failing.session.read_queue_again();
    failing.converse();

    assert_eq!(title(&failing), None);
}

#[test]
fn the_rows_between_a_dragged_one_and_where_it_would_go_make_way() {
    let places = |from, gap| {
        (0..5)
            .map(|row| QueueRow::place_making_way(row, from, gap))
            .collect::<Vec<_>>()
    };

    assert_eq!(places(1, 4), [0, 3, 1, 2, 4]);
    assert_eq!(places(3, 1), [0, 2, 3, 1, 4]);
    assert_eq!(places(2, 3), [0, 1, 2, 3, 4]);
    assert_eq!(places(0, 5), [4, 0, 1, 2, 3]);
}

#[test]
fn whoever_queued_a_print_is_named_beside_it_and_stays_so_when_it_moves() {
    let mut bench = Bench::lined_up(&["benchy.gcode", "clip.gcode", "parts/lid.gcode"]);

    bench.queued_by("id1", "ann");
    bench.queued_by("id3", "bob");

    let mut bench = bench.connected();

    let named = bench.named_beside();
    let first = bench.rows().remove(0);

    assert_eq!(
        named,
        [Some("by ann".to_owned()), None, Some("by bob".to_owned())]
    );
    assert_eq!(first.place(), "Next · by ann");
    assert!(
        first.in_words.contains("Next, by ann"),
        "{}",
        first.in_words
    );
    assert_eq!(bench.rows()[2].place(), "by bob · parts");
    assert_eq!(bench.asked_for("tiller.queue.people").len(), 1);

    bench.press(&bench.deed(QueueDeed::Down, "id1"));

    assert_eq!(
        bench.named_beside(),
        [None, Some("by ann".to_owned()), Some("by bob".to_owned())]
    );
    assert_eq!(bench.asked_for("tiller.queue.people").len(), 0);

    bench.queued_by("id4", "cy");
    bench.line_up("benchy.gcode");
    bench.told_as_ours_are();

    assert_eq!(bench.named_beside()[3], Some("by cy".to_owned()));

    bench.session.closed();
    bench.asked.clear();
    bench.connect();

    assert_eq!(bench.named_beside()[1], Some("by ann".to_owned()));
    assert_eq!(bench.asked_for("tiller.queue.people").len(), 1);
}

#[test]
fn a_row_of_several_peoples_prints_counts_each_of_them() {
    let mut bench = Bench::lined_up(&["benchy.gcode"; 4]);

    bench.queued_by("id1", "ann");
    bench.queued_by("id2", "bob");
    bench.queued_by("id3", "ann");

    let bench = bench.connected();

    assert_eq!(
        bench.named_beside(),
        [Some("2 by ann, 1 by bob".to_owned())]
    );
}

#[test]
fn a_stock_server_is_not_asked_who_queued_and_nobody_is_named() {
    let bench = Bench::at_a_stock_server(&["benchy.gcode"]);

    assert_eq!(bench.asked_for("tiller.queue.people").len(), 0);
    assert_eq!(bench.named_beside(), [None]);
    assert_eq!(bench.rows()[0].place(), "Next");
}
