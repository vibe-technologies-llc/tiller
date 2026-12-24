use super::{Carrier, known};
use crate::import::conf::Options;

const BUILT: [&str; 5] = [
    "gpio",
    "klipper_device",
    "tasmota",
    "shelly",
    "homeassistant",
];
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

            Some("mqtt") => "MQTT is not built into tillerd yet".to_owned(),
            Some(other) => format!("devices of the type {other} are not built into tillerd"),
            None => "it names no type".to_owned(),
        };

        self.leave_out(format!("[{section}]"), why);
    }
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
