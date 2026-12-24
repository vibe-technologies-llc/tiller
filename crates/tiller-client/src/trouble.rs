use std::time::Duration;

use crate::{Icon, Parting, Phase, Session, Summary, Tone, format};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Reaching,
    Missed,
    Up,
    Closed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Reaching,
    Away,
    Parted { parting: Parting, is_gone: bool },
    Klipper(Summary),
}

impl Session {
    pub fn trouble_with_klipper(&self) -> Option<Summary> {
        let summary = self.summary();

        (summary.is_trouble && self.phase() != Phase::Opening).then_some(summary)
    }
}

impl Trouble {
    pub const TRY_NOW: &str = "Try now";
    pub const ALREADY_TRYING: &str = "Already trying";

    pub fn over(line: Line, session: &Session) -> Option<Self> {
        Self::between(
            line,
            session.computer().parting(),
            session.trouble_with_klipper(),
        )
    }

    fn between(
        line: Line,
        parting: Option<Parting>,
        with_klipper: Option<Summary>,
    ) -> Option<Self> {
        if let Some(parting) = parting.filter(|_| line != Line::Closed) {
            return Some(Self::Parted {
                parting,
                is_gone: line != Line::Up,
            });
        }

        match line {
            Line::Reaching => Some(Self::Reaching),
            Line::Missed => Some(Self::Away),
            Line::Up => with_klipper.map(Self::Klipper),
            Line::Closed => None,
        }
    }

    pub fn tone(&self) -> Tone {
        match self {
            Self::Reaching => Tone::Quiet,
            Self::Away | Self::Parted { .. } => Tone::Warning,
            Self::Klipper(summary) => summary.tone,
        }
    }

    pub fn icon(&self) -> Icon {
        match self {
            Self::Away
            | Self::Parted {
                parting: Parting::ShutDown,
                ..
            } => Icon::Unplugged,
            Self::Klipper(summary) if summary.tone == Tone::Danger => Icon::Warning,
            Self::Reaching | Self::Parted { .. } | Self::Klipper(_) => Icon::Waiting,
        }
    }

    pub fn headline(&self, printer_name: &str) -> String {
        match self {
            Self::Reaching => format!("Connecting to {printer_name}"),
            Self::Away => format!("No connection to {printer_name}"),
            Self::Parted { parting, is_gone } => parting.headline(printer_name, *is_gone),
            Self::Klipper(summary) => summary.headline.to_owned(),
        }
    }

    pub fn next_attempt(until: Option<Duration>, now: Duration) -> String {
        let Some(until) = until else {
            return "Trying again now.".to_owned();
        };

        let wait = until.saturating_sub(now).as_secs_f64().ceil();
        let wait = Duration::try_from_secs_f64(wait).unwrap_or_default();

        format!("Trying again in {}.", format::duration(wait))
    }

    pub fn age_of_what_is_shown(old_since: Duration, now: Duration) -> String {
        format!(
            "Temperatures and job are as they were {}.",
            format::relative(old_since, now)
        )
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::calls::server::ClientKind;

    use super::*;
    use crate::SessionOptions;

    fn summary(tone: Tone) -> Summary {
        Summary {
            tone,
            headline: "Klipper has shut down",
            words: String::new(),
            advice: "",
            remedies: &[],
            is_trouble: true,
        }
    }

    #[test]
    fn a_line_that_is_down_is_told_before_what_klipper_last_said() {
        let with_klipper = || Some(summary(Tone::Danger));

        assert_eq!(
            Trouble::between(Line::Reaching, None, with_klipper()),
            Some(Trouble::Reaching)
        );
        assert_eq!(
            Trouble::between(Line::Missed, None, with_klipper()),
            Some(Trouble::Away)
        );
        assert_eq!(
            Trouble::between(Line::Up, None, with_klipper()),
            with_klipper().map(Trouble::Klipper)
        );
        assert_eq!(Trouble::between(Line::Up, None, None), None);
        assert_eq!(Trouble::between(Line::Closed, None, with_klipper()), None);
    }

    #[test]
    fn a_computer_that_was_told_to_go_is_not_a_printer_that_is_lost() {
        let over = |line| Trouble::between(line, Some(Parting::ShutDown), None).unwrap();

        assert_eq!(
            over(Line::Up).headline("shed"),
            "The computer of shed is switching off"
        );

        for line in [Line::Missed, Line::Reaching] {
            assert_eq!(
                over(line).headline("shed"),
                "The computer of shed is switched off"
            );
        }

        assert_eq!(
            Trouble::between(Line::Closed, Some(Parting::ShutDown), None),
            None
        );
    }

    #[test]
    fn a_session_that_is_only_opening_is_no_trouble_yet() {
        let mut session = Session::new(SessionOptions::new("test", "1", ClientKind::Web));

        assert!(session.trouble_with_klipper().is_some());

        session.opened(Duration::ZERO);

        assert_eq!(session.phase(), Phase::Opening);
        assert_eq!(session.trouble_with_klipper(), None);
    }

    #[test]
    fn a_banner_names_the_printer_or_says_what_klipper_is() {
        let shut_down = Trouble::Klipper(summary(Tone::Danger));
        let starting = Trouble::Klipper(summary(Tone::Warning));

        assert_eq!(Trouble::Reaching.headline("shed"), "Connecting to shed");
        assert_eq!(Trouble::Away.headline("shed"), "No connection to shed");
        assert_eq!(shut_down.headline("shed"), "Klipper has shut down");
        assert_eq!(shut_down.icon(), Icon::Warning);
        assert_eq!(starting.icon(), Icon::Waiting);
    }

    #[test]
    fn the_wait_is_rounded_up_so_it_never_says_zero_too_early() {
        let now = Duration::from_millis(10_000);
        let after = |millis| Trouble::next_attempt(Some(now + Duration::from_millis(millis)), now);

        assert_eq!(after(4_001), "Trying again in 5 s.");
        assert_eq!(after(1), "Trying again in 1 s.");
        assert_eq!(after(0), "Trying again in 0 s.");
        assert_eq!(Trouble::next_attempt(None, now), "Trying again now.");
    }

    #[test]
    fn what_is_old_says_since_when() {
        let told = Trouble::age_of_what_is_shown(Duration::ZERO, Duration::from_secs(1));

        assert_eq!(told, "Temperatures and job are as they were just now.");
    }
}
