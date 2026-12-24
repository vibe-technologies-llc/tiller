use std::{io, path::PathBuf};

use thiserror::Error;

use crate::{PowerType, SensorType, Unreadable};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not read {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is not a valid configuration", path.display())]
    Parse {
        path: PathBuf,
        #[source]
        source: Unreadable,
    },
    #[error("the configuration cannot be shown")]
    Unwritable(#[source] toml::ser::Error),
    #[error(
        "\"{pattern}\" is not a pattern of origins: a `*` may stand for a port or a subdomain, but not end a domain"
    )]
    OriginPattern { pattern: String },
    #[error(
        "\"{pattern}\" is not the name of a host: `printer.example.com` and `*.example.com` are, without a scheme or a port"
    )]
    HostPattern { pattern: String },
    #[error(
        "\"{team}\" is not the name of a Cloudflare team: `workshop` is, for `workshop.cloudflareaccess.com`"
    )]
    CloudflareTeam { team: String },
    #[error(
        "\"{audience}\" is not the audience of an application of Cloudflare Access: it is one word of letters and digits"
    )]
    CloudflareAudience { audience: String },
    #[error(
        "\"{host}\" cannot be the name a tunnel serves: `printer.example.com` can, but no name used at home, address, scheme or port"
    )]
    PublicHost { host: String },
    #[error("\"{network}\" is neither an address nor a network such as `192.168.1.0/24`")]
    Network { network: String },
    #[error("\"{name}\" cannot be the name of a service")]
    ServiceName { name: String },
    #[error(
        "\"{path}\" cannot be a path of a streamer: `/webcam` can, a slash before each name of letters, digits, `-`, `_` and `.`, and none behind the last"
    )]
    StreamerPath { path: String },
    #[error("a store cannot keep {size} entries, {largest} is the most")]
    StoreTooLarge { size: usize, largest: usize },
    #[error("a job cannot follow another after {seconds} seconds, the delay must be above 0")]
    TransitionDelay { seconds: f64 },
    #[error("{key} in [purge] is {value}, but has to be a number from {least} to {most}")]
    PurgeOutOfRange {
        key: &'static str,
        value: f64,
        least: f64,
        most: f64,
    },
    #[error("a power device of the type {kind} needs `{option}`")]
    PowerOptionMissing {
        kind: PowerType,
        option: &'static str,
    },
    #[error("a power device of the type {kind} does not take `{option}`")]
    PowerOptionUnfit {
        kind: PowerType,
        option: &'static str,
    },
    #[error("a power device cannot be named {name:?}")]
    PowerName { name: String },
    #[error(
        "`address` is the name or the address of the device in the network, such as `192.168.1.124` or `plug.lan:8080`, without a scheme, a path or a login"
    )]
    PowerAddress,
    #[error(
        "the address of a power device begins with `http://` or `https://` and carries no login: `user` and `password` are options of their own"
    )]
    PowerUrl,
    #[error("\"{pin}\" is not a pin: `gpio26`, `gpiochip0/gpio26` and `!gpio26` are")]
    PowerPin { pin: String },
    #[error("\"{object}\" cannot be switched: `output_pin my_pin` and `gcode_macro MY_MACRO` can")]
    PowerObject { object: String },
    #[error("`{option}` cannot be \"{name}\": `switch.printer` is a device, `switch` a domain")]
    PowerEntity { option: &'static str, name: String },
    #[error("a device of Klipper's cannot be bound to {service}, which it depends on")]
    PowerBoundToItself { service: String },
    #[error("`{option}` is {seconds}, but has to be a number of seconds from {least} to {most}")]
    PowerSeconds {
        option: &'static str,
        seconds: f64,
        least: f64,
        most: f64,
    },
    #[error("`payload_on` and `payload_off` are the same, so nothing would switch the device")]
    PowerPayloadsAlike,
    #[error("`timer` is {timer}, but this device counts whole seconds")]
    PowerTimerNotWhole { timer: f64 },
    #[error(
        "`server` in [spoolman] is the address of Spoolman, such as `http://192.168.0.123:7912`, without a login, a query or `..`"
    )]
    SpoolmanUrl,
    #[error(
        "`sync_rate` in [spoolman] is {seconds}, but has to be a number of seconds from {least} to {most}"
    )]
    SpoolmanSyncRate { seconds: f64, least: f64, most: f64 },
    #[error("a sensor of the type {kind} needs `{option}`")]
    SensorOptionMissing {
        kind: SensorType,
        option: &'static str,
    },
    #[error("a sensor of the type {kind} does not take `{option}`")]
    SensorOptionUnfit {
        kind: SensorType,
        option: &'static str,
    },
    #[error("a sensor cannot be named {name:?}")]
    SensorName { name: String },
    #[error("a WLED cannot be named {name:?}")]
    WledName { name: String },
    #[error("a preset of WLED is from 1 to 250, not {0}")]
    WledPreset(i64),
    #[error("a colour's share is from 0 to 1, not {0}")]
    LightLevel(f64),
    #[error("a parameter of a sensor cannot be named {name:?}: letters, digits, `_` and `-` can")]
    SensorParameter { name: String },
    #[error("{units:?} cannot be the units of a parameter: a few letters such as \"%\" can")]
    SensorUnits { units: String },
    #[error(
        "what a sensor gives the history cannot be named {name:?}: letters, digits, `_` and `-` can"
    )]
    SensorHistoryName { name: String },
    #[error("`history.{field}` is of `{parameter}`, which is no parameter of this sensor")]
    SensorHistoryParameter { field: String, parameter: String },
    #[error("{description:?} cannot be a `description` in the history: a few words can")]
    SensorHistoryDescription { description: String },
    #[error("`precision` is {precision}, but the history shows {most} decimal places at most")]
    SensorHistoryPrecision { precision: u8, most: u8 },
    #[error("`scale` is {scale}, but has to be a number other than 0")]
    SensorScale { scale: f64 },
    #[error(
        "`url` of a sensor begins with `http://` or `https://` and carries no login: `user` with \
         `password`, or `token`, are options of their own"
    )]
    SensorUrl,
    #[error("a sensor takes `user` with `password`, or `token` alone")]
    SensorCredential,
    #[error(
        "{file:?} is not read: a sensor's file is `DEVICE/FILE` right below /sys/class/hwmon, \
         /sys/class/thermal, /sys/bus/iio/devices or /sys/bus/w1/devices"
    )]
    SensorFile { file: String },
    #[error(
        "`poll_interval` of a sensor is {seconds}, but has to be a number of seconds from {least} to {most}"
    )]
    SensorPollInterval { seconds: f64, least: f64, most: f64 },
    #[error(
        "{topic:?} is not a topic to be named here: one of up to 512 bytes, without `+`, `#`, and `$` in front, is"
    )]
    MqttTopic { topic: String },
    #[error("a quality of service is 0, 1 or 2, not {qos}")]
    MqttQos { qos: u8 },
    #[error(
        "{object:?} in `status_objects` is no object: `webhooks` and `toolhead=position,print_time` are"
    )]
    MqttStatusObject { object: String },
    #[error(
        "`status_interval` in [mqtt] is {seconds}, but has to be 0, or a number of seconds from {least} to {most}"
    )]
    MqttStatusInterval { seconds: f64, least: f64, most: f64 },
    #[error("`port` in [mqtt] cannot be 0")]
    MqttPort,
    #[error("`password` in [mqtt] needs `username`")]
    MqttPasswordAlone,
    #[error("{id:?} cannot be the `client_id` in [mqtt]: up to 128 bytes of plain text can")]
    MqttClientId { id: String },
    #[error("`certificate` in [mqtt] needs `enable_tls = true`")]
    MqttCertificateWithoutTls,
    #[error("`certificate` in [mqtt] is a whole path, from `/` on: {} is none", path.display())]
    MqttCertificatePath { path: PathBuf },
    #[error(
        "`enable_moonraker_api` in [mqtt] lets whoever may write to the broker act on the printer, so it needs `api_user`, whose rights they get, or `api_methods`, the calls they may make"
    )]
    MqttApiForAnybody,
    #[error("[{section}.{name}] is of the type mqtt and needs the broker, which [mqtt] names")]
    MqttMissing { section: &'static str, name: String },
    #[error(
        "`tiller_release` in [updates] is the address that tells of the newest release, such as \
         `https://forge.example.com/api/releases/latest`: with `https://` and without a login"
    )]
    ReleaseAddress,
    #[error("a repository cannot be named {name:?}")]
    RepositoryName { name: String },
    #[error("[repository.{name}] needs `path`, the folder it is in")]
    RepositoryPathMissing { name: String },
    #[error(
        "`path` and `virtualenv` of a repository are whole paths, from `/` on: {} is none",
        path.display()
    )]
    RepositoryPathNotWhole { path: PathBuf },
    #[error("`requirements` is a file inside the repository, and {file:?} is none")]
    RepositoryRequirements { file: String },
}

impl ConfigError {
    pub fn reason(&self) -> String {
        match self {
            Self::Parse { source, .. } => source.message().to_owned(),
            other => other.to_string(),
        }
    }
}
