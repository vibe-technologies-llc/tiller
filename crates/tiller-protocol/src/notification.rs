use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use thiserror::Error;

use crate::{
    StatusTree,
    calls::{
        access::Username,
        files::FileChange,
        history::HistoryChange,
        job_queue::JobQueueChange,
        machine::{ProcStatUpdate, ServiceStates, Throttled},
        webcams::WebcamList,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub enum Notification {
    KlippyReady,
    KlippyShutdown,
    KlippyDisconnected,
    StatusUpdate { status: StatusTree, eventtime: f64 },
    GcodeResponse { line: String },
    FileListChanged { change: FileChange },
    HistoryChanged { change: HistoryChange },
    JobQueueChanged { change: JobQueueChange },
    UserCreated { user: Username },
    UserDeleted { user: Username },
    UserLoggedOut { user: Username },
    ProcStatUpdate { stats: ProcStatUpdate },
    CpuThrottled { state: Throttled },
    ServiceStateChanged { services: ServiceStates },
    WebcamsChanged { list: WebcamList },
    Unrecognised { method: String, params: Value },
}

#[derive(Debug, Error)]
pub enum NotificationError {
    #[error("{method} carries no argument {index}")]
    MissingArgument { method: String, index: usize },
    #[error("{method} carries an argument {index} of another shape")]
    WrongArgument {
        method: String,
        index: usize,
        #[source]
        source: serde_json::Error,
    },
}

const KLIPPY_READY: &str = "notify_klippy_ready";
const KLIPPY_SHUTDOWN: &str = "notify_klippy_shutdown";
const KLIPPY_DISCONNECTED: &str = "notify_klippy_disconnected";
const STATUS_UPDATE: &str = "notify_status_update";
const GCODE_RESPONSE: &str = "notify_gcode_response";
const FILELIST_CHANGED: &str = "notify_filelist_changed";
const HISTORY_CHANGED: &str = "notify_history_changed";
const JOB_QUEUE_CHANGED: &str = "notify_job_queue_changed";
const USER_CREATED: &str = "notify_user_created";
const USER_DELETED: &str = "notify_user_deleted";
const USER_LOGGED_OUT: &str = "notify_user_logged_out";
const PROC_STAT_UPDATE: &str = "notify_proc_stat_update";
const CPU_THROTTLED: &str = "notify_cpu_throttled";
const SERVICE_STATE_CHANGED: &str = "notify_service_state_changed";
const WEBCAMS_CHANGED: &str = "notify_webcams_changed";

impl Notification {
    pub fn read(method: &str, params: Value) -> Result<Self, NotificationError> {
        Ok(match method {
            KLIPPY_READY => Self::KlippyReady,
            KLIPPY_SHUTDOWN => Self::KlippyShutdown,
            KLIPPY_DISCONNECTED => Self::KlippyDisconnected,

            STATUS_UPDATE => Self::StatusUpdate {
                status: argument(method, &params, 0)?,
                eventtime: argument(method, &params, 1)?,
            },

            GCODE_RESPONSE => Self::GcodeResponse {
                line: argument(method, &params, 0)?,
            },

            FILELIST_CHANGED => Self::FileListChanged {
                change: argument(method, &params, 0)?,
            },

            HISTORY_CHANGED => Self::HistoryChanged {
                change: argument(method, &params, 0)?,
            },

            JOB_QUEUE_CHANGED => Self::JobQueueChanged {
                change: argument(method, &params, 0)?,
            },

            USER_CREATED => Self::UserCreated {
                user: argument(method, &params, 0)?,
            },

            USER_DELETED => Self::UserDeleted {
                user: argument(method, &params, 0)?,
            },

            USER_LOGGED_OUT => Self::UserLoggedOut {
                user: argument(method, &params, 0)?,
            },

            PROC_STAT_UPDATE => Self::ProcStatUpdate {
                stats: argument(method, &params, 0)?,
            },

            CPU_THROTTLED => Self::CpuThrottled {
                state: argument(method, &params, 0)?,
            },

            SERVICE_STATE_CHANGED => Self::ServiceStateChanged {
                services: argument(method, &params, 0)?,
            },

            WEBCAMS_CHANGED => Self::WebcamsChanged {
                list: argument(method, &params, 0)?,
            },

            _ => Self::Unrecognised {
                method: method.to_owned(),
                params,
            },
        })
    }

    pub fn method(&self) -> &str {
        match self {
            Self::KlippyReady => KLIPPY_READY,
            Self::KlippyShutdown => KLIPPY_SHUTDOWN,
            Self::KlippyDisconnected => KLIPPY_DISCONNECTED,
            Self::StatusUpdate { .. } => STATUS_UPDATE,
            Self::GcodeResponse { .. } => GCODE_RESPONSE,
            Self::FileListChanged { .. } => FILELIST_CHANGED,
            Self::HistoryChanged { .. } => HISTORY_CHANGED,
            Self::JobQueueChanged { .. } => JOB_QUEUE_CHANGED,
            Self::UserCreated { .. } => USER_CREATED,
            Self::UserDeleted { .. } => USER_DELETED,
            Self::UserLoggedOut { .. } => USER_LOGGED_OUT,
            Self::ProcStatUpdate { .. } => PROC_STAT_UPDATE,
            Self::CpuThrottled { .. } => CPU_THROTTLED,
            Self::ServiceStateChanged { .. } => SERVICE_STATE_CHANGED,
            Self::WebcamsChanged { .. } => WEBCAMS_CHANGED,
            Self::Unrecognised { method, .. } => method,
        }
    }

    pub fn params(&self) -> Value {
        match self {
            Self::KlippyReady | Self::KlippyShutdown | Self::KlippyDisconnected => Value::Null,
            Self::StatusUpdate { status, eventtime } => json!([status, eventtime]),
            Self::GcodeResponse { line } => json!([line]),
            Self::FileListChanged { change } => json!([change]),
            Self::HistoryChanged { change } => json!([change]),
            Self::JobQueueChanged { change } => json!([change]),

            Self::UserCreated { user }
            | Self::UserDeleted { user }
            | Self::UserLoggedOut { user } => json!([user]),

            Self::ProcStatUpdate { stats } => json!([stats]),
            Self::CpuThrottled { state } => json!([state]),
            Self::ServiceStateChanged { services } => json!([services]),
            Self::WebcamsChanged { list } => json!([list]),
            Self::Unrecognised { params, .. } => params.clone(),
        }
    }
}

fn argument<T: DeserializeOwned>(
    method: &str,
    params: &Value,
    index: usize,
) -> Result<T, NotificationError> {
    let value = params
        .get(index)
        .ok_or_else(|| NotificationError::MissingArgument {
            method: method.to_owned(),
            index,
        })?;

    T::deserialize(value).map_err(|source| NotificationError::WrongArgument {
        method: method.to_owned(),
        index,
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notification_survives_the_wire() {
        let sent = [
            Notification::KlippyReady,
            Notification::GcodeResponse {
                line: "// probe at 1,2".to_owned(),
            },
            Notification::StatusUpdate {
                status: serde_json::from_value(json!({"fan": {"speed": 1.0}})).unwrap(),
                eventtime: 12.5,
            },
            Notification::Unrecognised {
                method: "notify_timelapse_event".to_owned(),
                params: json!([{"action": "render"}]),
            },
        ];

        for notification in sent {
            let read = Notification::read(notification.method(), notification.params()).unwrap();

            assert_eq!(read, notification);
        }
    }

    #[test]
    fn a_status_update_without_a_time_is_refused_by_name() {
        let refused = Notification::read(STATUS_UPDATE, json!([{}])).unwrap_err();

        assert!(matches!(
            refused,
            NotificationError::MissingArgument { index: 1, .. }
        ));
    }
}
