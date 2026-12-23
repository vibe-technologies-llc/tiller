use std::ops::Range;

use serde_json::{Value, json};
use tiller_client::{Action, Ending, LookedUp, SessionOptions};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::{
    about::follow_one,
    prints::{Search, ShownRows, find, follow_the_rows},
    *,
};
use crate::{controls::Controls, link::Sent};

const START_PRINT: &str = "printer.print.start";
const DELETE_JOB: &str = "server.history.delete_job";
const THOUSANDS: u32 = 3_000;
const PIXELS: u32 = 48;

struct Bench {
    link: Link,
    today: Signal<Day>,
    search: RwSignal<PrintSearch>,
    newest_first: StoredValue<Vec<Value>>,
    _owner: Owner,
}

impl Bench {
    fn with(newest_first: Vec<Value>) -> Self {
        let owner = Owner::new();

        owner.set();

        let link = Link::over(Session::new(SessionOptions::new(
            "test",
            "1",
            ClientKind::Web,
        )));
        let bench = Self {
            link,
            today: Signal::stored(Day::of(since_the_epoch(), seconds_east)),
            search: RwSignal::default(),
            newest_first: StoredValue::new(newest_first),
            _owner: owner,
        };

        link.change(|session| session.opened(since_the_epoch()));
        bench.answer_everything();
        link.read_prints(Span::All.reach(bench.today.get_untracked()));
        bench.answer_everything();

        bench
    }

    fn search(&self) -> Search {
        Search {
            wanted: self.search.into(),
            today: self.today,
        }
    }

    fn rows(&self, window: Signal<Range<usize>>) -> Memo<ShownRows> {
        let found = find(self.link, self.search());

        follow_the_rows(self.link, found, self.today, window, PIXELS)
    }

    fn answer_everything(&self) -> Vec<String> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();
            let place =
                |name: &str| usize::try_from(sent["params"][name].as_u64().unwrap()).unwrap();

            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true,
                    "klippy_state": "ready",
                    "moonraker_version": "v0.9.3",
                    "components": ["history"]
                }),
                "printer.info" => json!({"state": "ready", "state_message": ""}),
                "printer.objects.list" => json!({"objects": ["print_stats", "virtual_sdcard"]}),

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                    "print_stats": {"filename": "", "state": "standby"},
                    "virtual_sdcard": {"progress": 0.0}
                }}),

                "server.history.list" => json!({
                    "count": 100,
                    "jobs": self.newest_first.with_value(|jobs| {
                        jobs.iter()
                            .skip(place("start"))
                            .take(place("limit"))
                            .cloned()
                            .collect::<Vec<_>>()
                    })
                }),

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

fn a_print(number: u32, status: &str) -> Value {
    let hours_ago = f64::from(THOUSANDS - number);
    let began = since_the_epoch().as_secs_f64() - hours_ago * 3600.0;

    json!({
        "job_id": format!("{number:06X}"),
        "filename": format!("{number}.gcode"),
        "exists": true,
        "status": status,
        "start_time": began,
        "end_time": began + 1800.0,
        "print_duration": 1500.0,
        "total_duration": 1800.0,
        "filament_used": 2_000.0,
        "metadata": {},
        "auxiliary_data": []
    })
}

fn thousands() -> Vec<Value> {
    (0..THOUSANDS)
        .rev()
        .map(|number| {
            a_print(
                number,
                if number % 10 == 0 {
                    "cancelled"
                } else {
                    "completed"
                },
            )
        })
        .collect()
}

fn names(rows: Memo<ShownRows>) -> Vec<(usize, String)> {
    rows.get_untracked()
        .into_iter()
        .map(|(index, row)| (index, row.name))
        .collect()
}

#[test]
fn of_thousands_of_prints_only_the_rows_in_sight_are_drawn() {
    let bench = Bench::with(thousands());
    let window = RwSignal::new(0..20);

    let rows = bench.rows(window.into());

    assert!(bench.link.read(|session| session.prints().is_whole()));
    assert_eq!(names(rows).len(), 20);
    assert_eq!(names(rows)[0], (0, "2999.gcode".to_owned()));

    window.set(1_500..1_520);

    assert_eq!(names(rows).len(), 20);
    assert_eq!(names(rows)[0], (1_500, "1499.gcode".to_owned()));

    bench
        .search
        .update(|search| search.ending = Some(Ending::Cancelled));
    window.set(295..320);

    assert_eq!(names(rows).len(), 5);
}

#[test]
fn a_print_that_ends_meanwhile_is_there_by_itself() {
    let bench = Bench::with(vec![a_print(1, "completed")]);
    let rows = bench.rows(Signal::stored(0..20));

    assert_eq!(names(rows).len(), 1);

    bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_history_changed",
        "params": [{"action": "finished", "job": a_print(2, "completed")}]
    }));

    assert_eq!(names(rows)[0], (0, "2.gcode".to_owned()));
    assert_eq!(names(rows).len(), 2);
}

#[test]
fn printing_again_and_deleting_are_asked_about_by_name() {
    let bench = Bench::with(vec![a_print(7, "completed")]);
    let controls = Controls::new(bench.link);
    let about = follow_one(bench.link, "000007".into(), PIXELS)
        .get_untracked()
        .unwrap();
    let sent = RwSignal::new(None::<Sent>);

    let ask = |action: &Action| {
        controls.press(action, sent);

        assert_eq!(bench.answer_everything(), Vec::<String>::new());
        controls.question().unwrap().title
    };

    assert!(ask(&about.again.unwrap()).contains("7.gcode"));

    controls.answer_yes();

    assert_eq!(bench.answer_everything(), [START_PRINT]);
    assert!(ask(&about.deletion.unwrap()).contains("7.gcode"));

    controls.answer_yes();

    assert_eq!(bench.answer_everything()[0], DELETE_JOB);
    assert_eq!(
        bench.link.read(|session| session.prints().print("000007")),
        LookedUp::Missing
    );
}
