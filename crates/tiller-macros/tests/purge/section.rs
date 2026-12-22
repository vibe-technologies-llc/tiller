use std::collections::BTreeMap;

use serde_json::Value;
use tiller_macros::{MacroFile, PURGE};

const VARIABLE: &str = "variable_";

pub struct MacroSection {
    pub name: String,
    pub options: BTreeMap<String, String>,
}

impl MacroSection {
    pub fn read(file: MacroFile) -> Self {
        let mut lines = file.contents.lines();

        let header = lines.next().unwrap();

        let mut options = BTreeMap::new();
        let mut current = String::new();

        for line in lines {
            if line.is_empty() || line.starts_with(' ') {
                let value: &mut String = options.get_mut(&current).unwrap();

                value.push('\n');
                value.push_str(line);
            } else {
                let (option, value) = line.split_once(':').unwrap();

                option.clone_into(&mut current);
                options.insert(current.clone(), value.trim().to_owned());
            }
        }

        Self {
            name: header
                .strip_prefix("[gcode_macro ")
                .and_then(|rest| rest.strip_suffix(']'))
                .unwrap()
                .to_owned(),
            options,
        }
    }

    pub fn gcode(&self) -> &str {
        &self.options["gcode"]
    }

    pub fn variables(&self) -> BTreeMap<String, Value> {
        self.options
            .iter()
            .filter_map(|(option, text)| {
                let literal = serde_json::from_str(&text.replace('\'', "\"")).ok()?;
                Some((option.strip_prefix(VARIABLE)?.to_owned(), literal))
            })
            .collect()
    }
}

#[test]
fn the_macro_has_a_name_and_says_what_it_does() {
    let section = MacroSection::read(PURGE);

    assert_eq!(section.name, "TILLER_PURGE");
    assert!(section.options["description"].starts_with("Prime the nozzle"));
}

#[test]
fn nothing_in_the_file_reads_as_a_comment_to_klipper() {
    for (number, line) in PURGE.contents.lines().enumerate() {
        assert!(!line.contains(['#', ';']), "line {}: {line}", number + 1);
    }
}

#[test]
fn every_variable_is_a_literal() {
    let section = MacroSection::read(PURGE);
    let written = section
        .options
        .keys()
        .filter(|option| option.starts_with(VARIABLE))
        .count();

    assert_eq!(section.variables().len(), written);
}
