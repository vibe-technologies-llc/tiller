mod prices;

use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    AboutPrint, Action, Day, Ending, FilePath, HistoryBlank, LookedUp, Offer, Phase, PrintOrder,
    PrintRow, PrintSearch, Ranked, Reach, Session, SessionOptions, Span, Statistics, Tone,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const MIDNIGHT_IN_WARSAW: f64 = 1_798_066_800.0;
const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;
const NOW: Duration = Duration::from_hours(499_475);
const PIXELS: u32 = 64;

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    newest_first: Vec<Value>,
    refusal: Option<&'static str>,
    prices: Value,
    asked: Vec<Request>,
}

impl Bench {
    fn new(newest_first: Vec<Value>) -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["history"],
            newest_first,
            refusal: None,
            prices: Value::Null,
            asked: Vec::new(),
        }
    }

    fn live(newest_first: Vec<Value>) -> Self {
        let mut bench = Self::new(newest_first);

        bench.connect();

        assert_eq!(bench.session.phase(), Phase::Live);

        bench
    }

    fn read(newest_first: Vec<Value>) -> Self {
        let mut bench = Self::live(newest_first);

        bench.reach(Reach::everything());

        bench
    }

    fn connect(&mut self) {
        self.session.opened(NOW);
        self.converse();
    }

    fn reach(&mut self, reach: Reach) {
        self.session.read_prints(reach);
        self.converse();
    }

    fn converse(&mut self) {
        while self.answer_one() {}
    }

    fn answer_one(&mut self) -> bool {
        let Some(frame) = self.session.next_frame() else {
            return false;
        };

        let request: Request = serde_json::from_str(&frame).unwrap();
        let mut answer = match (self.refusal, request.method.starts_with("server.history")) {
            (Some(words), true) => json!({"error": {"code": 500, "message": words}}),
            _ => self.result(&request),
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = serde_json::to_value(&request.id).unwrap();

        self.asked.push(request);
        self.session.received(NOW, &answer.to_string()).unwrap();
        true
    }

    fn result(&mut self, request: &Request) -> Value {
        let asked = serde_json::to_value(request).unwrap()["params"].clone();

        let result = match request.method.as_str() {
            method if method.starts_with("server.database.") => {
                return self.answer_of_the_database(method, &asked);
            }

            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "moonraker_version": "v0.9.3",
                "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),

            "printer.objects.list" => {
                json!({"objects": ["print_stats", "configfile", "virtual_sdcard"]})
            }

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": "standby", "filename": ""},
                "virtual_sdcard": {"is_active": false, "progress": 0.0},
                "configfile": {"settings": {"extruder": {"filament_diameter": 1.75}}}
            }}),

            "server.history.list" => {
                let place = |name: &str| usize::try_from(asked[name].as_u64().unwrap()).unwrap();
                let page: Vec<_> = self
                    .newest_first
                    .iter()
                    .skip(place("start"))
                    .take(place("limit"))
                    .cloned()
                    .collect();

                json!({"count": page.len(), "jobs": page})
            }

            "server.history.totals" => json!({
                "job_totals": {
                    "total_jobs": 12,
                    "total_time": 500_000.0,
                    "total_print_time": 400_000.0,
                    "total_filament_used": 1_234_567.0,
                    "longest_job": 90_000.0,
                    "longest_print": 80_000.0
                },
                "auxiliary_totals": []
            }),

            "server.history.get_job" => {
                match self
                    .newest_first
                    .iter()
                    .find(|job| job["job_id"] == asked["uid"])
                {
                    Some(job) => json!({"job": job}),
                    None => return json!({"error": {"code": 404, "message": "Invalid job uid"}}),
                }
            }

            "server.history.delete_job" => {
                self.newest_first
                    .retain(|job| job["job_id"] != asked["uid"]);
                json!({"deleted_jobs": [asked["uid"]]})
            }

            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        };

        json!({"result": result})
    }

    fn hear_of(&mut self, action: &str, job: &Value) {
        self.notify(
            "notify_history_changed",
            &json!({"action": action, "job": job}),
        );
    }

    fn notify(&mut self, method: &str, news: &Value) {
        let frame = json!({"jsonrpc": "2.0", "method": method, "params": [news]});

        self.session.received(NOW, &frame.to_string()).unwrap();
        self.converse();
    }

    fn pages_asked_for(&self) -> usize {
        self.asked
            .iter()
            .filter(|request| request.method == "server.history.list")
            .count()
    }

    fn ids(&self) -> Vec<String> {
        self.found(&PrintSearch::default())
    }

    fn found(&self, search: &PrintSearch) -> Vec<String> {
        search
            .find(self.session.prints(), NOW, in_warsaw)
            .prints
            .iter()
            .map(|print| print.id.clone())
            .collect()
    }

    fn row(&self, id: &str) -> PrintRow {
        let LookedUp::Found(print) = self.session.prints().print(id) else {
            panic!("no print {id}");
        };

        PrintRow::of(&self.session, &print, PIXELS, NOW, in_warsaw)
    }

    fn about(&self, id: &str) -> AboutPrint {
        let LookedUp::Found(print) = self.session.prints().print(id) else {
            panic!("no print {id}");
        };

        AboutPrint::of(&self.session, &print, PIXELS, NOW, in_warsaw)
    }

    fn statistics(&self, span: Span) -> Statistics {
        Statistics::of(&self.session, span, NOW, in_warsaw)
    }
}

fn in_warsaw(_moment: Duration) -> i32 {
    3600
}

fn a_print(id: &str, began: f64, hours: f64, metres: f64) -> Value {
    json!({
        "job_id": id,
        "filename": format!("parts/{id}.gcode"),
        "exists": true,
        "status": "completed",
        "start_time": began,
        "end_time": began + hours * HOUR + 600.0,
        "print_duration": hours * HOUR,
        "total_duration": hours * HOUR + 600.0,
        "filament_used": metres * 1000.0,
        "metadata": {
            "filament_total": 10_000.0,
            "filament_weight_total": 30.0,
            "filament_type": "PLA"
        },
        "auxiliary_data": []
    })
}

fn with(mut job: Value, changes: &Value) -> Value {
    for (name, value) in changes.as_object().unwrap() {
        job[name] = value.clone();
    }

    job
}

fn under_way(id: &str) -> Value {
    with(
        a_print(id, MIDNIGHT_IN_WARSAW + 11.0 * HOUR, 0.5, 1.0),
        &json!({"status": "in_progress", "end_time": null}),
    )
}

fn many(count: u32) -> Vec<Value> {
    (0..count)
        .rev()
        .map(|number| {
            let before = f64::from(count - number) * HOUR;

            a_print(
                &format!("{number:06X}"),
                MIDNIGHT_IN_WARSAW - before,
                0.5,
                1.0,
            )
        })
        .collect()
}

fn figure(statistics: &Statistics, label: &str) -> (String, String) {
    let figure = statistics
        .figures
        .iter()
        .find(|figure| figure.label == label)
        .unwrap();

    (figure.value.clone(), figure.note.clone())
}

fn fact(about: &AboutPrint, section: &str, label: &str) -> Option<String> {
    about
        .sections
        .iter()
        .find(|known| known.title == section)?
        .facts
        .iter()
        .find(|(known, _)| known == label)
        .map(|(_, value)| value.clone())
}

fn named(ranked: &[Ranked]) -> Vec<(&str, &str)> {
    ranked
        .iter()
        .map(|one| (one.name.as_str(), one.value.as_str()))
        .collect()
}

#[test]
fn a_print_counts_on_the_local_day_it_began_whole_also_over_midnight() {
    let first_midnight = MIDNIGHT_IN_WARSAW - 6.0 * DAY;
    let bench = Bench::read(vec![
        a_print("over-midnight", MIDNIGHT_IN_WARSAW - HOUR, 5.0, 4.0),
        a_print("first-second", first_midnight, 1.0, 2.0),
        a_print("second-before", first_midnight - 1.0, 100.0, 9.0),
    ]);

    let week = bench.statistics(Span::Week);
    let filled: Vec<_> = week
        .filament
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| column.value > 0.0)
        .map(|(index, column)| (index, column.when.as_str(), column.shown.as_str()))
        .collect();

    assert_eq!(week.filament.columns.len(), 7);
    assert_eq!(
        filled,
        [(0, "Fri 18 Dec", "2.00 m"), (5, "Wed 23 Dec", "4.00 m")]
    );
    assert_eq!(figure(&week, "Prints").0, "2");
    assert_eq!(figure(&week, "Hours printed").0, "6 h 00 min");
    assert_eq!(figure(&week, "Filament").0, "6.00 m");
    assert_eq!(figure(&bench.statistics(Span::Month), "Prints").0, "3");
}

#[test]
fn the_sums_tell_what_was_used_how_it_ended_and_what_was_printed_most() {
    let bench = Bench::read(vec![
        a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 10.0),
        with(
            a_print("cube", MIDNIGHT_IN_WARSAW - DAY, 0.5, 5.0),
            &json!({"job_id": "cube-2", "status": "cancelled"}),
        ),
        with(
            a_print("vase", MIDNIGHT_IN_WARSAW - 2.0 * DAY, 3.0, 20.0),
            &json!({"status": "klippy_shutdown", "metadata": {"filament_type": "PETG"}}),
        ),
    ]);

    let sums = bench.statistics(Span::Month);

    assert!(sums.is_whole);
    assert_eq!(
        figure(&sums, "Finished"),
        ("33 %".to_owned(), "1 of 3".to_owned())
    );
    assert_eq!(
        figure(&sums, "Longest print"),
        ("3 h 00 min".to_owned(), "vase.gcode".to_owned())
    );
    assert_eq!(figure(&sums, "Average print").0, "1 h 30 min");
    assert_eq!(
        named(&sums.endings),
        [
            ("Finished", "1"),
            ("Cancelled", "1"),
            ("Klipper shut down", "1")
        ]
    );
    assert_eq!(
        named(&sums.files),
        [("parts/cube.gcode", "2 ×"), ("parts/vase.gcode", "1 ×")]
    );
    assert_eq!(
        named(&sums.materials),
        [("PETG", "20.00 m"), ("PLA", "15.00 m")]
    );
}

#[test]
fn a_weight_is_scaled_from_the_slicers_worked_out_or_left_out_and_never_invented() {
    let bench = Bench::read(vec![
        with(
            a_print("cancelled-half-way", MIDNIGHT_IN_WARSAW, 1.0, 5.0),
            &json!({"status": "cancelled"}),
        ),
        with(
            a_print("by-density", MIDNIGHT_IN_WARSAW - HOUR, 1.0, 10.0),
            &json!({"metadata": {"filament_type": "PETG"}}),
        ),
        with(
            a_print("no-metadata", MIDNIGHT_IN_WARSAW - 2.0 * HOUR, 1.0, 10.0),
            &json!({"metadata": {}}),
        ),
        with(
            a_print("used-nothing", MIDNIGHT_IN_WARSAW - 3.0 * HOUR, 0.0, 0.0),
            &json!({"metadata": {}}),
        ),
    ]);

    let weights: Vec<_> = [
        "cancelled-half-way",
        "by-density",
        "no-metadata",
        "used-nothing",
    ]
    .map(|id| bench.row(id).weight)
    .into();
    let sums = bench.statistics(Span::Week);

    assert_eq!(weights, ["15.0 g", "≈ 30.5 g", "–", "0.0 g"]);
    assert_eq!(
        figure(&sums, "Weight"),
        ("45.5 g".to_owned(), "Of 3 of 4 prints".to_owned())
    );
    assert_eq!(sums.notes.len(), 3);
    assert!(sums.notes[1].starts_with("The weight of 1 print is worked out"));
    assert!(sums.notes[2].starts_with("The weight of 1 print is left out"));
    assert_eq!(
        named(&sums.materials),
        [
            ("Not told by the slicer", "10.00 m"),
            ("PETG", "10.00 m"),
            ("PLA", "5.00 m")
        ]
    );
}

#[test]
fn a_print_under_way_is_listed_but_not_counted_and_is_there_by_itself_once_it_ended() {
    let mut bench = Bench::read(vec![a_print("old", MIDNIGHT_IN_WARSAW - DAY, 1.0, 1.0)]);

    bench.newest_first.insert(0, under_way("new"));
    bench.hear_of("added", &under_way("new"));

    let row = bench.row("new");
    let during = bench.statistics(Span::Week);

    assert_eq!(bench.ids(), ["new", "old"]);
    assert_eq!((row.outcome, row.length.as_str()), ("Printing now", "–"));
    assert_eq!(bench.about("new").again, None);
    assert_eq!(bench.about("new").deletion, None);
    assert_eq!(figure(&during, "Prints").0, "1");
    assert!(during.notes.last().unwrap().contains("under way"));

    let ended = a_print("new", MIDNIGHT_IN_WARSAW + 11.0 * HOUR, 0.75, 3.0);

    bench.newest_first[0] = ended.clone();
    bench.hear_of("finished", &ended);

    assert_eq!(bench.ids(), ["new", "old"]);
    assert_eq!(bench.row("new").outcome, "Finished");
    assert_eq!(bench.row("new").when, "Today 11:00");
    assert_eq!(figure(&bench.statistics(Span::Week), "Prints").0, "2");
}

#[test]
fn a_deleted_print_leaves_the_list_and_the_sums_but_not_the_totals_of_all_time() {
    let mut bench = Bench::read(vec![
        a_print("two", MIDNIGHT_IN_WARSAW, 1.0, 2.0),
        a_print("one", MIDNIGHT_IN_WARSAW - DAY, 1.0, 1.0),
    ]);

    let deletion = bench.about("two").deletion.unwrap();

    let Offer::Ask(question) = bench.session.offer(&deletion) else {
        panic!("a deletion is asked about");
    };

    assert!(question.title.contains("two.gcode"), "{question:?}");

    let ticket = bench
        .session
        .press(NOW, &deletion, Some(&question))
        .unwrap();

    bench.converse();

    let sums = bench.statistics(Span::All);
    let all_time: Vec<_> = sums
        .all_time
        .iter()
        .map(|figure| figure.value.as_str())
        .collect();

    assert!(matches!(ticket.outcome(), Some(Ok(_))));
    assert_eq!(bench.ids(), ["one"]);
    assert_eq!(bench.session.prints().print("two"), LookedUp::Missing);
    assert_eq!(figure(&sums, "Prints").0, "1");
    assert_eq!(all_time, ["12", "111 h", "139 h", "1.23 km", "22 h 13 min"]);
}

#[test]
fn a_print_is_found_by_its_words_its_outcome_and_its_time() {
    let bench = Bench::read(vec![
        a_print("Bracket", MIDNIGHT_IN_WARSAW, 1.0, 5.0),
        with(
            a_print(
                "bracket-left",
                MIDNIGHT_IN_WARSAW - 6.0 * DAY - 1.0,
                4.0,
                1.0,
            ),
            &json!({"status": "cancelled"}),
        ),
        with(
            a_print("vase", MIDNIGHT_IN_WARSAW - 40.0 * DAY, 2.0, 9.0),
            &json!({"status": "error", "metadata": {"filament_type": "PETG", "slicer": "OrcaSlicer"}}),
        ),
    ]);
    let anything = PrintSearch::default;
    let written = |text: &str| PrintSearch {
        text: text.to_owned(),
        ..anything()
    };
    let ended = |ending| PrintSearch {
        ending: Some(ending),
        ..anything()
    };
    let within = |span| PrintSearch { span, ..anything() };
    let by = |order| PrintSearch {
        order,
        ..anything()
    };

    let searches = [
        (written("  BRACK parts "), vec!["Bracket", "bracket-left"]),
        (written("orca petg"), vec!["vase"]),
        (written("orca pla"), vec![]),
        (ended(Ending::Finished), vec!["Bracket"]),
        (ended(Ending::Cancelled), vec!["bracket-left"]),
        (ended(Ending::Failed), vec!["vase"]),
        (within(Span::Week), vec!["Bracket"]),
        (within(Span::Month), vec!["Bracket", "bracket-left"]),
        (
            by(PrintOrder::Oldest),
            vec!["vase", "bracket-left", "Bracket"],
        ),
        (
            by(PrintOrder::Longest),
            vec!["bracket-left", "vase", "Bracket"],
        ),
        (
            by(PrintOrder::MostFilament),
            vec!["vase", "Bracket", "bracket-left"],
        ),
        (
            by(PrintOrder::Name),
            vec!["bracket-left", "Bracket", "vase"],
        ),
    ];

    for (search, ids) in searches {
        assert_eq!(bench.found(&search), ids, "{search:?}");
    }

    let words = |search: PrintSearch| search.find(bench.session.prints(), NOW, in_warsaw).words;

    assert_eq!(words(anything()), "3 prints");
    assert_eq!(words(written("vase")), "1 of 3 prints");
}

#[test]
fn thousands_of_prints_are_read_in_pages_and_only_as_far_as_they_are_wanted() {
    let mut bench = Bench::live(many(2_500));
    let newest = PrintSearch::default();
    let today = Day::of(NOW, in_warsaw);

    assert_eq!(bench.pages_asked_for(), 0);

    bench.reach(newest.reach(50, today));

    assert_eq!(bench.pages_asked_for(), 1);
    assert_eq!(
        newest.find(bench.session.prints(), NOW, in_warsaw).words,
        "The newest 100 prints"
    );

    bench.reach(newest.reach(150, today));

    assert_eq!(bench.pages_asked_for(), 2);
    assert_eq!(bench.ids().len(), 200);

    bench.reach(Span::Week.reach(today));

    let week = bench.statistics(Span::Week);

    assert!(week.is_whole);
    assert!(bench.pages_asked_for() < 5);
    assert_eq!(figure(&week, "Prints").0, "144");
    assert!(!bench.statistics(Span::All).is_whole);

    bench.reach(Reach::everything());

    assert!(bench.session.prints().is_whole());
    assert_eq!(bench.ids().len(), 2_500);
    assert_eq!(figure(&bench.statistics(Span::All), "Prints").0, "2500");
}

#[test]
fn prints_deleted_and_added_by_others_while_reading_leave_no_hole_and_no_double() {
    let mut bench = Bench::live(many(350));

    bench.session.read_prints(Reach::everything());

    while bench.pages_asked_for() < 2 {
        bench.answer_one();
    }

    bench.newest_first.drain(3..60);
    bench
        .newest_first
        .insert(0, a_print("new", MIDNIGHT_IN_WARSAW, 1.0, 1.0));
    bench.hear_of("finished", &a_print("new", MIDNIGHT_IN_WARSAW, 1.0, 1.0));

    let there: Vec<_> = bench
        .newest_first
        .iter()
        .map(|job| job["job_id"].as_str().unwrap().to_owned())
        .collect();

    assert_eq!(bench.ids(), there);
    assert!(bench.session.prints().is_whole());
}

#[test]
fn after_a_reconnect_the_list_stays_until_it_is_read_again() {
    let mut bench = Bench::read(many(150));

    bench.session.closed();

    assert_eq!(bench.ids().len(), 150);

    bench.newest_first.remove(0);
    bench
        .newest_first
        .insert(0, a_print("new", MIDNIGHT_IN_WARSAW, 1.0, 1.0));
    bench.connect();

    assert_eq!(bench.ids().len(), 150);
    assert_eq!(bench.ids()[0], "new");
}

#[test]
fn a_print_far_back_is_looked_up_on_its_own() {
    let mut bench = Bench::live(many(1_000));

    bench.session.look_up_print("000001");

    assert_eq!(bench.session.prints().print("000001"), LookedUp::Reading);

    bench.converse();

    assert_eq!(bench.about("000001").name, "000001.gcode");
    assert_eq!(bench.pages_asked_for(), 0);

    bench.session.look_up_print("nobody");
    bench.converse();

    assert_eq!(bench.session.prints().print("nobody"), LookedUp::Missing);
}

#[test]
fn printing_again_is_asked_about_and_not_offered_once_the_file_is_gone() {
    let mut bench = Bench::read(vec![a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 1.0)]);

    let again = bench.about("cube").again.unwrap();

    assert_eq!(
        bench.about("cube").viewing,
        FilePath::of_a_gcode("parts/cube.gcode")
    );

    assert_eq!(
        again,
        Action::Start {
            file: "parts/cube.gcode".to_owned()
        }
    );
    assert!(matches!(bench.session.offer(&again), Offer::Ask(_)));

    bench.notify(
        "notify_filelist_changed",
        &json!({"action": "delete_dir", "item": {
            "path": "parts",
            "root": "gcodes",
            "size": 0,
            "modified": 0.0,
            "permissions": ""
        }}),
    );

    let about = bench.about("cube");

    assert_eq!((about.again, about.viewing), (None, None));
    assert_eq!(
        about.not_again,
        Some("The file is gone or was changed since")
    );
}

#[test]
fn a_prints_own_page_tells_everything_known_of_it() {
    let job = with(
        a_print("cube", MIDNIGHT_IN_WARSAW, 1.0, 5.0),
        &json!({
            "user": "ada",
            "metadata": {
                "estimated_time": 3000.0,
                "filament_total": 5_000.0,
                "filament_weight_total": 15.0,
                "filament_type": "PLA",
                "slicer": "OrcaSlicer",
                "slicer_version": "2.3.0",
                "layer_height": 0.2,
                "layer_count": 120,
                "first_layer_extr_temp": 220.0,
                "size": 2_000_000
            },
            "auxiliary_data": [{
                "provider": "sensor meter",
                "name": "energy",
                "value": 0.52,
                "description": "Energy",
                "units": "kWh"
            }]
        }),
    );
    let bench = Bench::read(vec![job]);

    let about = bench.about("cube");
    let told = |section, label| fact(&about, section, label).unwrap();

    assert_eq!((about.headline, about.tone), ("Finished", Tone::Good));
    assert_eq!(told("Time", "Began"), "Today 00:00");
    assert_eq!(told("Time", "Heating and pauses"), "10 min 00 s");
    assert_eq!(told("Time", "Against the estimate"), "20 % longer");
    assert_eq!(told("Time", "Started by"), "ada");
    assert_eq!(told("Filament", "Weight"), "15.0 g");
    assert_eq!(told("Settings", "Layers"), "120");
    assert_eq!(told("Settings", "Nozzle, first layer"), "220 °C");
    assert_eq!(told("File", "Slicer"), "OrcaSlicer 2.3.0");
    assert_eq!(told("Measured during the print", "Energy"), "0.52 kWh");
}

#[test]
fn a_print_of_which_nothing_was_told_still_has_its_page() {
    let bare = with(
        a_print("bare", MIDNIGHT_IN_WARSAW, 1.0, 5.0),
        &json!({"metadata": {}, "exists": false, "end_time": null, "status": "interrupted"}),
    );
    let bench = Bench::read(vec![bare]);

    let about = bench.about("bare");
    let titles: Vec<_> = about.sections.iter().map(|section| section.title).collect();

    assert_eq!(titles, ["Time", "Filament", "File"]);
    assert_eq!(fact(&about, "Time", "Ended").unwrap(), "Nobody saw it");
    assert_eq!(about.picture, None);
}

#[test]
fn an_empty_page_says_what_would_fill_it() {
    let blank = |bench: &Bench, search: &PrintSearch| {
        HistoryBlank::of(&bench.session, search, bench.found(search).len())
    };
    let anything = PrintSearch::default();
    let vases = PrintSearch {
        text: "vase".to_owned(),
        ..PrintSearch::default()
    };

    let mut without = Bench::new(Vec::new());

    without.components.clear();
    without.connect();
    without.reach(Reach::newest(50));

    assert_eq!(blank(&without, &anything).unwrap().title, "No history here");
    assert_eq!(without.pages_asked_for(), 0);

    let mut empty = Bench::live(Vec::new());

    assert_eq!(
        blank(&empty, &anything).unwrap().title,
        "Reading the history"
    );

    empty.reach(Reach::newest(50));

    assert_eq!(
        blank(&empty, &anything).unwrap().title,
        "Nothing printed yet"
    );

    let some = Bench::read(many(3));

    assert_eq!(blank(&some, &anything), None);
    assert_eq!(blank(&some, &vases).unwrap().title, "No print like that");

    let mut broken = Bench::live(many(3));

    broken.refusal = Some("Database is locked");
    broken.reach(Reach::newest(50));

    let told = blank(&broken, &anything).unwrap();

    assert_eq!(told.words, "Database is locked");
    assert!(told.can_try_again);

    broken.refusal = None;
    broken.session.read_prints_again();
    broken.converse();

    assert_eq!(blank(&broken, &anything), None);
}

#[test]
fn a_chart_groups_its_days_by_how_far_back_it_goes() {
    let bench = |days_ago: f64| {
        Bench::read(vec![
            a_print("new", MIDNIGHT_IN_WARSAW, 1.0, 1.0),
            a_print("old", MIDNIGHT_IN_WARSAW - days_ago * DAY, 1.0, 1.0),
        ])
    };
    let of_all = |days_ago| {
        let hours = bench(days_ago).statistics(Span::All).hours;

        assert_eq!(
            hours.columns.iter().map(|column| column.value).sum::<f64>(),
            2.0,
            "{days_ago}"
        );

        (hours.grain, hours.columns.len())
    };

    assert_eq!(of_all(3.0), ("day", 4));
    assert_eq!(of_all(60.0), ("week", 10));
    assert_eq!(of_all(400.0), ("month", 14));
    assert_eq!(of_all(3_650.0), ("year", 11));
    assert_eq!(bench(3.0).statistics(Span::Year).hours.columns.len(), 12);
}
