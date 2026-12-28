use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::{Call, Secret, calls::files::GcodeDetails};

const NO_USER: &str = "No User";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    InProgress,
    Completed,
    Cancelled,
    Error,
    KlippyShutdown,
    KlippyDisconnect,
    Interrupted,
    ServerExit,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AuxiliaryField {
    pub provider: String,
    pub name: String,
    pub value: Value,
    pub description: String,
    pub units: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct HistoryJob {
    pub job_id: String,
    #[serde(
        default,
        deserialize_with = "none_for_no_user",
        serialize_with = "no_user_for_none"
    )]
    pub user: Option<String>,
    pub filename: String,
    #[serde(default)]
    pub exists: bool,
    pub status: JobStatus,
    pub start_time: f64,
    pub end_time: Option<f64>,
    pub print_duration: f64,
    pub total_duration: f64,
    pub filament_used: f64,
    #[serde(default)]
    pub metadata: Map<String, Value>,
    #[serde(default)]
    pub auxiliary_data: Vec<AuxiliaryField>,
}

impl HistoryJob {
    pub fn details(&self) -> GcodeDetails {
        GcodeDetails::deserialize(&self.metadata).unwrap_or_else(|_| {
            let known: Map<_, _> = self
                .metadata
                .iter()
                .filter(|(key, value)| is_readable(key, value))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();

            GcodeDetails::deserialize(&known).unwrap_or_default()
        })
    }
}

fn is_readable(key: &str, value: &Value) -> bool {
    let alone = Map::from_iter([(key.to_owned(), value.clone())]);

    GcodeDetails::deserialize(&alone).is_ok()
}

fn none_for_no_user<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let user = Option::<String>::deserialize(deserializer)?;

    Ok(user.filter(|user| user != NO_USER))
}

#[allow(clippy::ref_option)]
fn no_user_for_none<S: Serializer>(
    user: &Option<String>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(user.as_deref().unwrap_or(NO_USER))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    Added,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct HistoryChange {
    pub action: HistoryAction,
    pub job: HistoryJob,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HistoryOrder {
    Asc,
    Desc,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListJobs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<HistoryOrder>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct JobList {
    pub count: usize,
    pub jobs: Vec<HistoryJob>,
}

impl Call for ListJobs {
    const METHOD: &'static str = "server.history.list";

    type Reply = JobList;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct JobTotals {
    #[serde(deserialize_with = "count_written_as_any_number")]
    pub total_jobs: u64,
    pub total_time: f64,
    pub total_print_time: f64,
    pub total_filament_used: f64,
    pub longest_job: f64,
    pub longest_print: f64,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn count_written_as_any_number<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<u64, D::Error> {
    Ok(f64::deserialize(deserializer)? as u64)
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AuxiliaryTotal {
    pub provider: String,
    pub field: String,
    pub maximum: Option<f64>,
    pub total: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetJobTotals {}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AllTotals {
    pub job_totals: JobTotals,
    #[serde(default)]
    pub auxiliary_totals: Vec<AuxiliaryTotal>,
}

impl Call for GetJobTotals {
    const METHOD: &'static str = "server.history.totals";

    type Reply = AllTotals;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ResetJobTotals {}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LastTotals {
    pub last_totals: JobTotals,
    #[serde(default)]
    pub last_auxiliary_totals: Vec<AuxiliaryTotal>,
}

impl Call for ResetJobTotals {
    const METHOD: &'static str = "server.history.reset_totals";

    type Reply = LastTotals;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GetJob {
    pub uid: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct FoundJob {
    pub job: HistoryJob,
}

impl Call for GetJob {
    const METHOD: &'static str = "server.history.get_job";

    type Reply = FoundJob;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DeleteJob {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default)]
    pub all: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeletedJobs {
    pub deleted_jobs: Vec<String>,
}

impl Call for DeleteJob {
    const METHOD: &'static str = "server.history.delete_job";

    type Reply = DeletedJobs;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ImportHistory {
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<Secret>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HistoryImported {
    pub moonraker: String,
    pub new: usize,
    pub already_there: usize,
    pub recorded_by_both: usize,
    pub not_here_any_more: usize,
    pub not_over_yet: usize,
    pub left_out: Vec<String>,
}

impl Call for ImportHistory {
    const METHOD: &'static str = "tiller.history.import";

    type Reply = HistoryImported;
}
