use std::fmt;

use tiller_protocol::{
    ErrorCode, Secret,
    calls::history::{HistoryImported, ImportHistory},
};

use crate::{CallError, Session, format};

const OURS_ALONE: &str = "tiller";

#[derive(Clone, Default)]
pub struct PrintImport {
    pub address: String,
    pub api_key: String,
}

impl fmt::Debug for PrintImport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrintImport")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl PrintImport {
    pub const OPEN: &str = "Import prints";
    pub const TITLE: &str = "Import prints from Moonraker";
    pub const ABOUT: &str = "Brings over the print history that Mainsail and Fluidd show. Moonraker is only read, and \
         prints that are here already are not added twice.";
    pub const ADDRESS: &str = "Moonraker's address";
    pub const ADDRESS_EXAMPLE: &str = "printer.local:7125";
    pub const ADDRESS_HELP: &str =
        "As this printer's computer reaches it. Moonraker has to be running.";
    pub const API_KEY: &str = "API key";
    pub const API_KEY_HELP: &str =
        "Only if Moonraker asks for a sign-in. Mainsail shows it under Settings, General.";
    pub const SEND: &str = "Import";
    pub const BACK: &str = "Back";
    pub const CLOSE: &str = "Close";
    pub const NO_ADDRESS: &str = "Enter the address of the Moonraker.";

    pub fn is_offered(session: &Session) -> bool {
        session.has_component(OURS_ALONE)
    }

    pub fn call(&self) -> Option<ImportHistory> {
        let address = self.address.trim();
        let api_key = self.api_key.trim();

        (!address.is_empty()).then(|| ImportHistory {
            from: address.to_owned(),
            api_key: (!api_key.is_empty()).then(|| Secret::new(api_key)),
        })
    }

    pub fn what_came(imported: &HistoryImported) -> Vec<String> {
        let HistoryImported {
            moonraker,
            new,
            already_there,
            recorded_by_both,
            not_here_any_more,
            not_over_yet,
            left_out,
        } = imported;

        let here = already_there + recorded_by_both;

        let brought = match new {
            0 => format!("Nothing new came from {moonraker}."),
            1 => format!("1 print came from {moonraker}."),
            several => format!("{several} prints came from {moonraker}."),
        };
        let others = [
            (here, "already here"),
            (*not_here_any_more, "deleted here before, and left so"),
            (*not_over_yet, "still printing: import again afterwards"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, words)| format!("{count} {words}."));

        [brought]
            .into_iter()
            .chain(others)
            .chain(left_out.iter().map(|words| format::sentence(words)))
            .collect()
    }

    pub fn problem(error: &CallError) -> String {
        match error {
            CallError::Refused(refusal) if refusal.code == ErrorCode::METHOD_NOT_FOUND => {
                "This tillerd cannot import prints yet. Update it first.".to_owned()
            }

            told => format::sentence(&told.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_needs_an_address_and_sends_a_key_only_if_there_is_one() {
        let mut import = PrintImport::default();

        assert!(import.call().is_none());

        import.address = " printer.local ".to_owned();

        let call = import.call().unwrap();

        assert_eq!(call.from, "printer.local");
        assert!(call.api_key.is_none());

        import.api_key = "a-key".to_owned();

        assert_eq!(import.call().unwrap().api_key, Some(Secret::new("a-key")));
        assert!(!format!("{import:?}").contains("a-key"));
        assert!(!format!("{:?}", import.call().unwrap()).contains("a-key"));
    }

    #[test]
    fn what_came_is_told_with_what_stayed_behind() {
        let imported = HistoryImported {
            moonraker: "http://printer.local:7125".to_owned(),
            new: 2,
            already_there: 1,
            recorded_by_both: 1,
            not_here_any_more: 0,
            not_over_yet: 1,
            left_out: vec!["prints (3): they cannot be read".to_owned()],
        };

        assert_eq!(
            PrintImport::what_came(&imported),
            [
                "2 prints came from http://printer.local:7125.",
                "2 already here.",
                "1 still printing: import again afterwards.",
                "Prints (3): they cannot be read.",
            ]
        );
    }
}
