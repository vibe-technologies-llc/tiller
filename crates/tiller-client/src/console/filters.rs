use super::{ConsoleEntry, ConsoleKind};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ConsoleFilter {
    Temperatures,
    Echoes,
    Presses,
    AllButErrors,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConsoleFilters {
    is_on: [bool; ConsoleFilter::ALL.len()],
}

impl ConsoleFilter {
    pub const ALL: [Self; 4] = [
        Self::Temperatures,
        Self::Echoes,
        Self::Presses,
        Self::AllButErrors,
    ];

    pub const TITLE: &str = "Filters";

    pub fn label(self) -> &'static str {
        match self {
            Self::Temperatures => "Hide temperatures",
            Self::Echoes => "Hide echoes",
            Self::Presses => "Hide button presses",
            Self::AllButErrors => "Errors only",
        }
    }

    pub fn about(self) -> Option<&'static str> {
        match self {
            Self::Presses => Some(
                "Button presses from before this app was opened, or from other apps, may still \
                 show.",
            ),
            Self::Temperatures | Self::Echoes | Self::AllButErrors => None,
        }
    }

    fn place(self) -> usize {
        match self {
            Self::Temperatures => 0,
            Self::Echoes => 1,
            Self::Presses => 2,
            Self::AllButErrors => 3,
        }
    }

    fn hides(self, entry: &ConsoleEntry) -> bool {
        match self {
            Self::Temperatures => entry.is_about_temperatures(),
            Self::Echoes => entry.kind == ConsoleKind::Echo,
            Self::Presses => entry.is_pressed,
            Self::AllButErrors => !entry.is_an_error(),
        }
    }
}

impl ConsoleFilters {
    pub fn is_on(self, filter: ConsoleFilter) -> bool {
        self.is_on[filter.place()]
    }

    pub fn turn(&mut self, filter: ConsoleFilter, is_on: bool) {
        self.is_on[filter.place()] = is_on;
    }

    pub fn show(self, entry: &ConsoleEntry) -> bool {
        !ConsoleFilter::ALL
            .into_iter()
            .any(|filter| self.is_on(filter) && filter.hides(entry))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn left(filter: ConsoleFilter) -> Vec<String> {
        let mut filters = ConsoleFilters::default();

        filters.turn(filter, true);

        let mut pressed = ConsoleEntry::example(9, Duration::ZERO, "> G28 X");

        pressed.is_pressed = true;

        [
            "> G28",
            "> M105",
            "T:20.0 /0.0",
            "echo: purging",
            "// Klipper state: Ready",
            "!! Must home axis first",
        ]
        .into_iter()
        .map(|said| ConsoleEntry::example(0, Duration::ZERO, said))
        .chain([pressed])
        .filter(|entry| filters.show(entry))
        .map(|entry| entry.text)
        .collect()
    }

    #[test]
    fn a_filter_hides_its_own_kind_of_line_and_no_other() {
        let [home, asked, report, echo, state, refusal, pressed] = [
            "G28",
            "M105",
            "T:20.0 /0.0",
            "echo: purging",
            "Klipper state: Ready",
            "Must home axis first",
            "G28 X",
        ];

        assert_eq!(
            left(ConsoleFilter::Temperatures),
            [home, echo, state, refusal, pressed]
        );
        assert_eq!(
            left(ConsoleFilter::Echoes),
            [home, asked, report, state, refusal, pressed]
        );
        assert_eq!(
            left(ConsoleFilter::Presses),
            [home, asked, report, echo, state, refusal]
        );
        assert_eq!(left(ConsoleFilter::AllButErrors), [refusal]);
    }
}
