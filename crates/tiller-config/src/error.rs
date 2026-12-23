use std::{io, path::PathBuf};

use thiserror::Error;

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
        source: toml::de::Error,
    },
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
}
