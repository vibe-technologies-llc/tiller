use std::time::Duration;

const LONGEST_FAREWELL: Duration = Duration::from_mins(2);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Parting {
    Reboot,
    ShutDown,
    ServerRestart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Farewell {
    pub parting: Parting,
    since: Duration,
}

impl Parting {
    pub fn headline(self, printer_name: &str, is_gone: bool) -> String {
        match self {
            Self::Reboot => format!("The computer of {printer_name} is restarting"),
            Self::ShutDown if is_gone => format!("The computer of {printer_name} is switched off"),
            Self::ShutDown => format!("The computer of {printer_name} is switching off"),
            Self::ServerRestart => format!("The server of {printer_name} is restarting"),
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Self::Reboot => {
                "That takes a minute or two. The app connects again by itself as soon as it is up."
            }

            Self::ShutDown => {
                "Somebody has to switch it on by hand. The app connects again by itself then."
            }

            Self::ServerRestart => {
                "That takes a few seconds. The app connects again by itself as soon as it is up."
            }
        }
    }
}

impl Farewell {
    pub fn said(parting: Parting, now: Duration) -> Self {
        Self {
            parting,
            since: now,
        }
    }

    pub fn came_to_nothing(self, now: Duration) -> bool {
        now >= self.since + LONGEST_FAREWELL
    }
}
