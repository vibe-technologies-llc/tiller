use std::{fs, os::unix::fs::MetadataExt as _, path::Path};

use axum::{Json, Router, extract::Query, routing::get};
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::Config;
use tiller_server::{Limits, Order, import};
use tokio::net::TcpListener;

use crate::files::{
    history::{ask, metadata},
    printer::Printer,
};

const FILE: &str = "parts/hook.gcode";
const OF_ANOTHER_VERSION: &str = "parts/changed since.gcode";
const NEVER_PRINTED: &str = "parts/new.gcode";
const GCODE: &str = "G28\nG1 X10 E1\n";
const LATEST_START: f64 = 1_700_000_500.25;

#[derive(Deserialize)]
struct Page {
    start: usize,
}

#[allow(clippy::cast_precision_loss)]
fn modified(path: &Path) -> f64 {
    let about = fs::metadata(path).unwrap();

    about.mtime() as f64 + about.mtime_nsec() as f64 / 1e9
}

fn job(id: u32, file: &str, start: f64, status: &str, modified: f64) -> Value {
    json!({
        "job_id": format!("{id:06X}"),
        "exists": true,
        "start_time": start,
        "end_time": start + 60.0,
        "filament_used": 7.5,
        "filename": file,
        "metadata": {"size": GCODE.len(), "modified": modified},
        "print_duration": 50.0,
        "status": status,
        "total_duration": 60.0,
        "user": "No User",
        "auxiliary_data": []
    })
}

fn moonraker(jobs: Vec<Value>) -> Router {
    let answer = |result: Value| get(async move || Json(json!({"result": result})));
    let page = async move |Query(Page { start }): Query<Page>| {
        let page = jobs.get(start..).unwrap_or_default();

        Json(json!({"result": {"count": jobs.len(), "jobs": page}}))
    };

    Router::new()
        .route(
            "/server/info",
            answer(json!({"moonraker_version": "v0.9.3-0", "components": ["history"]})),
        )
        .route("/server/history/list", get(page))
        .route(
            "/server/history/totals",
            answer(json!({
                "job_totals": {
                    "total_jobs": 3,
                    "total_time": 180.0,
                    "total_print_time": 150.0,
                    "total_filament_used": 22.5,
                    "longest_job": 60.0,
                    "longest_print": 50.0
                },
                "auxiliary_totals": []
            })),
        )
        .route(
            "/server/database/list",
            answer(json!({"namespaces": [], "backups": []})),
        )
        .route("/server/webcams/list", answer(json!({"webcams": []})))
        .route("/access/users/list", answer(json!({"users": []})))
}

async fn bring_prints_into(home: &TempDir) {
    let data = home.path().join("data");
    let made = modified(&data.join("gcodes").join(FILE));

    let jobs = vec![
        job(1, FILE, 1_700_000_000.0, "completed", made),
        job(2, FILE, LATEST_START, "cancelled", made),
        job(3, OF_ANOTHER_VERSION, 1_700_000_900.0, "completed", 1.5),
    ];

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let serving =
        tokio::spawn(async move { axum::serve(listener, moonraker(jobs)).await.unwrap() });

    let mut config = Config::default();

    config.files.data = Some(data);

    let order = Order {
        from: Some(address.to_string()),
        ..Order::default()
    };

    import(order, &config.into()).await.unwrap();
    serving.abort();
}

async fn assert_that_only_the_brought_print_is_shown(home: TempDir) {
    let printer = Printer::start_in(home, Limits::default()).await;

    let shown = metadata(&printer, FILE).await;
    let folder = ask(
        &printer,
        "GET /server/files/directory?path=gcodes/parts&extended=true",
    )
    .await;
    let uid = shown["job_id"].as_str().unwrap();
    let job = ask(&printer, &format!("GET /server/history/job?uid={uid}")).await;

    assert_eq!(shown["print_start_time"], LATEST_START);
    assert_eq!(job["job"]["status"], "cancelled");
    assert_eq!(job["job"]["filename"], FILE);
    assert_eq!(job["job"]["exists"], true);

    let files = folder["files"].as_array().unwrap();

    assert_eq!(files.len(), 3);

    for file in files {
        let is_the_printed_one = FILE.ends_with(file["filename"].as_str().unwrap());
        let expected = if is_the_printed_one {
            &shown["job_id"]
        } else {
            &Value::Null
        };

        assert_eq!(&file["job_id"], expected, "{file}");
    }
}

const FILES: [(&str, &str); 3] = [
    ("gcodes/parts/hook.gcode", GCODE),
    ("gcodes/parts/changed since.gcode", GCODE),
    ("gcodes/parts/new.gcode", GCODE),
];

#[tokio::test]
async fn a_file_read_after_its_prints_were_brought_shows_the_last_of_them() {
    let home = tempfile::tempdir().unwrap();

    for (path, gcode) in FILES {
        let path = home.path().join("data").join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, gcode).unwrap();
    }

    bring_prints_into(&home).await;
    assert_that_only_the_brought_print_is_shown(home).await;
}

#[tokio::test]
async fn a_file_read_before_its_prints_were_brought_shows_the_last_of_them_too() {
    let printer = Printer::start_over(&FILES).await;

    assert_eq!(metadata(&printer, FILE).await["job_id"], Value::Null);
    assert_eq!(
        metadata(&printer, NEVER_PRINTED).await["job_id"],
        Value::Null
    );

    let home = printer.stopped().await;

    bring_prints_into(&home).await;
    assert_that_only_the_brought_print_is_shown(home).await;
}
