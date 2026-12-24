use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Call;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct PendingReport {
    pub spool_id: i64,
    pub filament_used: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct SpoolmanStatus {
    pub spoolman_connected: bool,
    pub pending_reports: Vec<PendingReport>,
    pub spool_id: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetSpoolmanStatus {}

impl Call for GetSpoolmanStatus {
    const METHOD: &'static str = "server.spoolman.status";

    type Reply = SpoolmanStatus;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ActiveSpool {
    pub spool_id: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpoolmanConnection {
    pub spoolman_connected: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetActiveSpool {}

impl Call for GetActiveSpool {
    const METHOD: &'static str = "server.spoolman.get_spool_id";

    type Reply = ActiveSpool;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct SetActiveSpool {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool_id: Option<i64>,
}

impl Call for SetActiveSpool {
    const METHOD: &'static str = "server.spoolman.post_spool_id";

    type Reply = ActiveSpool;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct AskSpoolman {
    #[serde(default)]
    pub use_v2_response: bool,
    pub request_method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

impl Call for AskSpoolman {
    const METHOD: &'static str = "server.spoolman.proxy";

    type Reply = Value;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpoolmanRefusal {
    pub status_code: u16,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct SpoolmanAnswer {
    pub response: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_headers: Option<BTreeMap<String, String>>,
    pub error: Option<SpoolmanRefusal>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_moonraker_documents_is_read_and_written_as_it_stands() {
        let status = json!({
            "spoolman_connected": false,
            "pending_reports": [{"spool_id": 1, "filament_used": 10.0}],
            "spool_id": 2
        });
        let asked = json!({
            "use_v2_response": true,
            "request_method": "POST",
            "path": "/v1/spool",
            "query": "a=1&b=4",
            "body": {"filament_id": 1}
        });
        let refused = json!({
            "response": null,
            "error": {"status_code": 404, "message": "No spool with ID 1000 found."}
        });

        let read: SpoolmanStatus = serde_json::from_value(status.clone()).unwrap();
        let call: AskSpoolman = serde_json::from_value(asked.clone()).unwrap();
        let answer: SpoolmanAnswer = serde_json::from_value(refused.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), status);
        assert_eq!(serde_json::to_value(call).unwrap(), asked);
        assert_eq!(serde_json::to_value(answer).unwrap(), refused);
    }

    #[test]
    fn no_spool_is_said_by_leaving_it_out() {
        let nothing = SetActiveSpool { spool_id: None };

        assert_eq!(serde_json::to_value(nothing).unwrap(), json!({}));
    }
}
