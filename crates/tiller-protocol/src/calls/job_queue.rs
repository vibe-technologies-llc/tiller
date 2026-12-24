use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Call;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueState {
    Ready,
    Loading,
    Starting,
    #[default]
    Paused,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct QueuedJob {
    pub filename: String,
    pub job_id: String,
    pub time_added: f64,
    pub time_in_queue: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct JobQueueStatus {
    pub queued_jobs: Vec<QueuedJob>,
    pub queue_state: QueueState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobQueueAction {
    StateChanged,
    JobsAdded,
    JobsRemoved,
    JobLoaded,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct JobQueueChange {
    pub action: JobQueueAction,
    pub updated_queue: Option<Vec<QueuedJob>>,
    pub queue_state: QueueState,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetJobQueue {}

impl Call for GetJobQueue {
    const METHOD: &'static str = "server.job_queue.status";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct QueueJobs {
    pub filenames: Vec<String>,
    #[serde(default)]
    pub reset: bool,
}

impl Call for QueueJobs {
    const METHOD: &'static str = "server.job_queue.post_job";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct UnqueueJobs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_ids: Option<Vec<String>>,
    #[serde(default)]
    pub all: bool,
}

impl Call for UnqueueJobs {
    const METHOD: &'static str = "server.job_queue.delete_job";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct PauseJobQueue {}

impl Call for PauseJobQueue {
    const METHOD: &'static str = "server.job_queue.pause";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct StartJobQueue {}

impl Call for StartJobQueue {
    const METHOD: &'static str = "server.job_queue.start";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct JumpJobQueue {
    pub job_id: String,
}

impl Call for JumpJobQueue {
    const METHOD: &'static str = "server.job_queue.jump";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OrderJobQueue {
    pub seen: Vec<String>,
    pub wanted: Vec<String>,
}

impl Call for OrderJobQueue {
    const METHOD: &'static str = "tiller.queue.order";

    type Reply = JobQueueStatus;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct QueuePeople {
    pub people: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetQueuePeople {}

impl Call for GetQueuePeople {
    const METHOD: &'static str = "tiller.queue.people";

    type Reply = QueuePeople;
}
