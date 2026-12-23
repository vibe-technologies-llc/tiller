use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::history::{
        AllTotals, DeletedJobs, FoundJob, HistoryJob, JobList, JobStatus, JobTotals, LastTotals,
    },
};

fn survives<T: DeserializeOwned + Serialize>(documented: &Value) {
    let read: T = serde_json::from_value(documented.clone()).unwrap();

    assert_eq!(serde_json::to_value(read).unwrap(), *documented);
}

fn documented_job() -> Value {
    json!({
        "job_id": "000001",
        "exists": true,
        "end_time": 1_615_764_265.649_380_7,
        "filament_used": 7.83,
        "filename": "test/history_test.gcode",
        "metadata": {
            "size": 538_254,
            "modified": 1_646_770_808,
            "slicer": "PrusaSlicer",
            "thumbnails": [{
                "width": 32,
                "height": 24,
                "size": 1829,
                "relative_path": ".thumbs/calicat_0.3mm_PLA_MK3S_33m-32x32.png"
            }]
        },
        "print_duration": 18.372_018_274_967_56,
        "status": "completed",
        "start_time": 1_615_764_496.622_146,
        "total_duration": 18.372_018_274_967_56,
        "user": "testuser",
        "auxiliary_data": [
            {
                "provider": "sensor hist_test",
                "name": "power_consumption",
                "value": 4.119_977,
                "description": "Printer Power Consumption",
                "units": "kWh"
            },
            {
                "provider": "spoolman",
                "name": "spool_ids",
                "value": [1],
                "description": "Spool IDs used",
                "units": null
            }
        ]
    })
}

fn documented_totals() -> Value {
    json!({
        "total_jobs": 3,
        "total_time": 11_748.077_333_278_954,
        "total_print_time": 11_348.794_790_096_988,
        "total_filament_used": 11_615.718_840_001_999,
        "longest_job": 11_665.191_012_736_992,
        "longest_print": 11_348.794_790_096_988
    })
}

#[test]
fn the_documented_replies_survive_the_wire() {
    let auxiliary = json!([{
        "provider": "sensor hist_test",
        "field": "avg_current",
        "maximum": 1.706_872,
        "total": null
    }]);

    survives::<JobList>(&json!({"count": 1, "jobs": [documented_job()]}));
    survives::<FoundJob>(&json!({"job": documented_job()}));
    survives::<AllTotals>(
        &json!({"job_totals": documented_totals(), "auxiliary_totals": auxiliary}),
    );
    survives::<LastTotals>(
        &json!({"last_totals": documented_totals(), "last_auxiliary_totals": auxiliary}),
    );
    survives::<DeletedJobs>(&json!({"deleted_jobs": ["000000", "000001"]}));
}

#[test]
fn a_change_of_the_history_survives_the_wire() {
    let mut job = documented_job();

    job["status"] = json!("in_progress");
    job["end_time"] = Value::Null;

    let params = json!([{"action": "added", "job": job}]);
    let read = Notification::read("notify_history_changed", params.clone()).unwrap();

    assert!(matches!(read, Notification::HistoryChanged { .. }));
    assert_eq!(read.method(), "notify_history_changed");
    assert_eq!(read.params(), params);
}

#[test]
fn a_job_nobody_is_known_to_have_started_says_so_in_moonrakers_words() {
    let read = |user: Value| {
        let mut job = documented_job();

        job["user"] = user;

        serde_json::from_value::<HistoryJob>(job).unwrap()
    };

    assert_eq!(read(json!("No User")).user, None);
    assert_eq!(read(Value::Null).user, None);
    assert_eq!(
        serde_json::to_value(read(Value::Null)).unwrap()["user"],
        "No User"
    );
}

#[test]
fn what_an_older_or_a_newer_moonraker_sends_is_read() {
    let mut job = documented_job();

    let fields = job.as_object_mut().unwrap();

    fields.remove("user");
    fields.remove("auxiliary_data");
    fields.insert("status".to_owned(), json!("abducted"));

    let job: HistoryJob = serde_json::from_value(job).unwrap();

    let mut totals = documented_totals();

    totals["total_jobs"] = json!(3.0);

    let totals: JobTotals = serde_json::from_value(totals).unwrap();

    assert_eq!(job.status, JobStatus::Unrecognised);
    assert_eq!(totals.total_jobs, 3);
}

#[test]
fn the_pictures_of_a_job_are_found_in_its_metadata() {
    let job: HistoryJob = serde_json::from_value(documented_job()).unwrap();

    let details = job.details();

    assert_eq!(details.slicer.as_deref(), Some("PrusaSlicer"));
    assert_eq!(details.thumbnails[0].width, 32);
}

#[test]
fn a_detail_of_an_unknown_shape_costs_only_itself() {
    let mut job = documented_job();

    job["metadata"]["layer_count"] = json!("many");
    job["metadata"]["filament_total"] = json!(1200.5);

    let job: HistoryJob = serde_json::from_value(job).unwrap();
    let details = job.details();

    assert_eq!(details.layer_count, None);
    assert_eq!(details.filament_total, Some(1200.5));
    assert_eq!(details.slicer.as_deref(), Some("PrusaSlicer"));
}
