use super::{Carrier, NO_SUCH_OPTION, known, place_of};
use crate::import::conf::Options;

const OVER_THE_NETWORK: &str = "http";
const SAID_BY_THE_WLED: &str = "the WLED says that itself";
const KNOWN_WITHOUT_SAYING: [&str; 2] = ["type", "protocol"];

impl Carrier {
    pub(super) fn take_wled(&mut self, section: &str, name: &str, options: &Options) {
        let whole = format!("[{section}]");
        let is_elsewhere = KNOWN_WITHOUT_SAYING.iter().any(|option| {
            options
                .get(*option)
                .is_some_and(|value| value.trim().to_lowercase() != OVER_THE_NETWORK)
        });

        if is_elsewhere {
            self.leave_out(
                whole,
                "tillerd speaks to a WLED over HTTP in the network alone",
            );
            return;
        }

        let Some(address) = options.get("address").map(|address| address.trim()) else {
            self.leave_out(whole, "it has no `address`");
            return;
        };
        let address = match options.get("port").map(|port| port.trim()) {
            Some(port) if port != "80" => format!("{address}:{port}"),
            _ => address.to_owned(),
        };

        let mut kept = Options::from([("address".to_owned(), address)]);

        for (option, value) in options {
            match option.as_str() {
                "type" | "protocol" | "address" | "port" => {}

                "initial_preset" if value.trim().starts_with('-') => {}

                "initial_preset" | "initial_red" | "initial_green" | "initial_blue"
                | "initial_white" => drop(kept.insert(option.clone(), value.clone())),

                "chain_count" | "color_order" => {
                    self.leave_out(place_of(section, option), SAID_BY_THE_WLED);
                }

                _ => self.leave_out(place_of(section, option), NO_SUCH_OPTION),
            }
        }

        self.take_whole_section(section, ["wled", name], &kept, known::option_of_a_wled);
    }
}
