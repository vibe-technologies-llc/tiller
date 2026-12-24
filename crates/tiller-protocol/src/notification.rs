use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use thiserror::Error;

use crate::{
    StatusTree,
    calls::{
        access::Username,
        announcements::{AnnouncementId, AnnouncementsChanged},
        cameras::CamerasChanged,
        checks::FileChecked,
        database::SettingsChanged,
        extensions::AgentEvent,
        files::FileChange,
        history::HistoryChange,
        job_queue::JobQueueChange,
        lights::LightsStatus,
        machine::{ProcStatUpdate, ServiceStates, Throttled},
        power::{PowerDevice, WaitingPower},
        sensors::{SensorsChanged, of_the_numbers},
        spoolman::{ActiveSpool, SpoolmanConnection},
        timelapse::TimelapseEvent,
        updates::{UpdateResponse, UpdateStatus},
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
    CamerasChanged { change: CamerasChanged },
    SettingsChanged { change: SettingsChanged },
    WaitingPowerChanged { now: WaitingPower },
    PowerChanged { device: PowerDevice },
    SensorsChanged { changed: SensorsChanged },
    LightsChanged { now: Box<LightsStatus> },
    ActiveSpoolSet { now: ActiveSpool },
    SpoolmanStatusChanged { now: SpoolmanConnection },
    FileChecked { check: FileChecked },
    Timelapse { event: TimelapseEvent },
    UpdateResponded { response: UpdateResponse },
    UpdatesRefreshed { status: Box<UpdateStatus> },
    AgentEvent { event: AgentEvent },
    AnnouncementsChanged { change: AnnouncementsChanged },
    AnnouncementDismissed { entry: AnnouncementId },
    AnnouncementWoke { entry: AnnouncementId },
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
const CAMERAS_CHANGED: &str = "notify_tiller_cameras_changed";
const SETTINGS_CHANGED: &str = "notify_tiller_settings_changed";
const POWER_CHANGED: &str = "notify_power_changed";
const SENSOR_UPDATE: &str = "notify_sensor_update";
const LIGHTS_CHANGED: &str = "notify_tiller_lights_changed";
const ACTIVE_SPOOL_SET: &str = "notify_active_spool_set";
const SPOOLMAN_STATUS_CHANGED: &str = "notify_spoolman_status_changed";
const WAITING_POWER_CHANGED: &str = "notify_tiller_power_waiting_changed";
const FILE_CHECKED: &str = "notify_tiller_file_checked";
const TIMELAPSE_EVENT: &str = "notify_timelapse_event";
const UPDATE_RESPONSE: &str = "notify_update_response";
const UPDATE_REFRESHED: &str = "notify_update_refreshed";
const AGENT_EVENT: &str = "notify_agent_event";
const ANNOUNCEMENT_UPDATE: &str = "notify_announcement_update";
const ANNOUNCEMENT_DISMISSED: &str = "notify_announcement_dismissed";
const ANNOUNCEMENT_WAKE: &str = "notify_announcement_wake";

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

            CAMERAS_CHANGED => Self::CamerasChanged {
                change: argument(method, &params, 0)?,
            },

            SETTINGS_CHANGED => Self::SettingsChanged {
                change: argument(method, &params, 0)?,
            },

            WAITING_POWER_CHANGED => Self::WaitingPowerChanged {
                now: argument(method, &params, 0)?,
            },

            POWER_CHANGED => Self::PowerChanged {
                device: argument(method, &params, 0)?,
            },

            SENSOR_UPDATE => Self::SensorsChanged {
                changed: argument::<BTreeMap<String, BTreeMap<String, Value>>>(method, &params, 0)?
                    .into_iter()
                    .map(|(sensor, values)| (sensor, of_the_numbers(values)))
                    .collect(),
            },

            LIGHTS_CHANGED => Self::LightsChanged {
                now: argument(method, &params, 0)?,
            },

            ACTIVE_SPOOL_SET => Self::ActiveSpoolSet {
                now: argument(method, &params, 0)?,
            },

            SPOOLMAN_STATUS_CHANGED => Self::SpoolmanStatusChanged {
                now: argument(method, &params, 0)?,
            },

            FILE_CHECKED => Self::FileChecked {
                check: argument(method, &params, 0)?,
            },

            TIMELAPSE_EVENT => Self::Timelapse {
                event: argument(method, &params, 0)?,
            },

            UPDATE_RESPONSE => Self::UpdateResponded {
                response: argument(method, &params, 0)?,
            },

            UPDATE_REFRESHED => Self::UpdatesRefreshed {
                status: argument(method, &params, 0)?,
            },

            AGENT_EVENT => Self::AgentEvent {
                event: argument(method, &params, 0)?,
            },

            ANNOUNCEMENT_UPDATE => Self::AnnouncementsChanged {
                change: argument(method, &params, 0)?,
            },

            ANNOUNCEMENT_DISMISSED => Self::AnnouncementDismissed {
                entry: argument(method, &params, 0)?,
            },

            ANNOUNCEMENT_WAKE => Self::AnnouncementWoke {
                entry: argument(method, &params, 0)?,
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
            Self::CamerasChanged { .. } => CAMERAS_CHANGED,
            Self::SettingsChanged { .. } => SETTINGS_CHANGED,
            Self::WaitingPowerChanged { .. } => WAITING_POWER_CHANGED,
            Self::PowerChanged { .. } => POWER_CHANGED,
            Self::SensorsChanged { .. } => SENSOR_UPDATE,
            Self::LightsChanged { .. } => LIGHTS_CHANGED,
            Self::ActiveSpoolSet { .. } => ACTIVE_SPOOL_SET,
            Self::SpoolmanStatusChanged { .. } => SPOOLMAN_STATUS_CHANGED,
            Self::FileChecked { .. } => FILE_CHECKED,
            Self::Timelapse { .. } => TIMELAPSE_EVENT,
            Self::UpdateResponded { .. } => UPDATE_RESPONSE,
            Self::UpdatesRefreshed { .. } => UPDATE_REFRESHED,
            Self::AgentEvent { .. } => AGENT_EVENT,
            Self::AnnouncementsChanged { .. } => ANNOUNCEMENT_UPDATE,
            Self::AnnouncementDismissed { .. } => ANNOUNCEMENT_DISMISSED,
            Self::AnnouncementWoke { .. } => ANNOUNCEMENT_WAKE,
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
            Self::CamerasChanged { change } => json!([change]),
            Self::SettingsChanged { change } => json!([change]),
            Self::WaitingPowerChanged { now } => json!([now]),
            Self::PowerChanged { device } => json!([device]),
            Self::SensorsChanged { changed } => json!([changed]),
            Self::LightsChanged { now } => json!([now]),
            Self::ActiveSpoolSet { now } => json!([now]),
            Self::SpoolmanStatusChanged { now } => json!([now]),
            Self::FileChecked { check } => json!([check]),
            Self::Timelapse { event } => json!([event]),
            Self::UpdateResponded { response } => json!([response]),
            Self::UpdatesRefreshed { status } => json!([status]),
            Self::AgentEvent { event } => json!([event]),
            Self::AnnouncementsChanged { change } => json!([change]),

            Self::AnnouncementDismissed { entry } | Self::AnnouncementWoke { entry } => {
                json!([entry])
            }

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
    use crate::calls::{
        checks::CheckStanding,
        database::PRICES_NAMESPACE,
        power::{PowerAfterPrint, PowerChange},
        sensors::SensorValues,
    };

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
            Notification::CamerasChanged {
                change: CamerasChanged::default(),
            },
            Notification::SettingsChanged {
                change: SettingsChanged {
                    namespace: PRICES_NAMESPACE.to_owned(),
                },
            },
            Notification::WaitingPowerChanged {
                now: WaitingPower::default(),
            },
            Notification::WaitingPowerChanged {
                now: WaitingPower {
                    waiting: Some(PowerAfterPrint {
                        change: PowerChange::Shutdown,
                        filename: "parts/benchy.gcode".to_owned(),
                    }),
                    devices: Vec::new(),
                },
            },
            Notification::SensorsChanged {
                changed: SensorsChanged::from([
                    ("board".to_owned(), SensorValues::new()),
                    (
                        "chamber".to_owned(),
                        SensorValues::from([("humidity".to_owned(), 28.9)]),
                    ),
                ]),
            },
            Notification::FileChecked {
                check: FileChecked {
                    filename: "parts/benchy.gcode".to_owned(),
                    standing: CheckStanding::Checked,
                },
            },
            Notification::Unrecognised {
                method: "notify_something_newer".to_owned(),
                params: json!([{"sensor1": {"humidity": 28.9}}]),
            },
        ];

        for notification in sent {
            let read = Notification::read(notification.method(), notification.params()).unwrap();

            assert_eq!(read, notification);
        }
    }

    #[test]
    fn the_notifications_moonraker_documents_are_read_and_written_as_they_stand() {
        let documented = [
            (
                AGENT_EVENT,
                json!([{
                    "agent": "moonagent",
                    "event": "connected",
                    "data": {
                        "name": "moonagent",
                        "version": "0.0.1",
                        "type": "agent",
                        "url": "https://example.org/moontest"
                    }
                }]),
            ),
            (
                AGENT_EVENT,
                json!([{"agent": "moonagent", "event": "disconnected"}]),
            ),
            (
                ANNOUNCEMENT_UPDATE,
                json!([{
                    "entries": [{
                        "entry_id": "example/moonlight/issue/3",
                        "url": "https://example.org/moonlight/issues/3",
                        "title": "Test announcement 3",
                        "description": "Test Description",
                        "priority": "normal",
                        "date": 1_647_459_219.0,
                        "dismissed": false,
                        "date_dismissed": null,
                        "dismiss_wake": null,
                        "source": "moonlight",
                        "feed": "moonlight"
                    }]
                }]),
            ),
            (
                POWER_CHANGED,
                json!([{
                    "device": "printer",
                    "status": "on",
                    "locked_while_printing": false,
                    "type": "gpio"
                }]),
            ),
            (
                SENSOR_UPDATE,
                json!([{"sensor1": {"humidity": 28.9, "temperature": 22.4}}]),
            ),
            (
                UPDATE_RESPONSE,
                json!([{
                    "application": "klipper",
                    "proc_id": 446_461,
                    "message": "Update Finished...",
                    "complete": true
                }]),
            ),
            (
                UPDATE_REFRESHED,
                json!([{
                    "busy": false,
                    "github_rate_limit": null,
                    "github_requests_remaining": null,
                    "github_limit_reset_time": null,
                    "version_info": {}
                }]),
            ),
            (ACTIVE_SPOOL_SET, json!([{"spool_id": 1}])),
            (ACTIVE_SPOOL_SET, json!([{"spool_id": null}])),
            (
                SPOOLMAN_STATUS_CHANGED,
                json!([{"spoolman_connected": false}]),
            ),
            (
                ANNOUNCEMENT_DISMISSED,
                json!([{"entry_id": "example/moonlight/issue/3"}]),
            ),
            (
                ANNOUNCEMENT_WAKE,
                json!([{"entry_id": "example/moonlight/issue/3"}]),
            ),
        ];

        for (method, params) in documented {
            let read = Notification::read(method, params.clone()).unwrap();

            assert!(!matches!(read, Notification::Unrecognised { .. }));
            assert_eq!(read.method(), method);
            assert_eq!(read.params(), params);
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
