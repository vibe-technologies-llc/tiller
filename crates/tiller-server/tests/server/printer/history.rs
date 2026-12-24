use serde_json::{Map, Value, json};
use tiller_store::{Ending, Job, JobEnd, Store};

use crate::printer::bench::{Bench, Client};

const LIST: &str = "server.history.list";
const TOTALS: &str = "server.history.totals";
const GET: &str = "server.history.get_job";
const DELETE: &str = "server.history.delete_job";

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
