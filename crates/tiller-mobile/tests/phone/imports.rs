use std::{
    collections::HashMap,
    future,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
};

use axum::{
    Json, Router,
    extract::Query,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};
use tiller_mobile::{PrinterArea, PrinterConnection, PrinterPrintImport};
use tokio::{net::TcpListener, runtime::Runtime};

use crate::{
    away::HomeGate,
    bench::{Bench, Kind, Outside, PATIENCE, Phone, Telling},
    transfers::StockMoonraker,
};

const KEY: &str = "a-secret-key-of-theirs";
const NO_ADDRESS: &str = "Enter the address of the Moonraker.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Manner {
    WantsTheKey,
    Silent,
}

struct Moonraker {
    address: SocketAddr,
    asked: Receiver<()>,
    keys_seen: Arc<AtomicUsize>,
    _runtime: Runtime,
}

impl Moonraker {
    fn start(manner: Manner) -> Self {
        let runtime = Runtime::new().unwrap();
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap();
        let (heard, asked) = channel();
        let keys_seen = Arc::new(AtomicUsize::new(0));

        let answering = router(manner, heard, Arc::clone(&keys_seen));

        runtime.spawn(async move { axum::serve(listener, answering).await });

        Self {
            address,
            asked,
            keys_seen,
            _runtime: runtime,
        }
    }
}

fn of_moonraker(name: &str, start: f64) -> Value {
    json!({
        "job_id": "000001",
        "filename": name,
        "status": "completed",
        "start_time": start,
        "end_time": start + 50.0,
        "print_duration": 45.0,
        "total_duration": 50.0,
        "filament_used": 40.0,
        "metadata": {}
    })
}

fn let_in(manner: Manner, headers: &HeaderMap, keys_seen: &AtomicUsize) -> bool {
    let has_the_key = headers.get("x-api-key").is_some_and(|sent| sent == KEY);

    if has_the_key {
        keys_seen.fetch_add(1, Ordering::SeqCst);
    }

    manner != Manner::WantsTheKey || has_the_key
}

fn router(manner: Manner, heard: Sender<()>, keys_seen: Arc<AtomicUsize>) -> Router {
    let prints = vec![
        of_moonraker("older.gcode", 50.0),
        of_moonraker("newer.gcode", 9000.0),
    ];
    let count = prints.len();

    let info = move |headers: HeaderMap| async move {
        let _the_test_may_not_care = heard.send(());

        if manner == Manner::Silent {
            future::pending::<()>().await;
        }

        answer_if_let_in(
            let_in(manner, &headers, &keys_seen),
            json!({"result": {"moonraker_version": "v0.9.3", "components": ["history"]}}),
        )
    };
    let totals = json!({"result": {
        "job_totals": {
            "total_jobs": count,
            "total_time": 100.0,
            "total_print_time": 90.0,
            "total_filament_used": 80.0,
            "longest_job": 50.0,
            "longest_print": 45.0
        },
        "auxiliary_totals": []
    }});

    Router::new()
        .route("/server/info", get(info))
        .route(
            "/server/history/totals",
            get(move || async move { Json(totals) }),
        )
        .route(
            "/server/history/list",
            get(
                move |Query(page): Query<HashMap<String, String>>| async move {
                    let number = |name: &str| page.get(name).and_then(|value| value.parse().ok());
                    let jobs = prints
                        .into_iter()
                        .skip(number("start").unwrap_or_default())
                        .take(number("limit").unwrap_or(count))
                        .collect::<Vec<_>>();

                    Json(json!({"result": {"count": count, "jobs": jobs}}))
                },
            ),
        )
}

fn answer_if_let_in(is_let_in: bool, answer: Value) -> Response {
    if is_let_in {
        Json(answer).into_response()
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

fn a_bench_with_a_way_out() -> Bench {
    Bench::of(Kind {
        way_out: Outside::Reachable,
        ..Kind::default()
    })
}

fn a_phone_at(address: String, name: &str) -> Phone {
    let (tell, heard) = channel();
    let printer = PrinterConnection::new(
        name.to_owned(),
        address,
        None,
        None,
        None,
        None,
        Box::new(Telling::new(tell)),
    )
    .unwrap();

    printer.connect().unwrap();

    let phone = Phone { printer, heard };

    phone.hears("a printer that is ready", |printer| {
        printer.standing().headline == "Ready"
    });
    phone
}

fn open_the_history(phone: &Phone) -> Arc<PrinterPrintImport> {
    phone.printer.read_history(20);
    phone.hears("the empty history", |printer| {
        printer.history(0, 10).import_label.is_some() && printer.history(0, 10).blank.is_some()
    });

    phone.printer.new_print_import()
}

fn send_and_wait(phone: &Phone, import: &PrinterPrintImport) {
    while phone.heard.try_recv().is_ok() {}

    import.send();

    loop {
        let areas = phone.heard.recv_timeout(PATIENCE).unwrap();

        if areas.contains(&PrinterArea::History) && !import.shown().is_waiting {
            break;
        }
    }
}

#[test]
fn prints_of_a_moonraker_are_brought_over_and_listed() {
    let bench = a_bench_with_a_way_out();
    let phone = Phone::connected(&bench);
    let theirs = Moonraker::start(Manner::WantsTheKey);
    let import = open_the_history(&phone);

    assert_eq!(
        phone.printer.history(0, 10).import_label.as_deref(),
        Some("Import prints")
    );

    import.type_address(theirs.address.to_string());
    import.type_api_key(KEY.to_owned());

    assert!(!format!("{:?}", import.shown()).contains(KEY));
    assert!(!format!("{:?}", phone.printer.history(0, 10)).contains(KEY));

    import.send();

    phone.sees_in_time(&bench, "what came", |_| {
        let shown = import.shown();

        assert_eq!(shown.problem, None);
        shown.came.is_some()
    });

    let came = import.shown().came.unwrap();

    assert_eq!(
        came,
        [format!("2 prints came from http://{}.", theirs.address)]
    );
    assert!(theirs.keys_seen.load(Ordering::SeqCst) > 0);
    assert_eq!(import.api_key(), "");
    assert!(!format!("{:?}", import.shown()).contains(KEY));

    import.send();

    phone.sees_in_time(&bench, "the imported prints", |printer| {
        printer.history(0, 10).rows.len() == 2
    });

    let names: Vec<String> = phone
        .printer
        .history(0, 10)
        .rows
        .into_iter()
        .map(|row| row.name)
        .collect();

    assert_eq!(names, ["newer.gcode", "older.gcode"]);
    assert_eq!(theirs.asked.try_iter().count(), 1);
}

#[test]
fn an_import_without_an_address_and_one_that_is_refused_are_told_in_words() {
    let bench = a_bench_with_a_way_out();
    let phone = Phone::connected(&bench);
    let theirs = Moonraker::start(Manner::WantsTheKey);
    let import = open_the_history(&phone);

    import.send();

    assert_eq!(import.shown().problem.as_deref(), Some(NO_ADDRESS));

    import.type_address("127.0.0.1:1".to_owned());

    assert_eq!(import.shown().problem, None);

    send_and_wait(&phone, &import);

    let problem = import.shown().problem.unwrap();

    assert!(problem.contains("did not answer"), "{problem}");

    import.type_address(theirs.address.to_string());
    import.type_api_key("not-their-key".to_owned());
    send_and_wait(&phone, &import);

    let problem = import.shown().problem.unwrap();

    assert!(problem.ends_with('.'), "{problem}");
    assert_eq!(import.shown().came, None);
    assert_eq!(import.api_key(), "not-their-key");
}

#[test]
fn a_link_lost_during_an_import_is_told_and_nothing_is_sent_again() {
    let bench = a_bench_with_a_way_out();
    let mut gate = HomeGate::open_to(bench.address());

    let phone = a_phone_at(gate.address(), "Shed");
    let theirs = Moonraker::start(Manner::Silent);
    let import = open_the_history(&phone);

    import.type_address(theirs.address.to_string());
    import.send();
    theirs.asked.recv_timeout(PATIENCE).unwrap();

    assert!(import.shown().is_waiting);

    import.send();
    import.type_address("elsewhere".to_owned());

    assert!(import.shown().is_waiting);
    assert_eq!(import.address(), "elsewhere");

    gate.go_away();

    phone.until_told(|| !import.shown().is_waiting);

    let problem = import.shown().problem.unwrap();

    assert!(problem.contains("connection"), "{problem}");

    import.send();

    let problem = import.shown().problem.unwrap();

    assert!(problem.contains("onnect"), "{problem}");

    gate.come_back();
    phone.printer.check_now();
    phone.hears("the printer back", |printer| {
        printer.standing().headline == "Ready"
    });

    assert!(theirs.asked.try_recv().is_err());
}

#[test]
fn an_import_is_not_offered_by_a_stock_moonraker() {
    let stock = StockMoonraker::start();
    let phone = a_phone_at(stock.address.to_string(), "Stock");

    phone.printer.read_history(20);

    assert_eq!(phone.printer.history(0, 10).import_label, None);
}
