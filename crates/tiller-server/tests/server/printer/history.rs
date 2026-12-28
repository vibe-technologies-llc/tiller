use axum::{Json, Router, extract::Query, routing::get};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_server::{Limits, WayOut};
use tiller_sim::Arrival;
use tiller_store::{Bounds, Ending, Job, JobEnd, Store};
use tokio::net::TcpListener;

use crate::printer::bench::{Bench, Client, no_computer};

const LIST: &str = "server.history.list";
const TOTALS: &str = "server.history.totals";
const GET: &str = "server.history.get_job";
const DELETE: &str = "server.history.delete_job";
const IMPORT: &str = "tiller.history.import";

fn printed(start: f64) -> Job {
    Job {
        file: "test/history_test.gcode".to_owned(),
        user: None,
        start,
        start_by_klippers_clock: 0.0,
        total_duration: 18.5,
        print_duration: 16.25,
        filament_used: 7.75,
        end: Some(JobEnd {
            how: Ending::Completed,
            at: Some(start + 18.5),
        }),
        metadata: Map::from_iter([("slicer".to_owned(), json!("Cura"))]),
        spools: None,
        measured: Vec::new(),
    }
}

fn sixty_jobs(store: &Store) {
    for number in 1..=60 {
        store
            .keep_job(None, &printed(f64::from(number) * 100.0))
            .unwrap();
    }
}

async fn ids(client: &mut Client, asked: Value) -> Vec<String> {
    let list = client.ask(LIST, asked).await.unwrap();
    let jobs = list["jobs"].as_array().unwrap();

    assert_eq!(list["count"], jobs.len());

    jobs.iter()
        .map(|job| job["job_id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_job_looks_as_documented_over_both_transports() {
    let bench = Bench::start_with_store(sixty_jobs).await;
    let mut client = bench.connect().await;

    let documented = json!({
        "job": {
            "job_id": "00003C",
            "exists": false,
            "end_time": 6018.5,
            "filament_used": 7.75,
            "filename": "test/history_test.gcode",
            "metadata": {"slicer": "Cura"},
            "print_duration": 16.25,
            "status": "completed",
            "start_time": 6000.0,
            "total_duration": 18.5,
            "user": "No User",
            "auxiliary_data": []
        }
    });

    let over_http = bench.get("/server/history/job?uid=00003C").await;

    assert_eq!(
        client.ask(GET, json!({"uid": "00003c"})).await,
        Ok(documented.clone())
    );
    assert_eq!(over_http, (200, json!({"result": documented})));
}

#[tokio::test]
async fn the_list_is_cut_and_ordered_as_asked() {
    let bench = Bench::start_with_store(sixty_jobs).await;
    let mut client = bench.connect().await;

    let newest = ids(&mut client, json!({})).await;

    assert_eq!(newest.len(), 50);
    assert_eq!(
        (newest[0].as_str(), newest[49].as_str()),
        ("00003C", "00000B")
    );
    assert_eq!(
        ids(&mut client, json!({"limit": 2, "start": 1, "order": "ASC"})).await,
        ["000002", "000003"]
    );
    assert_eq!(ids(&mut client, json!({"limit": 0})).await.len(), 60);
    assert_eq!(
        ids(
            &mut client,
            json!({"since": 200.0, "before": 500.0, "order": "asc"})
        )
        .await,
        ["000003", "000004"]
    );

    let (_, over_http) = bench
        .get("/server/history/list?limit=1&start=1&since=-1&before=-1&order=desc")
        .await;

    assert_eq!(over_http["result"]["count"], 1);
    assert_eq!(over_http["result"]["jobs"][0]["job_id"], "00003B");
    assert_eq!(
        client.ask(LIST, json!({"order": "sideways"})).await,
        Err((400, "Invalid `order` value: SIDEWAYS".to_owned()))
    );
}

#[tokio::test]
async fn deleting_jobs_leaves_the_totals_until_they_are_reset() {
    let bench = Bench::start_with_store(sixty_jobs).await;
    let mut client = bench.connect().await;

    let totals = json!({
        "total_jobs": 60,
        "total_time": 1110.0,
        "total_print_time": 975.0,
        "total_filament_used": 465.0,
        "longest_job": 18.5,
        "longest_print": 16.25
    });
    let missing = |uid: &str| Err((-32601, format!("Invalid job uid: {uid}")));

    assert_eq!(
        client.ask(DELETE, json!({"uid": "000002"})).await,
        Ok(json!({"deleted_jobs": ["000002"]}))
    );
    assert_eq!(
        client.ask(DELETE, json!({"uid": "000002"})).await,
        missing("000002")
    );
    assert_eq!(
        client.ask(GET, json!({"uid": "000002"})).await,
        missing("000002")
    );
    assert_eq!(
        client.ask(GET, json!({"uid": "hook"})).await,
        missing("hook")
    );
    assert_eq!(
        client.ask(DELETE, json!({})).await,
        Err((400, "No data for argument: uid".to_owned()))
    );

    let (code, all) = bench.delete("/server/history/job?all=true").await;

    assert_eq!(code, 200);
    assert_eq!(all["result"]["deleted_jobs"].as_array().unwrap().len(), 59);
    assert_eq!(ids(&mut client, json!({})).await, Vec::<String>::new());
    assert_eq!(
        client.ask(TOTALS, json!({})).await,
        Ok(json!({"job_totals": totals, "auxiliary_totals": []}))
    );

    bench.reaches(tiller_protocol::KlippyState::Ready).await;

    let (code, last) = bench.post("/server/history/reset_totals", &json!({})).await;

    assert_eq!(code, 200);
    assert_eq!(
        last["result"],
        json!({"last_totals": totals, "last_auxiliary_totals": []})
    );
    assert_eq!(
        client.ask(TOTALS, json!({})).await.unwrap()["job_totals"]["total_jobs"],
        0
    );
}

#[derive(Deserialize)]
struct Page {
    start: usize,
    limit: usize,
}

async fn with_a_way_out(fill: impl FnOnce(&Store)) -> Bench {
    let folder = tempfile::tempdir().unwrap();

    fill(&Store::open(&folder.path().join("data"), Bounds::default()).unwrap());

    let bench = Bench::start_in(
        folder,
        no_computer().with_way_out(WayOut::Internet),
        |_| {},
        Arrival::Ready,
        Limits::default(),
    )
    .await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

async fn a_moonraker(prints: Vec<Value>, components: Value) -> String {
    let count = prints.len();
    let info = json!({"result": {"moonraker_version": "v0.9.3", "components": components}});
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

    let answering = Router::new()
        .route("/server/info", get(move || async move { Json(info) }))
        .route(
            "/server/history/totals",
            get(move || async move { Json(totals) }),
        )
        .route(
            "/server/history/list",
            get(move |Query(page): Query<Page>| async move {
                let jobs = prints
                    .into_iter()
                    .skip(page.start)
                    .take(page.limit)
                    .collect::<Vec<_>>();

                Json(json!({"result": {"count": count, "jobs": jobs}}))
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move { axum::serve(listener, answering).await });
    address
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

#[tokio::test]
async fn prints_of_a_moonraker_come_in_once_and_have_every_client_read_again() {
    let bench = with_a_way_out(sixty_jobs).await;
    let theirs = vec![
        of_moonraker("older.gcode", 50.0),
        of_moonraker("newer.gcode", 9000.0),
    ];
    let address = a_moonraker(theirs, json!(["history"])).await;

    let mut asking = bench.connect().await;
    let mut other = bench.connect().await;

    other.ask("server.info", json!({})).await.unwrap();

    let imported = asking.ask(IMPORT, json!({"from": address})).await.unwrap();

    assert_eq!(
        imported,
        json!({
            "moonraker": format!("http://{address}"),
            "new": 2,
            "already_there": 0,
            "recorded_by_both": 0,
            "not_here_any_more": 0,
            "not_over_yet": 0,
            "left_out": []
        })
    );
    assert_eq!(asking.next_frame().await, None);
    assert_eq!(other.next_frame().await, None);

    let mut again = bench.connect().await;

    let list = again
        .ask(LIST, json!({"limit": 100, "order": "asc"}))
        .await
        .unwrap();
    let jobs = list["jobs"].as_array().unwrap();

    assert_eq!(jobs.len(), 62);
    assert_eq!(jobs[0]["filename"], "older.gcode");
    assert_eq!(jobs[61]["filename"], "newer.gcode");

    let imported = again.ask(IMPORT, json!({"from": address})).await.unwrap();

    assert_eq!(imported["new"], 0);
    assert_eq!(imported["already_there"], 2);
    assert!(again.ask(TOTALS, json!({})).await.is_ok());
}

#[tokio::test]
async fn prints_are_imported_neither_from_a_tillerd_nor_from_what_does_not_answer() {
    let bench = with_a_way_out(sixty_jobs).await;
    let ours = bench.address.to_string();

    let mut client = bench.connect().await;

    for (from, why) in [
        (ours.as_str(), "is a tillerd, not a Moonraker"),
        ("127.0.0.1:1", "did not answer"),
        ("", "not the address of a Moonraker"),
    ] {
        let (_, words) = client.ask(IMPORT, json!({"from": from})).await.unwrap_err();

        assert!(words.contains(why), "{from}: {words}");
    }

    assert_eq!(ids(&mut client, json!({"limit": 100})).await.len(), 60);
}

#[tokio::test]
async fn prints_are_not_imported_while_one_is_on() {
    let bench = with_a_way_out(|_| {}).await;
    let address = a_moonraker(Vec::new(), json!(["history"])).await;

    bench.write_long_print("long.gcode");

    let mut client = bench.connect().await;

    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.sees_job(JobState::Printing).await;

    assert!(client.ask(IMPORT, json!({"from": address})).await.is_err());
}
