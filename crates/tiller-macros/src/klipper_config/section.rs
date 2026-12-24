use std::collections::BTreeMap;

const MACRO: &str = "gcode_macro ";
const VARIABLE: &str = "variable_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionText {
    pub name: String,
    pub lines: Vec<String>,
    pub first_line: usize,
    pub last_line: usize,
}

impl OptionText {
    pub fn value(&self) -> String {
        self.lines.join("\n").trim().to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub line: usize,
    pub options: Vec<OptionText>,
}

impl Section {
    pub fn macro_name(&self) -> Option<String> {
        macro_named(&self.name)
    }

    pub fn option(&self, name: &str) -> Option<&OptionText> {
        self.options.iter().rfind(|option| option.name == name)
    }

    pub fn variable(&self, name: &str) -> Option<String> {
        Some(self.option(&format!("{VARIABLE}{name}"))?.value())
    }

    pub fn variables(&self) -> impl Iterator<Item = (&str, String)> {
        self.options
            .iter()
            .filter_map(|option| Some((option.name.strip_prefix(VARIABLE)?, option.value())))
    }
}

pub fn macro_named(section: &str) -> Option<String> {
    Some(section.strip_prefix(MACRO)?.trim().to_uppercase())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadedConfig(BTreeMap<String, BTreeMap<String, String>>);

impl LoadedConfig {
    pub fn new(sections: BTreeMap<String, BTreeMap<String, String>>) -> Self {
        Self(sections)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn has(&self, section: &str) -> bool {
        self.0.contains_key(section)
    }

    pub fn option(&self, section: &str, option: &str) -> Option<&str> {
        self.0.get(section)?.get(option).map(String::as_str)
    }

    pub fn has_macro(&self, name: &str) -> bool {
        self.macro_called(name).is_some()
    }

    pub fn variable(&self, macro_name: &str, variable: &str) -> Option<String> {
        self.macro_called(macro_name)?.variable(variable)
    }

    pub fn macro_called(&self, name: &str) -> Option<Section> {
        self.0
            .iter()
            .find(|(section, _)| macro_named(section).as_deref() == Some(name))
            .map(|(section, options)| Section {
                name: section.clone(),
                line: 0,
                options: options
                    .iter()
                    .map(|(name, value)| OptionText {
                        name: name.clone(),
                        lines: value.lines().map(|line| line.trim().to_owned()).collect(),
                        first_line: 0,
                        last_line: 0,
                    })
                    .collect(),
            })
    }
}
