use toml::Value;

use super::{
    Carrier, NOTHING_WITHOUT_IT, known, place_of,
    templates::{fixed_text, payload_that_switches, where_the_state_is},
};
use crate::{import::conf::Options, power::Switch};

const BUILT: [&str; 5] = [
    "gpio",
    "klipper_device",
    "tasmota",
    "shelly",
    "homeassistant",
];
const OVER_MQTT: &str = "mqtt";
const COMMAND: &str = "command_payload";
const STATE: &str = "state_response_template";
const QUERY: &str = "query_payload";
const COMMAND_NOT_READ: &str = "tillerd does not run its template: write what is sent as \
                                `payload_on` and `payload_off` (docs/power.md)";
const STATE_NOT_READ: &str = "tillerd does not run its template: name the place of the state in \
                              the answer as `status_key` (docs/power.md)";
const QUERY_NOT_READ: &str = "tillerd does not run its template: write the text itself";
const COMMAND_MEANS_THE_OPPOSITE: &str =
    "it says off to switch on, so tillerd could not tell what the device says of itself";
const PORT_IN_THE_ADDRESS: [&str; 2] = ["tasmota", "shelly"];
const OLDER_NAMES: [(&str, &str); 2] = [
    ("bound_service", "bound_services"),
    ("on_when_upload_queued", "on_when_job_queued"),
];

impl Carrier {
    pub(super) fn take_power_device(&mut self, section: &str, name: &str, options: &Options) {
        let kind = options.get("type").map(|kind| kind.trim().to_lowercase());

        let why = match kind.as_deref() {
            Some(built) if BUILT.contains(&built) => {
                let options = as_we_name_them(built, options);

                self.take_whole_section(
                    section,
                    ["power", name],
                    &options,
                    known::option_of_a_power_device,
                );

                return;
            }

            Some("http") => {
                "its answers are read by a template, which tillerd does not run: write it anew \
                 with `status_key` (docs/power.md)"
                    .to_owned()
            }

            Some(OVER_MQTT) => {
                let options = as_we_name_them(OVER_MQTT, options);

                self.take_power_device_over_mqtt(section, name, options);

                return;
            }

            Some(other) => format!("devices of the type {other} are not built into tillerd"),
            None => "it names no type".to_owned(),
        };

        self.leave_out(format!("[{section}]"), why);
    }

    fn take_power_device_over_mqtt(&mut self, section: &str, name: &str, mut options: Options) {
        let [command, state, query] =
            [COMMAND, STATE, QUERY].map(|option| options.remove(option).unwrap_or_default());

        if !options.contains_key("query_topic") {
            options.remove("query_after_command");
        }

        let read = read_payloads(&command)
            .and_then(|payloads| Ok((payloads, read_place_of_the_state(&state)?)))
            .and_then(|read| {
                let query = fixed_text(&query).ok_or((QUERY, QUERY_NOT_READ))?;

                Ok((read, query))
            });

        let (([payload_on, payload_off], status_key), query) = match read {
            Ok(read) => read,

            Err((option, why)) => {
                self.leave_out(place_of(section, option), why);
                self.leave_out(format!("[{section}]"), NOTHING_WITHOUT_IT);

                return;
            }
        };

        let Some(mut written) =
            self.read_whole_section(section, &options, known::option_of_a_power_device)
        else {
            return;
        };

        let query = options.contains_key("query_topic").then_some(query);

        for (key, text) in [
            ("payload_on", Some(payload_on)),
            ("payload_off", Some(payload_off)),
            ("status_key", status_key),
            (QUERY, query.filter(|query| !query.is_empty())),
        ] {
            if let Some(text) = text {
                written.insert(key.to_owned(), Value::String(text));
            }
        }

        self.keep(
            &format!("[{section}]"),
            &["power", name],
            Value::Table(written),
        );
    }
}

type Unread = (&'static str, &'static str);

fn read_payloads(template: &str) -> Result<[String; 2], Unread> {
    let payload = |to| {
        payload_that_switches(template, to)
            .filter(|payload| !payload.is_empty())
            .ok_or((COMMAND, COMMAND_NOT_READ))
    };

    let payloads = [payload(Switch::On)?, payload(Switch::Off)?];
    let means_the_opposite = payloads[0].eq_ignore_ascii_case(&Switch::Off.to_string())
        || payloads[1].eq_ignore_ascii_case(&Switch::On.to_string());

    if means_the_opposite {
        Err((COMMAND, COMMAND_MEANS_THE_OPPOSITE))
    } else {
        Ok(payloads)
    }
}

fn read_place_of_the_state(template: &str) -> Result<Option<String>, Unread> {
    if template.trim().is_empty() {
        return Ok(None);
    }

    where_the_state_is(template)
        .map(|reading| reading.path)
        .ok_or((STATE, STATE_NOT_READ))
}

fn as_we_name_them(kind: &str, options: &Options) -> Options {
    let mut ours = options.clone();

    ours.insert("type".to_owned(), kind.to_owned());

    for (older, now) in OLDER_NAMES {
        if let Some(value) = ours.remove(older) {
            ours.entry(now.to_owned()).or_insert(value);
        }
    }

    if PORT_IN_THE_ADDRESS.contains(&kind)
        && let Some(port) = ours.remove("port")
        && let Some(address) = ours.get_mut("address")
        && !address.contains(':')
    {
        address.push(':');
        address.push_str(port.trim());
    }

    ours
}
