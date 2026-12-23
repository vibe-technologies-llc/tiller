#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnParameter {
    pub name: String,
    pub default: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnInstruction {
    pub name: String,
    pub help: Option<String>,
    pub parameters: Vec<OwnParameter>,
}

const UNDESCRIBED: &str = "A macro of this printer, without a description";
const KLIPPERS_PLACEHOLDER: &str = "G-Code macro";

impl OwnInstruction {
    pub fn new(name: impl Into<String>, help: Option<String>) -> Self {
        Self {
            name: name.into(),
            help,
            parameters: Vec::new(),
        }
    }

    pub fn summary(&self) -> &str {
        self.help
            .as_deref()
            .map(str::trim)
            .filter(|help| !help.is_empty() && *help != KLIPPERS_PLACEHOLDER)
            .unwrap_or(UNDESCRIBED)
    }

    pub(super) fn example(&self) -> String {
        self.name.to_ascii_uppercase()
    }
}
