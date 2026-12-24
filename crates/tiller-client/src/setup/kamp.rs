use crate::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KampRow {
    pub name: String,
    pub becomes: String,
    pub words: String,
}

impl KampRow {
    pub const TITLE: &str = "Settings of KAMP";

    pub fn all(session: &Session) -> Vec<Self> {
        session.setup().shown().map_or_default(|shown| {
            shown
                .kamp
                .iter()
                .map(|setting| Self {
                    name: format!("{}: {}", setting.name, setting.value),
                    becomes: setting.becomes.as_deref().map_or_else(
                        || "Not taken over".to_owned(),
                        |ours| format!("→\u{a0}{ours}"),
                    ),
                    words: setting.words.clone(),
                })
                .collect()
        })
    }

    pub fn in_words(&self) -> String {
        let becomes = self.becomes.replace('→', "Becomes");

        format!("{}. {becomes}. {}", self.name, self.words)
    }
}
