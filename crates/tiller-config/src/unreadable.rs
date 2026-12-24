use thiserror::Error;
use toml::de::Error;

#[derive(Debug, Error)]
#[error("line {line}, column {column}: {}", as_one_line(.fault))]
pub struct Unreadable {
    line: usize,
    column: usize,
    fault: Box<Error>,
}

impl Unreadable {
    pub(crate) fn within(text: &str, mut fault: Error) -> Self {
        let place = fault.span().map_or(0, |span| span.start).min(text.len());
        let before = &text.as_bytes()[..place];
        let line_begins_at = before
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |end| end + 1);

        fault.set_input(None);

        Self {
            line: before.split(|byte| *byte == b'\n').count(),
            column: String::from_utf8_lossy(&before[line_begins_at..])
                .chars()
                .count()
                + 1,
            fault: Box::new(fault),
        }
    }

    pub fn message(&self) -> &str {
        self.fault.message()
    }
}

fn as_one_line(fault: &Error) -> String {
    fault
        .to_string()
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use toml::Table;

    use super::*;

    #[test]
    fn a_fault_names_its_place_and_repeats_nothing_that_was_written() {
        let text = "[power.printer]\ntoken = \"hunter2\" oops\n";
        let fault = toml::from_str::<Table>(text).unwrap_err();

        let shown = Unreadable::within(text, fault);

        assert!(shown.to_string().starts_with("line 2, column 1"), "{shown}");
        assert!(!format!("{shown} {shown:?}").contains("hunter2"));
    }
}
