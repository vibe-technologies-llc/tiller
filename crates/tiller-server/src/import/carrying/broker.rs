use std::fs;

use toml::Value;

use super::{Carrier, known, place_of, truth};
use crate::import::conf::{Options, from_home};

const USUAL_PORT: i64 = 1883;
const OUR_PROTOCOL: &str = "v3.1.1";
const API: &str = "enable_moonraker_api";
const PASSWORD: &str = "password";
const PASSWORD_FILE: &str = "password_file";
const PROTOCOL: &str = "mqtt_protocol";
const USER: &str = "username";

impl Carrier {
    pub(super) fn take_broker(&mut self, options: &Options) {
        let place = |option| place_of(known::BROKER, option);
        let mut options = options.clone();

        let password_file = options
            .remove(PASSWORD_FILE)
            .filter(|path| !path.is_empty() && !options.contains_key(PASSWORD));
        let protocol = options.remove(PROTOCOL);
        let api = options.remove(API);

        if protocol.is_some_and(|protocol| !protocol.eq_ignore_ascii_case(OUR_PROTOCOL)) {
            self.leave_out(
                place(PROTOCOL),
                "tillerd speaks 3.1.1 alone, which about every broker takes",
            );
        }

        if api.is_none_or(|api| truth(&api) != Some(false)) {
            self.leave_out(
                place(API),
                "whoever may write to the broker could then move and heat the printer, so it is \
                 off: turn it on with `api_user` or `api_methods` beside it (docs/mqtt.md)",
            );
        }

        let Some(mut written) =
            self.read_whole_section(known::BROKER, &options, known::option_of_the_broker)
        else {
            return;
        };

        written.entry("port").or_insert(Value::Integer(USUAL_PORT));

        if let Some(path) = password_file {
            match fs::read_to_string(from_home(&path)) {
                Ok(password) => drop(written.insert(
                    PASSWORD.to_owned(),
                    Value::String(password.trim().to_owned()),
                )),

                Err(error) => self.leave_out(
                    place(PASSWORD_FILE),
                    format!("it cannot be read, so write `password` yourself: {error}"),
                ),
            }
        }

        if !written.contains_key(USER) && written.remove(PASSWORD).is_some() {
            self.leave_out(
                place(PASSWORD),
                "without `username` Moonraker never sent it either",
            );
        }

        self.keep("[mqtt]", &[known::BROKER], Value::Table(written));
    }
}
