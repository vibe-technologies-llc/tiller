use std::collections::BTreeSet;

use tiller_client::Printer;
use tiller_protocol::objects::MacroSettings;

const NEVER: [&str; 13] = [
    "SAVE_CONFIG",
    "RESTART",
    "FIRMWARE_RESTART",
    "SET_VELOCITY_LIMIT",
    "SET_IDLE_TIMEOUT",
    "SET_TMC_CURRENT",
    "SET_TMC_FIELD",
    "SET_KINEMATIC_POSITION",
    "FORCE_MOVE",
    "UPDATE_DELAYED_GCODE",
    "RUN_SHELL_COMMAND",
    "ACTION_CALL_REMOTE_METHOD",
    "ACTION_EMERGENCY_STOP",
];
const NEVER_BY_NUMBER: [(&str, &str); 2] = [("M112", "112"), ("M204", "204")];
const MACRO: &str = "gcode_macro";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forbidden {
    pub command: &'static str,
    pub inside: Option<String>,
}

pub fn find(text: &str, printer: &Printer) -> Option<Forbidden> {
    let mut seen = BTreeSet::new();

    look_into(text, None, printer, &mut seen)
}

pub fn body_of(printer: &Printer, name: &str) -> Option<String> {
    printer
        .status()
        .setting::<MacroSettings>(&format!("{MACRO} {name}"))
        .map(|settings| settings.gcode)
        .filter(|gcode| !gcode.trim().is_empty())
}

fn look_into(
    text: &str,
    inside: Option<&str>,
    printer: &Printer,
    seen: &mut BTreeSet<String>,
) -> Option<Forbidden> {
    let text = text.to_ascii_uppercase();

    if let Some(command) = named(&text).or_else(|| numbered(&text)) {
        return Some(Forbidden {
            command,
            inside: inside.map(str::to_owned),
        });
    }

    words(&text).find_map(|word| {
        let called = printer.find_macro(word)?;

        if !seen.insert(called.name.to_ascii_uppercase()) {
            return None;
        }

        look_into(
            &body_of(printer, &called.name)?,
            Some(&called.name),
            printer,
            seen,
        )
    })
}

fn named(text: &str) -> Option<&'static str> {
    text.split(|letter: char| !(letter.is_ascii_uppercase() || letter == '_'))
        .find_map(|run| NEVER.into_iter().find(|never| *never == run))
}

fn numbered(text: &str) -> Option<&'static str> {
    text.match_indices('M').find_map(|(start, _)| {
        let is_a_beginning =
            !text[..start].ends_with(|before: char| before.is_ascii_alphabetic() || before == '_');
        let digits = text[start + 1..].trim_start_matches([' ', '\t']);
        let number = digits
            .split(|letter: char| !(letter.is_ascii_digit() || letter == '.'))
            .next()?;

        NEVER_BY_NUMBER
            .into_iter()
            .find(|(_, never)| is_a_beginning && *never == number)
            .map(|(command, _)| command)
    })
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_'))
        .flat_map(|word| {
            let without_a_line_number = word
                .strip_prefix('N')
                .map(|rest| rest.trim_start_matches(|letter: char| letter.is_ascii_digit()));

            std::iter::once(word).chain(without_a_line_number)
        })
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_client::{Session, SessionOptions};
    use tiller_protocol::calls::server::ClientKind;

    use super::*;
    use crate::assistant::asking::tests::a_session_of;

    fn found(text: &str) -> Option<&'static str> {
        let session = Session::new(SessionOptions::new("test", "0", ClientKind::Desktop));

        find(text, session.printer()).map(|found| found.command)
    }

    #[test]
    fn a_command_is_found_however_klipper_would_read_it() {
        let written = [
            ("SAVE_CONFIG", "SAVE_CONFIG"),
            ("G28\n  save_config", "SAVE_CONFIG"),
            ("N5SAVE_CONFIG", "SAVE_CONFIG"),
            ("m112", "M112"),
            ("M 112", "M112"),
            ("N7 M112*33", "M112"),
            ("M204 S90000", "M204"),
            (
                "{action_call_remote_method('set_device_power')}",
                "ACTION_CALL_REMOTE_METHOD",
            ),
        ];

        for (text, command) in written {
            assert_eq!(found(text), Some(command), "{text}");
        }

        for text in [
            "G28",
            "M1120",
            "M112.5",
            "PRINT_RESTARTED",
            "M20 S4",
            "COM112",
        ] {
            assert_eq!(found(text), None, "{text}");
        }
    }

    #[test]
    fn a_macro_is_looked_into_and_so_is_what_it_calls() {
        let session = a_session_of(&json!({
            "gcode_macro OUTER": "INNER_2",
            "gcode_macro INNER_2": "OUTER\nSAVE_CONFIG",
            "gcode_macro ROUND": "ROUND"
        }));
        let printer = session.printer();

        assert_eq!(
            find("n12outer", printer),
            Some(Forbidden {
                command: "SAVE_CONFIG",
                inside: Some("INNER_2".to_owned()),
            })
        );
        assert_eq!(find("ROUND", printer), None);
    }
}
