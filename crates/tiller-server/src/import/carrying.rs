mod broker;
mod known;
mod power;
mod repository;
mod sensors;
mod templates;
mod wled;

use std::path::Path;

use tiller_config::{ConfigFile, HostPattern};
use tiller_machine::AllowedServices;
use toml::{Table, Value};

use self::known::{Known, Takes, Told};
use super::{
    ImportError, LeftOut,
    conf::{Conf, Options, from_home, text_of},
    notifiers::{self, Notifier},
    secrets::Secrets,
};
use crate::timelapse;

const ALLOWED_SERVICES: &str = "moonraker.asvc";
const ITSELF: &str = "moonraker";
const UPDATE_MANAGER: &str = "update_manager";
const NO_SUCH_OPTION: &str = "tillerd has no such option";
const NOTHING_WITHOUT_IT: &str = "it would not work without the above";
const YES: [&str; 4] = ["1", "yes", "true", "on"];
const NO: [&str; 4] = ["0", "no", "false", "off"];
const THIS_COMPUTER: [&str; 2] = ["127.0.0.0/8", "::1"];

pub struct Carried {
    pub table: Table,
    pub left_out: Vec<LeftOut>,
    pub notifiers: Vec<Notifier>,
    pub timelapse: serde_json::Map<String, serde_json::Value>,
    pub has_the_timelapse_plugin: bool,
}

pub fn carry(conf: &Conf, data: &Path) -> Result<Carried, ImportError> {
    let (secrets, unread) = Secrets::of(conf, data)?;

    let allowed = data.join(ALLOWED_SERVICES);
    let listed_services = listed_in(&allowed)?;

    let mut carrier = Carrier {
        listed_services,
        secrets,
        table: Table::new(),
        left_out: conf.left_out.iter().cloned().chain(unread).collect(),
        notifiers: Vec::new(),
        timelapse: serde_json::Map::new(),
    };

    let (broker, others) = conf
        .sections()
        .iter()
        .partition::<Vec<_>, _>(|(section, _)| section == known::BROKER);

    for (section, options) in broker.into_iter().chain(others) {
        carrier.take(section, options);
    }

    carrier.let_somebody_in();

    if conf.section("zeroconf").is_none() {
        carrier.leave_out(
            "[zeroconf]",
            "it is not there, but tillerd announces itself on your network so that apps find it: \
             `announce = false` under [server] keeps it quiet",
        );
    }

    carrier.take_allowed_services(&allowed);

    Ok(Carried {
        table: carrier.table,
        left_out: carrier.left_out,
        notifiers: carrier.notifiers,
        timelapse: carrier.timelapse,
        has_the_timelapse_plugin: conf.section(known::TIMELAPSE).is_some(),
    })
}

struct Carrier {
    listed_services: Vec<String>,
    secrets: Secrets,
    table: Table,
    left_out: Vec<LeftOut>,
    notifiers: Vec<Notifier>,
    timelapse: serde_json::Map<String, serde_json::Value>,
}

impl Carrier {
    fn take(&mut self, section: &str, options: &Options) {
        let (kind, name) = section
            .split_once(' ')
            .map_or((section, None), |(kind, name)| (kind, Some(name.trim())));

        match (kind, name) {
            ("webcam", Some(name)) => self.take_webcam(section, name, options),
            ("power", Some(name)) => self.take_power_device(section, name, options),
            ("sensor", Some(name)) => self.take_sensor(section, name, options),
            ("wled", Some(name)) => self.take_wled(section, name, options),
            ("notifier", Some(name)) => self.take_notifier(section, name, options),
            (UPDATE_MANAGER, Some(name)) => self.take_repository(section, name, options),
            (known::TIMELAPSE, None) => self.take_timelapse(options),
            (known::BROKER, None) => self.take_broker(options),
            ("zeroconf", None) => self.take_zeroconf(options),
            ("spoolman", None) => self.take_spoolman(options),

            _ if known::OF_ITS_OWN.contains(&section) => {
                for (option, value) in options {
                    self.take_option(section, option, value);
                }
            }

            _ => self.tell_of_a_section(section, kind),
        }
    }

    fn tell_of_a_section(&mut self, section: &str, kind: &str) {
        let known = known::SECTIONS_NOT_TAKEN
            .iter()
            .find(|(unsupported, _)| *unsupported == kind);
        let why = known.map_or("tillerd has no such section", |(_, why)| *why);

        if !why.is_empty() {
            self.leave_out(format!("[{section}]"), why);
        }
    }

    fn take_option(&mut self, section: &str, option: &str, value: &str) {
        let place = place_of(section, option);
        let value = value.trim();

        if value.is_empty() {
            return;
        }

        match known::option(section, option) {
            Some(Known::Taken { table, key, takes }) => {
                self.take_value(&place, [table, key], value, takes);
            }

            Some(Known::Told(Told { unless, why })) => {
                if !is_the_usual(value, unless) {
                    self.leave_out(place, why);
                }
            }

            None => self.take_by_hand(section, option, place, value),
        }
    }

    fn take_by_hand(&mut self, section: &str, option: &str, place: String, value: &str) {
        match (section, option) {
            ("server", "host") => self.take_host(place, value),

            ("server", "use_xheaders") => {
                if truth(value) == Some(false) {
                    self.keep(
                        &place,
                        &["access", "trusted_proxies"],
                        Value::Array(Vec::new()),
                    );
                }
            }

            ("authorization", "trusted_clients") => {
                self.keep_each(&place, ["access", "trusted_networks"], value, |client| {
                    client.to_owned()
                });
            }

            ("authorization", "cors_domains") => {
                self.keep_each(&place, ["server", "allowed_origins"], value, |domain| {
                    domain.to_owned()
                });
            }

            ("authorization", "allowed_hosts") => {
                self.keep_each(&place, ["server", "allowed_hosts"], value, without_a_port);
            }

            _ => self.leave_out(place, NO_SUCH_OPTION),
        }
    }

    fn take_value(&mut self, place: &str, to: [&str; 2], value: &str, takes: Takes) {
        match takes.read(value) {
            Ok(value) => {
                self.keep(place, &to, value);
            }

            Err(why) => self.leave_out(place, why),
        }
    }

    fn take_host(&mut self, place: String, host: &str) {
        let address = match host.to_lowercase().as_str() {
            "all" => "::".to_owned(),
            "localhost" => "127.0.0.1".to_owned(),
            other => other.to_owned(),
        };

        if address.parse::<std::net::IpAddr>().is_ok() {
            self.keep(&place, &["server", "address"], Value::String(address));
        } else {
            self.leave_out(place, "tillerd listens on an address, not on a name");
        }
    }

    fn take_webcam(&mut self, section: &str, name: &str, options: &Options) {
        self.take_whole_section(
            section,
            ["webcam", name],
            options,
            known::option_of_a_webcam,
        );
    }

    fn take_spoolman(&mut self, options: &Options) {
        let mut written = Table::new();

        for (option, value) in options {
            let read = match option.as_str() {
                "server" => Ok(Value::String(value.trim().trim_end_matches('/').to_owned())),
                "sync_rate" => Takes::Number.read(value.trim()),
                _ => Err(NO_SUCH_OPTION),
            };

            match read {
                Ok(value) => drop(written.insert(option.clone(), value)),
                Err(why) => self.leave_out(place_of("spoolman", option), why),
            }
        }

        self.keep("[spoolman]", &["spoolman"], Value::Table(written));
    }

    fn take_zeroconf(&mut self, options: &Options) {
        self.keep("[zeroconf]", &["server", "announce"], Value::Boolean(true));

        for option in options.keys() {
            self.leave_out(
                place_of("zeroconf", option),
                "tillerd announces itself under the computer's own name, and not over SSDP",
            );
        }
    }

    fn take_timelapse(&mut self, options: &Options) {
        for (option, value) in options {
            let place = place_of(known::TIMELAPSE, option);
            let known = known::TIMELAPSE_NOT_TAKEN
                .iter()
                .find(|(unsupported, _)| unsupported == option);

            if let Some((_, why)) = known {
                self.leave_out(place, *why);
                continue;
            }

            match timelapse::as_a_setting(option, value.trim()) {
                Some(Ok(value)) => drop(self.timelapse.insert(option.clone(), value)),
                Some(Err(error)) => self.leave_out(place, error.to_string()),
                None => self.leave_out(place, NO_SUCH_OPTION),
            }
        }
    }

    fn take_notifier(&mut self, section: &str, name: &str, options: &Options) {
        let place = format!("[{section}]");

        match notifiers::read(name, self.notifiers.len(), options, &self.secrets) {
            Ok((notifier, not_taken)) => {
                self.notifiers.push(notifier);

                for (option, why) in not_taken {
                    self.leave_out(place_of(section, &option), why);
                }
            }

            Err(why) => self.leave_out(place, why),
        }
    }

    fn take_whole_section(
        &mut self,
        section: &str,
        to: [&str; 2],
        options: &Options,
        takes: impl Fn(&str) -> Option<Takes>,
    ) {
        if let Some(written) = self.read_whole_section(section, options, takes) {
            self.keep(&format!("[{section}]"), &to, Value::Table(written));
        }
    }

    fn read_whole_section(
        &mut self,
        section: &str,
        options: &Options,
        takes: impl Fn(&str) -> Option<Takes>,
    ) -> Option<Table> {
        let mut written = Table::new();

        for (option, value) in options {
            if value.trim().is_empty() {
                continue;
            }

            let place = place_of(section, option);
            let Some(takes) = takes(option) else {
                self.leave_out(place, NO_SUCH_OPTION);
                continue;
            };
            let value = match takes {
                Takes::Template => self.secrets.put_into(value.trim()).map_err(|no| no.why()),
                _ => Ok(value.trim().to_owned()),
            };

            match value.and_then(|value| takes.read(&value).map_err(str::to_owned)) {
                Ok(value) => drop(written.insert(option.clone(), value)),

                Err(why) => {
                    self.leave_out(place, why);

                    if takes == Takes::Template {
                        self.leave_out(format!("[{section}]"), NOTHING_WITHOUT_IT);

                        return None;
                    }
                }
            }
        }

        Some(written)
    }

    fn let_somebody_in(&mut self) {
        let is_somebody_trusted = self
            .table
            .get("access")
            .and_then(|access| access.get("trusted_networks"))
            .is_some();

        if is_somebody_trusted {
            return;
        }

        self.keep(
            "[authorization] trusted_clients",
            &["access", "trusted_networks"],
            THIS_COMPUTER
                .map(|network| Value::String(network.to_owned()))
                .to_vec()
                .into(),
        );
        self.leave_out(
            "[authorization] trusted_clients",
            "nobody was trusted without a login, so only this computer is: add your user from here before you come from elsewhere",
        );
    }

    fn take_allowed_services(&mut self, path: &Path) {
        let by_itself = AllowedServices::default();
        let named = self
            .listed_services
            .iter()
            .filter(|name| by_itself.kind_of(name).is_none() && *name != ITSELF)
            .cloned()
            .collect::<Vec<_>>();

        if !named.is_empty() {
            self.keep_each(
                &path.display().to_string(),
                ["machine", "services"],
                &named.join("\n"),
                str::to_owned,
            );
        }
    }

    fn keep_each(
        &mut self,
        place: &str,
        [table, key]: [&str; 2],
        values: &str,
        fitted: impl Fn(&str) -> String,
    ) {
        for value in values
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            let mut list = self
                .table
                .get(table)
                .and_then(|table| table.get(key))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            list.push(Value::String(fitted(value)));
            self.keep(place, &[table, key], Value::Array(list));
        }
    }

    fn keep(&mut self, place: &str, to: &[&str], value: Value) -> bool {
        let with_it = with(self.table.clone(), to, value);

        match refusal_of(&with_it) {
            None => {
                self.table = with_it;
                true
            }

            Some(why) => {
                self.leave_out(place, why);
                false
            }
        }
    }

    fn leave_out(&mut self, place: impl Into<String>, why: impl Into<String>) {
        self.left_out.push(LeftOut::new(place, why));
    }
}

fn listed_in(path: &Path) -> Result<Vec<String>, ImportError> {
    if !path.is_file() {
        return Ok(Vec::new());
    }

    Ok(text_of(path)?
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.starts_with('#'))
        .map(str::to_owned)
        .collect())
}

fn with(mut table: Table, to: &[&str], value: Value) -> Table {
    let Some((first, rest)) = to.split_first() else {
        return table;
    };

    if rest.is_empty() {
        table.insert((*first).to_owned(), value);
    } else {
        let below = match table.remove(*first) {
            Some(Value::Table(below)) => below,
            _ => Table::new(),
        };

        table.insert((*first).to_owned(), Value::Table(with(below, rest, value)));
    }

    table
}

fn refusal_of(table: &Table) -> Option<String> {
    match toml::to_string(table) {
        Ok(text) => ConfigFile::read(Path::new(""), &text)
            .err()
            .map(|error| error.reason()),
        Err(error) => Some(error.to_string()),
    }
}

fn place_of(section: &str, option: &str) -> String {
    format!("[{section}] {option}")
}

fn truth(value: &str) -> Option<bool> {
    let value = value.to_lowercase();

    if YES.contains(&value.as_str()) {
        Some(true)
    } else if NO.contains(&value.as_str()) {
        Some(false)
    } else {
        None
    }
}

fn is_the_usual(value: &str, usual: &str) -> bool {
    value.eq_ignore_ascii_case(usual) || truth(value).is_some() && truth(value) == truth(usual)
}

fn without_a_port(host: &str) -> String {
    if HostPattern::try_from(host.to_owned()).is_ok() {
        return host.to_owned();
    }

    host.rsplit_once(':')
        .map_or(host, |(name, _)| name)
        .to_owned()
}

impl Takes {
    fn read(self, value: &str) -> Result<Value, &'static str> {
        match self {
            Self::Text | Self::Template => Ok(Value::String(value.to_owned())),
            Self::Place => Ok(Value::String(from_home(value).display().to_string())),
            Self::Truth => truth(value)
                .map(Value::Boolean)
                .ok_or("it says neither yes nor no"),
            Self::OnOrOff => truth(value)
                .map(|is_on| Value::String(if is_on { "on" } else { "off" }.to_owned()))
                .ok_or("it says neither on nor off"),
            Self::Number => match value.parse::<i64>() {
                Ok(whole) => Ok(Value::Integer(whole)),
                Err(_) => value
                    .parse::<f64>()
                    .ok()
                    .filter(|number| number.is_finite())
                    .map(Value::Float)
                    .ok_or("it is not a number"),
            },
            Self::Lines => Ok(value
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(|line| Value::String(line.to_owned()))
                .collect::<Vec<_>>()
                .into()),
        }
    }
}

#[cfg(test)]
mod tests;
