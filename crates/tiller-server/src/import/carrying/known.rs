pub const TIMELAPSE: &str = "timelapse";
pub const BROKER: &str = "mqtt";

pub const OF_ITS_OWN: [&str; 6] = [
    "server",
    "file_manager",
    "machine",
    "data_store",
    "job_queue",
    "authorization",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Text,
    Template,
    Place,
    Truth,
    OnOrOff,
    Number,
    Lines,
}

#[derive(Clone, Copy, Debug)]
pub struct Told {
    pub unless: &'static str,
    pub why: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub enum Known {
    Taken {
        table: &'static str,
        key: &'static str,
        takes: Takes,
    },
    Told(Told),
}

const fn taken(table: &'static str, key: &'static str, takes: Takes) -> Known {
    Known::Taken { table, key, takes }
}

const fn told(why: &'static str) -> Known {
    told_unless("", why)
}

const fn told_unless(unless: &'static str, why: &'static str) -> Known {
    Known::Told(Told { unless, why })
}

const FOLDERS: &str = "tillerd takes config, gcodes and logs out of the data folder";
const A_WATCH: &str = "tillerd always watches the files, and says itself when it cannot";
const OF_MOONRAKERS_OWN: &str = "it is about Moonraker's own service";
const ONLY_SYSTEMD: &str = "tillerd manages services through systemd alone";

const OPTIONS: &[(&str, &str, Known)] = &[
    ("server", "port", taken("server", "port", Takes::Number)),
    (
        "server",
        "klippy_uds_address",
        taken("klippy", "socket", Takes::Place),
    ),
    (
        "server",
        "ssl_port",
        told(
            "tillerd does not encrypt by itself: use a proxy in front, or Cloudflare (docs/remote.md)",
        ),
    ),
    (
        "server",
        "route_prefix",
        told("tillerd answers without a prefix: the proxy in front has to take it off"),
    ),
    (
        "server",
        "max_upload_size",
        told("tillerd takes files up to 4 GiB"),
    ),
    (
        "server",
        "max_websocket_connections",
        told("tillerd has a bound of its own"),
    ),
    (
        "server",
        "enable_debug_logging",
        told_unless(
            "false",
            "tillerd tells more when TILLER_LOG=debug is in its environment",
        ),
    ),
    (
        "server",
        "enable_asyncio_debug",
        told_unless("false", OF_MOONRAKERS_OWN),
    ),
    ("server", "config_path", told(FOLDERS)),
    ("server", "log_path", told(FOLDERS)),
    ("server", "database_path", told(FOLDERS)),
    ("server", "temporary_upload_path", told(FOLDERS)),
    ("file_manager", "config_path", told(FOLDERS)),
    ("file_manager", "log_path", told(FOLDERS)),
    (
        "file_manager",
        "queue_gcode_uploads",
        taken("files", "queue_gcode_uploads", Takes::Truth),
    ),
    (
        "file_manager",
        "enable_object_processing",
        taken("files", "enable_object_processing", Takes::Truth),
    ),
    (
        "file_manager",
        "check_klipper_config_path",
        told_unless(
            "true",
            "tillerd always looks whether Klipper reads the folder it serves",
        ),
    ),
    (
        "file_manager",
        "file_system_observer",
        told_unless("inotify", A_WATCH),
    ),
    (
        "file_manager",
        "enable_observer_warnings",
        told_unless("true", A_WATCH),
    ),
    (
        "file_manager",
        "enable_inotify_warnings",
        told_unless("true", A_WATCH),
    ),
    (
        "file_manager",
        "enable_config_write_access",
        told_unless(
            "true",
            "tillerd cannot forbid it: whoever may come in may change the configuration files",
        ),
    ),
    (
        "machine",
        "provider",
        told_unless("systemd_dbus", ONLY_SYSTEMD),
    ),
    ("machine", "supervisord_config_path", told(ONLY_SYSTEMD)),
    (
        "machine",
        "shutdown_action",
        told_unless(
            "poweroff",
            "tillerd switches the computer off, it does not halt it",
        ),
    ),
    (
        "machine",
        "sudo_password",
        told(
            "tillerd asks the system through polkit and needs no password: take it out of your files",
        ),
    ),
    (
        "machine",
        "validate_service",
        told_unless("true", OF_MOONRAKERS_OWN),
    ),
    (
        "machine",
        "validate_config",
        told_unless("true", OF_MOONRAKERS_OWN),
    ),
    (
        "machine",
        "force_validation",
        told_unless("false", OF_MOONRAKERS_OWN),
    ),
    (
        "data_store",
        "temperature_store_size",
        taken("data_store", "temperature_store_size", Takes::Number),
    ),
    (
        "data_store",
        "gcode_store_size",
        taken("data_store", "gcode_store_size", Takes::Number),
    ),
    (
        "job_queue",
        "load_on_startup",
        taken("job_queue", "load_on_startup", Takes::Truth),
    ),
    (
        "job_queue",
        "automatic_transition",
        taken("job_queue", "automatic_transition", Takes::Truth),
    ),
    (
        "job_queue",
        "job_transition_delay",
        taken("job_queue", "job_transition_delay", Takes::Number),
    ),
    (
        "job_queue",
        "job_transition_gcode",
        taken("job_queue", "job_transition_gcode", Takes::Text),
    ),
    (
        "authorization",
        "force_logins",
        taken("access", "force_logins", Takes::Truth),
    ),
    (
        "authorization",
        "enable_api_key",
        told_unless(
            "true",
            "tillerd always has an API key, a new one that nobody knows yet",
        ),
    ),
    (
        "authorization",
        "login_timeout",
        told("how long a login lasts is fixed in tillerd"),
    ),
    (
        "authorization",
        "max_login_attempts",
        told("tillerd makes strangers wait instead of shutting them out"),
    ),
    (
        "authorization",
        "default_source",
        told_unless("moonraker", "tillerd knows only users of its own"),
    ),
];

pub fn option(section: &str, option: &str) -> Option<Known> {
    let of = |wanted: &str| {
        OPTIONS
            .iter()
            .find(|(section, named, _)| *section == wanted && *named == option)
            .map(|(.., known)| *known)
    };

    of(section).or_else(|| {
        OF_ITS_OWN
            .iter()
            .filter(|_| section == "server")
            .find_map(|other| of(other))
    })
}

pub const SECTIONS_NOT_TAKEN: &[(&str, &str)] = &[
    ("secrets", ""),
    ("history", ""),
    ("database", ""),
    ("octoprint_compat", ""),
    (
        "update_manager",
        "none of these settings comes over: tillerd looks for updates only when asked, and \
         `system_packages` under [updates] hides those of the system",
    ),
    (
        "announcements",
        "tillerd shows no announcements of other programs",
    ),
    (
        "analysis",
        "estimating the time of a print from its file is not built into tillerd",
    ),
    ("ldap", "tillerd knows only users of its own"),
    ("button", "buttons on pins are not built into tillerd"),
    ("paneldue", "a PanelDue is not built into tillerd"),
    ("simplyprint", "SimplyPrint is not built into tillerd"),
    ("extension", "tillerd takes no extensions of Moonraker's"),
];

pub const TIMELAPSE_NOT_TAKEN: &[(&str, &str)] = &[
    (
        "output_path",
        "videos are in the folder timelapse beside gcodes: move the old ones there",
    ),
    (
        "frame_path",
        "tillerd keeps the pictures in its data folder",
    ),
    (
        "ffmpeg_binary_path",
        "tillerd looks for ffmpeg itself, or in the folder `programs` under `[cameras]`",
    ),
    ("wget_skip_cert_check", "tillerd fetches pictures by itself"),
    ("pixelformat", "it cannot be set in tillerd"),
    ("extraoutputparams", "it cannot be set in tillerd"),
    ("snapshoturl", "tillerd takes it from the camera"),
    ("rotation", "tillerd takes it from the camera"),
    ("flip_x", "tillerd takes it from the camera"),
    ("flip_y", "tillerd takes it from the camera"),
];

pub fn option_of_a_webcam(option: &str) -> Option<Takes> {
    match option {
        "location" | "icon" | "service" | "stream_url" | "snapshot_url" | "aspect_ratio" => {
            Some(Takes::Text)
        }

        "enabled" | "flip_horizontal" | "flip_vertical" => Some(Takes::Truth),
        "target_fps" | "target_fps_idle" | "rotation" => Some(Takes::Number),
        _ => None,
    }
}

pub fn option_of_the_broker(option: &str) -> Option<Takes> {
    match option {
        "address" | "client_id" | "instance_name" => Some(Takes::Text),
        "username" | "password" => Some(Takes::Template),
        "enable_tls" | "publish_split_status" => Some(Takes::Truth),
        "port" | "status_interval" | "default_qos" | "api_qos" => Some(Takes::Number),
        "status_objects" => Some(Takes::Lines),
        _ => None,
    }
}

pub fn option_of_a_sensor(option: &str) -> Option<Takes> {
    match option {
        "type" | "name" | "state_topic" => Some(Takes::Text),
        "qos" => Some(Takes::Number),
        _ => None,
    }
}

pub fn option_of_a_wled(option: &str) -> Option<Takes> {
    match option {
        "address" => Some(Takes::Text),

        "initial_preset" | "initial_red" | "initial_green" | "initial_blue" | "initial_white" => {
            Some(Takes::Number)
        }

        _ => None,
    }
}

pub fn option_of_a_power_device(option: &str) -> Option<Takes> {
    match option {
        "type" | "pin" | "object_name" | "protocol" | "device" | "domain" | "address"
        | "command_topic" | "state_topic" | "query_topic" => Some(Takes::Text),

        "user" | "password" | "token" => Some(Takes::Template),
        "off_when_shutdown"
        | "on_when_job_queued"
        | "locked_while_printing"
        | "restart_klipper_when_powered"
        | "restrict_action_processing"
        | "retain_command_state"
        | "query_after_command" => Some(Takes::Truth),
        "initial_state" => Some(Takes::OnOrOff),
        "off_when_shutdown_delay"
        | "restart_delay"
        | "poll_interval"
        | "timer"
        | "port"
        | "output_id"
        | "status_delay"
        | "qos"
        | "state_timeout" => Some(Takes::Number),
        "bound_services" => Some(Takes::Lines),
        _ => None,
    }
}
