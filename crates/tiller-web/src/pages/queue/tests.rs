use serde_json::{Value, json};
use tiller_client::{Action, Question, QueueDeed, QueueHead, QueueWork, Reason, SessionOptions};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::{head::follow_the_head, *};
use crate::{controls::Controls, link::Sent};

const PIXELS: u32 = 48;
const ORDER: &str = "tiller.queue.order";

struct Bench {
    link: Link,
    jobs: StoredValue<Vec<(String, String)>>,
    state: StoredValue<&'static str>,
    _owner: Owner,
}

impl Bench {
    fn lined_up(files: &[&str]) -> Self {
        let owner = Owner::new();

        owner.set();

        let bench = Self {
            link: Link::over(Session::new(SessionOptions::new(
                "test",
                "1",
                ClientKind::Web,
            ))),
            jobs: StoredValue::new(
                files
                    .iter()
                    .enumerate()
                    .map(|(at, file)| (format!("id{at}"), (*file).to_owned()))
                    .collect(),
            ),
            state: StoredValue::new("paused"),
            _owner: owner,
        };

        bench
            .link
            .change(|session| session.opened(since_the_epoch()));
        bench.answer_everything();
        bench.link.read_queue();
        bench.answer_everything();
        bench
    }

    fn rows(&self) -> Memo<ShownRows> {
        follow_the_rows(
            self.link,
            Signal::stored(since_the_epoch()),
            Signal::stored(0..20),
            PIXELS,
        )
    }

    fn head(&self) -> Memo<Option<QueueHead>> {
        follow_the_head(self.link, Signal::stored(since_the_epoch()))
    }

    fn deed(&self, deed: QueueDeed, id: &str) -> Action {
        self.link
            .read(|session| deed.action(session.queue(), id).unwrap())
    }

    fn status(&self) -> Value {
        json!({"queued_jobs": self.listed(), "queue_state": self.state.get_value()})
    }

    fn listed(&self) -> Value {
        self.jobs
            .get_value()
            .iter()
            .map(|(id, file)| {
                json!({
                    "filename": file, "job_id": id, "time_added": 1.0, "time_in_queue": 1.0
                })
            })
            .collect()
    }

    fn announce(&self) {
        self.tell(
            "notify_job_queue_changed",
            &json!([{
                "action": "state_changed",
                "updated_queue": self.listed(),
                "queue_state": self.state.get_value()
            }]),
        );
    }

    fn tell(&self, method: &str, params: &Value) {
        self.hear(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    fn answer_everything(&self) -> Vec<String> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();

            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true,
                    "klippy_state": "ready",
                    "moonraker_version": "v0.9.3",
                    "components": ["file_manager", "job_queue", "tiller"]
                }),
                "printer.info" => json!({"state": "ready", "state_message": ""}),

                "printer.objects.list" => {
                    json!({"objects": ["print_stats", "virtual_sdcard", "extruder"]})
                }

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                    "print_stats": {"filename": "", "state": "standby"},
                    "virtual_sdcard": {"progress": 0.0},
                    "extruder": {"temperature": 20.0, "target": 0.0}
                }}),

                "server.files.metadata" => json!({
                    "filename": sent["params"]["filename"],
                    "size": 1,
                    "modified": 1.0,
                    "estimated_time": 600.0
                }),

                "server.job_queue.status" => self.status(),
                "tiller.queue.people" => json!({"people": {"id1": "ann"}}),

                ORDER => {
                    let wanted = sent["params"]["wanted"].as_array().unwrap();
                    let place = |id: &str| wanted.iter().position(|there| there == id);

                    self.jobs
                        .update_value(|jobs| jobs.sort_by_key(|(id, _)| place(id)));
                    self.announce();
                    self.status()
                }

                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),
                _ => json!("ok"),
            };

            asked.push(request.method.clone());
            self.hear(&json!({"jsonrpc": "2.0", "id": request.id, "result": result}));
        }

        asked
    }

    fn hear(&self, message: &Value) {
        self.link.change(|session| {
            session
                .received(since_the_epoch(), &message.to_string())
                .unwrap();
        });
    }
}

fn names(rows: Memo<ShownRows>) -> Vec<(usize, String, usize)> {
    rows.get_untracked()
        .into_iter()
        .map(|(index, row)| (index, row.name, row.count))
        .collect()
}

fn named(rows: &[(usize, &str, usize)]) -> Vec<(usize, String, usize)> {
    rows.iter()
        .map(|(index, name, count)| (*index, (*name).to_owned(), *count))
        .collect()
}

fn beside(rows: Memo<ShownRows>) -> Vec<Option<String>> {
    rows.get_untracked()
        .into_iter()
        .map(|(_, row)| row.by)
        .collect()
}

#[test]
fn a_moved_row_is_shown_where_the_server_put_it() {
    let bench = Bench::lined_up(&["a.gcode", "b.gcode", "b.gcode"]);
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let rows = bench.rows();

    assert_eq!(names(rows), named(&[(0, "a.gcode", 1), (1, "b.gcode", 2)]));
    assert_eq!(beside(rows), [None, Some("1 by ann".to_owned())]);

    controls.press(&bench.deed(QueueDeed::Up, "id1"), sent);

    assert_eq!(controls.question(), None);
    assert_eq!(bench.answer_everything(), [ORDER]);
    assert_eq!(names(rows), named(&[(0, "b.gcode", 2), (1, "a.gcode", 1)]));
    assert_eq!(beside(rows), [Some("1 by ann".to_owned()), None]);
}

#[test]
fn a_change_made_elsewhere_is_shown_and_an_order_from_before_it_is_not_sent() {
    let bench = Bench::lined_up(&["a.gcode", "b.gcode"]);
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let rows = bench.rows();

    let made_before = bench.deed(QueueDeed::Up, "id1");

    bench
        .jobs
        .update_value(|jobs| jobs.push(("id9".to_owned(), "c.gcode".to_owned())));
    bench.announce();
    bench.answer_everything();

    assert_eq!(names(rows).len(), 3);

    controls.press(&made_before, sent);

    assert_eq!(bench.answer_everything(), Vec::<String>::new());
    assert!(sent.read_untracked().is_none());
}

#[test]
fn the_start_of_the_queue_is_asked_about_like_the_start_of_a_print() {
    let bench = Bench::lined_up(&["a.gcode"]);
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let start = Action::Queue(QueueWork::Start);

    assert_eq!(bench.head().get_untracked().unwrap().deed.action, start);

    controls.press(&start, sent);

    let at_first: Question = controls.question().unwrap();
    let looked_up = bench.answer_everything();

    let known = bench
        .link
        .read(|session| session.offer(&start).question().cloned());

    controls.show_what_was_looked_up(known);

    let then = controls.question().unwrap();

    assert_eq!(at_first.title, "Print a.gcode?");
    assert!(at_first.is_provisional);
    assert_eq!(looked_up, ["tiller.files.check"]);
    assert_eq!(then.title, "Print a.gcode?");
    assert!(!then.is_provisional);

    controls.answer_yes();

    assert_eq!(bench.answer_everything(), ["server.job_queue.start"]);
}

#[test]
fn a_temperature_does_not_draw_the_queue_again() {
    let bench = Bench::lined_up(&["a.gcode", "b.gcode"]);
    let (rows, head) = (bench.rows(), bench.head());
    let drawn = StoredValue::new(0);

    let drawing = Memo::new(move |_| {
        rows.with(|_| ());
        head.with(|_| ());
        drawn.update_value(|drawn| *drawn += 1);
        drawn.get_value()
    });

    drawing.get_untracked();
    bench.tell(
        "notify_status_update",
        &json!([{"extruder": {"temperature": 210.0}}, 2.0]),
    );
    drawing.get_untracked();

    assert_eq!(drawn.get_value(), 1);

    bench.state.set_value("loading");
    bench.announce();
    drawing.get_untracked();

    assert_eq!(drawn.get_value(), 2);
    assert_eq!(
        bench.link.read(|session| session
            .offer(&Action::Queue(QueueWork::Start))
            .reason()
            .map(Reason::to_string)),
        Some("a.gcode is being started".to_owned())
    );
}
