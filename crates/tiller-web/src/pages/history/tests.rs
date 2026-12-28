use std::ops::Range;

use serde_json::{Value, json};
use tiller_client::{AboutPrint, Action, Ending, LookedUp, PrintImport, SessionOptions};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::{
    about::follow_one,
    importing::{Answer, ImportButton, ImportDesk},
    prices::PriceDesk,
    prints::{Search, ShownRows, find, follow_the_rows},
    statistics::follow_the_statistics,
    *,
};
use crate::{bench, controls::Controls, link::Sent};

const START_PRINT: &str = "printer.print.start";
const POST_ITEM: &str = "server.database.post_item";
const DELETE_JOB: &str = "server.history.delete_job";
const THOUSANDS: u32 = 3_000;
const PIXELS: u32 = 48;

struct Bench {
    link: Link,
    today: Signal<Day>,
    search: RwSignal<PrintSearch>,
    newest_first: StoredValue<Vec<Value>>,
    prices: StoredValue<Value>,
    refuses_prices: StoredValue<bool>,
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
            prices: StoredValue::new(json!({})),
            refuses_prices: StoredValue::new(false),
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

                "server.database.get_item" => json!({
                    "namespace": "tiller_prices",
                    "key": null,
                    "value": self.prices.get_value()
                }),

                POST_ITEM if self.refuses_prices.get_value() => {
                    asked.push(request.method.clone());
                    self.hear(&json!({
                        "jsonrpc": "2.0",
                        "id": request.id,
                        "error": {"code": 500, "message": "No space left on device"}
                    }));
                    continue;
                }

                POST_ITEM => {
                    let key = sent["params"]["key"].as_array().unwrap();

                    self.prices.update_value(|prices| {
                        let place = key
                            .iter()
                            .fold(prices, |place, part| &mut place[part.as_str().unwrap()]);

                        *place = sent["params"]["value"].clone();
                    });
                    json!({})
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

fn of_pla(number: u32) -> Value {
    let mut print = a_print(number, "completed");

    print["metadata"] = json!({
        "filament_type": "PLA",
        "filament_total": 2_000.0,
        "filament_weight_total": 6.0
    });
    print
}

fn cost_of(about: &AboutPrint) -> Option<&str> {
    about
        .sections
        .iter()
        .flat_map(|section| &section.facts)
        .find(|(label, _)| label.starts_with("Cost"))
        .map(|(_, value)| value.as_str())
}

#[test]
fn a_price_typed_in_another_app_gives_the_cost_of_a_print_and_of_a_span() {
    let bench = Bench::with(vec![of_pla(THOUSANDS - 1), of_pla(THOUSANDS - 2)]);
    let id = format!("{:06X}", THOUSANDS - 1);

    let about = follow_one(bench.link, id.into(), PIXELS);
    let span = Signal::stored(Span::Month);
    let shown = follow_the_statistics(bench.link, span, bench.today);
    let cost_of_the_span = || {
        shown
            .get_untracked()
            .statistics
            .figures
            .into_iter()
            .find(|figure| figure.label == "Cost")
            .map(|figure| figure.value)
    };

    assert_eq!(cost_of(&about.get_untracked().unwrap()), None);
    assert_eq!(cost_of_the_span(), None);

    bench.prices.set_value(json!({
        "currency": {"sign": "€", "stands_before": false, "decimals": 2},
        "filament": {"PLA": {"per_kilogram": 25.0}}
    }));
    bench.link.check_now();
    bench.answer_everything();

    assert_eq!(cost_of(&about.get_untracked().unwrap()), Some("0.15 €"));
    assert_eq!(cost_of_the_span().unwrap(), "0.30 €");
}

#[test]
fn prices_that_were_refused_stay_typed_and_those_that_were_kept_close_the_dialog() {
    let bench = Bench::with(vec![of_pla(1)]);
    let desk = PriceDesk::new(bench.link);
    let is_open = || desk.form.with_untracked(Option::is_some);

    desk.open();
    desk.change(|form| form.type_price(0, "25,5".to_owned()));
    desk.save();

    assert_eq!(bench.answer_everything(), Vec::<String>::new());

    desk.change(|form| form.type_sign("€".to_owned()));
    bench.refuses_prices.set_value(true);
    desk.save();

    assert_eq!(bench.answer_everything(), [POST_ITEM, POST_ITEM]);

    desk.close_once_kept();

    assert!(is_open());

    bench.refuses_prices.set_value(false);
    desk.save();
    bench.answer_everything();
    desk.close_once_kept();

    assert!(!is_open());
    assert_eq!(
        bench.prices.get_value()["filament"],
        json!({"PLA": {"per_kilogram": 25.5}})
    );
}

const IMPORT: &str = "tiller.history.import";

fn what_was_sent(bench: &bench::Bench) -> Vec<Value> {
    bench
        .answer_everything()
        .into_iter()
        .filter(|(method, _)| method == IMPORT)
        .map(|(_, params)| params)
        .collect()
}

#[test]
fn an_import_without_an_address_says_so_and_with_one_tells_what_came() {
    let mut bench = bench::Bench::beside_tillerd(json!({}));

    bench.answers(
        IMPORT,
        json!({
            "moonraker": "http://old.local:7125",
            "new": 2,
            "already_there": 1,
            "recorded_by_both": 0,
            "not_here_any_more": 0,
            "not_over_yet": 0,
            "left_out": []
        }),
    );

    let desk = ImportDesk::new(bench.link);

    desk.open();
    desk.send();

    assert_eq!(desk.problem().as_deref(), Some(PrintImport::NO_ADDRESS));
    assert_eq!(what_was_sent(&bench), Vec::<Value>::new());

    desk.change(|entered| entered.address = " old.local ".to_owned());
    desk.change(|entered| entered.api_key = "a-key".to_owned());

    assert_eq!(desk.problem(), None);

    desk.send();

    assert_eq!(desk.answer.get_untracked(), Answer::Waiting);

    desk.send();

    assert_eq!(
        what_was_sent(&bench),
        [json!({"from": "old.local", "api_key": "a-key"})]
    );
    assert_eq!(
        desk.answer.get_untracked(),
        Answer::Came(vec![
            "2 prints came from http://old.local:7125.".to_owned(),
            "1 already here.".to_owned(),
        ])
    );

    desk.close();
    desk.open();

    assert_eq!(desk.answer.get_untracked(), Answer::NotAsked);
    assert_eq!(desk.entered.get_untracked().unwrap().api_key, "");
}

#[test]
fn an_import_that_was_refused_says_why_and_keeps_what_was_typed() {
    let bench = bench::Bench::beside_tillerd(json!({}));
    let desk = ImportDesk::new(bench.link);

    desk.open();
    desk.change(|entered| entered.address = "nobody.local".to_owned());
    desk.send();

    let frame = bench.link.change(Session::next_frame).unwrap();
    let request: Request = serde_json::from_str(&frame).unwrap();

    bench.hear(&json!({
        "jsonrpc": "2.0",
        "id": request.id,
        "error": {"code": 400, "message": "nobody answers at nobody.local"}
    }));

    assert_eq!(
        desk.problem().as_deref(),
        Some("Nobody answers at nobody.local.")
    );
    assert_eq!(
        desk.entered.get_untracked().unwrap().address,
        "nobody.local"
    );

    desk.change(|entered| entered.address.push('x'));

    assert_eq!(desk.problem(), None);
}

#[test]
fn importing_prints_is_offered_beside_tillerd_and_not_at_a_stock_moonraker() {
    let button = |server: &[&str]| {
        let bench = bench::Bench::beside(
            json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "moonraker_version": "v0.9.3",
                "components": server
            }),
            json!({}),
        );

        provide_context(bench.link);

        view! { <ImportButton /> }.to_html()
    };

    assert!(button(&["history", "tiller"]).contains(PrintImport::OPEN));
    assert!(!button(&["history"]).contains(PrintImport::OPEN));
}
