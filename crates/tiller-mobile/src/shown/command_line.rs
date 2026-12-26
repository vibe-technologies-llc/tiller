use tiller_client::{CommandLine, Completion, ConsoleFilter, ConsoleFilters};

use super::common::counted;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownCommandLine {
    pub label: String,
    pub placeholder: String,
    pub send_label: String,
    pub suggestions_label: String,
    pub text: String,
    pub cursor: u32,
    pub completions: Vec<ShownCompletion>,
    pub reached: Option<u32>,
    pub spoken: Option<String>,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownCompletion {
    pub before: String,
    pub found: String,
    pub after: String,
    pub words: String,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterConsoleFilter {
    Temperatures,
    Echoes,
    Presses,
    AllButErrors,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownConsoleSwitch {
    pub filter: PrinterConsoleFilter,
    pub label: String,
    pub about: Option<String>,
    pub is_on: bool,
}

impl ShownCommandLine {
    pub(crate) fn of(line: &CommandLine, refused: Option<String>) -> Self {
        Self {
            label: CommandLine::LABEL.to_owned(),
            placeholder: CommandLine::PLACEHOLDER.to_owned(),
            send_label: CommandLine::SEND.to_owned(),
            suggestions_label: CommandLine::SUGGESTIONS.to_owned(),
            text: line.text().to_owned(),
            cursor: units_before(line.text(), line.cursor()),
            completions: line.completions().iter().map(Into::into).collect(),
            reached: line.reached().map(counted),
            spoken: line.in_words(),
            refused,
        }
    }
}

impl From<&Completion> for ShownCompletion {
    fn from(completion: &Completion) -> Self {
        let [before, found, after] = completion.around_the_found().map(str::to_owned);

        Self {
            before,
            found,
            after,
            words: completion.words.clone(),
        }
    }
}

impl From<PrinterConsoleFilter> for ConsoleFilter {
    fn from(filter: PrinterConsoleFilter) -> Self {
        match filter {
            PrinterConsoleFilter::Temperatures => Self::Temperatures,
            PrinterConsoleFilter::Echoes => Self::Echoes,
            PrinterConsoleFilter::Presses => Self::Presses,
            PrinterConsoleFilter::AllButErrors => Self::AllButErrors,
        }
    }
}

impl From<ConsoleFilter> for PrinterConsoleFilter {
    fn from(filter: ConsoleFilter) -> Self {
        match filter {
            ConsoleFilter::Temperatures => Self::Temperatures,
            ConsoleFilter::Echoes => Self::Echoes,
            ConsoleFilter::Presses => Self::Presses,
            ConsoleFilter::AllButErrors => Self::AllButErrors,
        }
    }
}

impl ShownConsoleSwitch {
    pub(crate) fn all(filters: ConsoleFilters) -> Vec<Self> {
        ConsoleFilter::ALL
            .map(|filter| Self {
                filter: filter.into(),
                label: filter.label().to_owned(),
                about: filter.about().map(str::to_owned),
                is_on: filters.is_on(filter),
            })
            .into()
    }
}

pub(crate) fn bytes_before(text: &str, units: u32) -> usize {
    let mut left = units as usize;

    text.chars()
        .take_while(|character| {
            let fits = left >= character.len_utf16();

            left = left.saturating_sub(character.len_utf16());
            fits
        })
        .map(char::len_utf8)
        .sum()
}

fn units_before(text: &str, bytes: usize) -> u32 {
    counted(text[..bytes].encode_utf16().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_in_utf16_is_the_same_place_in_bytes() {
        let text = "M117 ü😀x";

        let in_the_middle_of_a_pair = bytes_before(text, 7);
        let after_both = bytes_before(text, 8);

        assert_eq!(in_the_middle_of_a_pair, "M117 ü".len());
        assert_eq!(after_both, "M117 ü😀".len());
        assert_eq!(units_before(text, after_both), 8);
        assert_eq!(bytes_before(text, u32::MAX), text.len());
    }
}
