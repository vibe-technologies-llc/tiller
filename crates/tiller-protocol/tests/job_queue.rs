use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::job_queue::{JobQueueAction, JobQueueStatus, QueueState},
};

fn documented_jobs() -> Value {
    json!([
        {
            "filename": "job1.gcode",
            "job_id": "0000000066D99C90",
            "time_added": 1_636_151_050.766_645_2,
            "time_in_queue": 21.896_800_041_198_73
        },
        {
            "filename": "subdir/job3.gcode",
            "job_id": "0000000066D99D80",
            "time_added": 1_636_151_050.786_645_2,
            "time_in_queue": 21.906_800_041_198_73
        }
    ])
}

#[test]
fn the_documented_reply_survives_the_wire() {
    for state in ["ready", "loading", "starting", "paused"] {
        let documented = json!({"queued_jobs": documented_jobs(), "queue_state": state});
        let read: JobQueueStatus = serde_json::from_value(documented.clone()).unwrap();

        assert_ne!(read.queue_state, QueueState::Unrecognised);
        assert_eq!(serde_json::to_value(read).unwrap(), documented);
    }
}

#[test]
fn the_documented_changes_survive_the_wire() {
    let changes = [
        ("state_changed", Value::Null),
        ("jobs_added", documented_jobs()),
        ("jobs_removed", json!([])),
        ("job_loaded", documented_jobs()),
    ];

    for (action, queue) in changes {
        let params = json!([{"action": action, "updated_queue": queue, "queue_state": "paused"}]);

        let read = Notification::read("notify_job_queue_changed", params.clone()).unwrap();

        assert!(matches!(
            &read,
            Notification::JobQueueChanged { change } if change.action != JobQueueAction::Unrecognised
        ));
        assert_eq!(read.method(), "notify_job_queue_changed");
        assert_eq!(read.params(), params);
    }
}
