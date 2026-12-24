use std::path::Path;

use uuid::{Uuid, uuid};

const USUAL_PORT: u16 = 7125;
const LONGEST_LABEL: usize = 63;
const OURS: Uuid = uuid!("1b0d5f0e-6c0f-4b57-9d3a-2f6a7c1e84d5");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub instance: String,
    pub host: String,
    pub uuid: Uuid,
}

impl Identity {
    pub fn of(
        host_name: Option<&str>,
        machine_id: Option<&str>,
        data: Option<&Path>,
        port: u16,
    ) -> Self {
        let host_name = host_name
            .and_then(|name| name.split('.').next())
            .unwrap_or_default();
        let shown = host_name
            .chars()
            .filter(|sign| !sign.is_control())
            .collect::<String>();
        let label = label_of(host_name);

        let number = (port != USUAL_PORT).then(|| port.to_string());
        let ours = |divider: &str, name: &'static str| match &number {
            Some(number) => format!("{name}{divider}{number}"),
            None => name.to_owned(),
        };
        let named = |ours: String, divider: &str, host: &str| {
            if host.is_empty() {
                ours
            } else {
                cut(format!("{ours}{divider}{host}"))
            }
        };

        let place = format!(
            "{}\n{}",
            machine_id.unwrap_or(host_name),
            data.unwrap_or(Path::new("")).display()
        );

        Self {
            instance: named(ours(" ", "Tiller"), " @ ", &shown),
            host: format!(
                "{}.local.",
                named(ours("-", "tiller"), "-", &label).trim_end_matches('-')
            ),
            uuid: Uuid::new_v5(&OURS, place.as_bytes()),
        }
    }
}

fn label_of(host_name: &str) -> String {
    let label = host_name
        .chars()
        .map(|sign| {
            if sign.is_ascii_alphanumeric() {
                sign.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>();

    label.trim_matches('-').to_owned()
}

fn cut(mut label: String) -> String {
    label.truncate(label.floor_char_boundary(LONGEST_LABEL));
    label
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(host_name: Option<&str>, data: &str, port: u16) -> Identity {
        Identity::of(
            host_name,
            Some("0123456789abcdef"),
            Some(Path::new(data)),
            port,
        )
    }

    #[test]
    fn two_printers_of_one_host_share_neither_name_nor_uuid() {
        let one = identity(Some("voron.lan"), "/home/pi/printer_data", 7125);
        let other = identity(Some("voron.lan"), "/home/pi/printer_2_data", 7126);

        assert_eq!(one.instance, "Tiller @ voron");
        assert_eq!(one.host, "tiller-voron.local.");
        assert_eq!(other.instance, "Tiller 7126 @ voron");
        assert_eq!(other.host, "tiller-7126-voron.local.");
        assert_ne!(one.uuid, other.uuid);
        assert_eq!(
            one,
            identity(Some("voron.lan"), "/home/pi/printer_data", 7125)
        );
    }

    #[test]
    fn nothing_of_the_folder_or_the_machine_is_told() {
        let identity = identity(Some("voron"), "/home/somebody/printer_data", 7125);

        let told = format!("{identity:?}");

        assert!(!told.contains("somebody"));
        assert!(!told.contains("0123456789abcdef"));
    }

    #[test]
    fn every_host_name_makes_a_label() {
        let long = "ü".repeat(200);
        let dashed = "a-".repeat(100);

        for host_name in [
            None,
            Some(""),
            Some("ein drucker_"),
            Some(long.as_str()),
            Some(dashed.as_str()),
        ] {
            let identity = identity(host_name, "", 65535);
            let label = identity.host.strip_suffix(".local.").unwrap();

            assert!(identity.instance.len() <= LONGEST_LABEL);
            assert!(label.len() <= LONGEST_LABEL);
            assert!(
                label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            );
            assert!(!label.ends_with('-'));
        }
    }
}
