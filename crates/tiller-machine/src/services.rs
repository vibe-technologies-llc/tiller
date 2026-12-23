use std::fmt::{self, Display, Formatter};

pub const SUFFIX: &str = ".service";
pub const KLIPPER_PATTERN: &str = "klipper*.service";
pub const WEBCAM_STREAMERS: [&str; 7] = [
    "camera-streamer",
    "crowsnest",
    "go2rtc",
    "mediamtx",
    "mjpg-streamer",
    "ustreamer",
    "webcamd",
];

const KLIPPER: &str = "klipper";
const KLIPPER_ON_THE_HOST: &str = "klipper_mcu";
const WHAT_MOONRAKER_CALLS_ITSELF: &str = "moonraker";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
}

impl Display for ServiceAction {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Restart => "restart",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerAction {
    ShutDown,
    Reboot,
}

impl PowerAction {
    pub fn as_moonraker_says(self) -> &'static str {
        match self {
            Self::ShutDown => "shutdown",
            Self::Reboot => "reboot",
        }
    }
}

impl Display for PowerAction {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ShutDown => "shut this computer down",
            Self::Reboot => "restart this computer",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceKind {
    Klipper,
    Ours,
    Webcam,
    Named,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    pub kind: ServiceKind,
}

impl Service {
    pub fn serves_every_klipper(&self) -> bool {
        self.name == KLIPPER_ON_THE_HOST
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Service(ServiceAction, Service),
    Power(PowerAction),
}

impl Display for Deed {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Service(action, service) => write!(formatter, "{action} {}", service.name),
            Self::Power(action) => write!(formatter, "{action}"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AllowedServices {
    ours: Option<String>,
    named: Vec<String>,
}

impl AllowedServices {
    pub fn new(ours: Option<String>, named: Vec<String>) -> Self {
        Self { ours, named }
    }

    pub fn ours(&self) -> Option<&str> {
        self.ours.as_deref()
    }

    pub fn kind_of(&self, name: &str) -> Option<ServiceKind> {
        if self.ours() == Some(name) {
            Some(ServiceKind::Ours)
        } else if is_klippers(name) {
            Some(ServiceKind::Klipper)
        } else if WEBCAM_STREAMERS.contains(&name) {
            Some(ServiceKind::Webcam)
        } else if self.named.iter().any(|named| named == name) {
            Some(ServiceKind::Named)
        } else {
            None
        }
    }

    pub fn meant_by<'a>(&'a self, asked: &'a str) -> &'a str {
        let asked = asked.strip_suffix(SUFFIX).unwrap_or(asked);

        match self.ours() {
            Some(ours) if asked == WHAT_MOONRAKER_CALLS_ITSELF => ours,
            _ => asked,
        }
    }

    pub fn known_units(&self) -> Vec<String> {
        [KLIPPER, KLIPPER_ON_THE_HOST]
            .into_iter()
            .chain(WEBCAM_STREAMERS)
            .chain(self.ours())
            .chain(self.named.iter().map(String::as_str))
            .map(|name| format!("{name}{SUFFIX}"))
            .collect()
    }
}

fn is_klippers(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(KLIPPER) else {
        return false;
    };
    let begins_an_instance = |sign: char| matches!(sign, '-' | '_') || sign.is_ascii_digit();

    rest.is_empty()
        || rest.starts_with(begins_an_instance)
            && rest
                .chars()
                .all(|sign| begins_an_instance(sign) || sign.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: &str = include_str!("../../../packaging/tillerd.rules");

    fn allowed() -> AllowedServices {
        AllowedServices::new(
            Some("tillerd@pi".to_owned()),
            vec!["KlipperScreen".to_owned()],
        )
    }

    #[test]
    fn klipper_the_streamers_ourselves_and_what_the_owner_named_are_allowed() {
        let kind = |name| allowed().kind_of(name);

        for name in [
            "klipper",
            "klipper-1",
            "klipper_2",
            "klipper3",
            "klipper-voron",
            "klipper_mcu",
        ] {
            assert_eq!(kind(name), Some(ServiceKind::Klipper), "{name}");
        }

        assert_eq!(kind("tillerd@pi"), Some(ServiceKind::Ours));
        assert_eq!(kind("crowsnest"), Some(ServiceKind::Webcam));
        assert_eq!(kind("KlipperScreen"), Some(ServiceKind::Named));
    }

    #[test]
    fn nothing_else_is_allowed() {
        for name in [
            "",
            "ssh",
            "klippers",
            "klipper*",
            "klipper-1.socket",
            "klipper -x",
            "klipper@pi",
            "tillerd@root",
            "tillerd",
            "KLIPPER",
            "../klipper",
            "klipper-1\n",
        ] {
            assert_eq!(allowed().kind_of(name), None, "{name:?}");
        }
    }

    #[test]
    fn moonraker_means_ourselves() {
        assert_eq!(allowed().meant_by("moonraker"), "tillerd@pi");
        assert_eq!(allowed().meant_by("klipper.service"), "klipper");
        assert_eq!(
            AllowedServices::default().meant_by("moonraker"),
            "moonraker"
        );
    }

    #[test]
    fn the_polkit_rule_knows_the_same_services() {
        for streamer in WEBCAM_STREAMERS {
            assert!(RULE.contains(&format!("\"{streamer}\"")), "{streamer}");
        }

        assert!(RULE.contains(r"/^klipper([-_0-9][-_0-9A-Za-z]*)?$/"));
    }
}
