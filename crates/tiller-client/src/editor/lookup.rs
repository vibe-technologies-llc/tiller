use tiller_gcode::language::{Entry, Explanation, Family};

use super::{ink::CodeInk, knowledge::EditorKnowledge};

const MOST_FOUND: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundInstruction {
    pub name: String,
    pub summary: String,
    pub example: String,
    pub ink: CodeInk,
    pub is_for_klipper: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownExplanation {
    pub title: String,
    pub ink: CodeInk,
    pub summary: String,
    pub here: Option<String>,
    pub trouble: Option<String>,
    pub details: Option<String>,
    pub instead: Option<String>,
    pub needs: Option<String>,
    pub parameters: Vec<ShownParameter>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownParameter {
    pub name: String,
    pub meaning: String,
    pub value: String,
    pub is_given: bool,
}

impl FoundInstruction {
    pub const LABEL: &str = "What should happen?";
    pub const PLACEHOLDER: &str = "Like: wait for the bed";
    pub const PUT_IN: &str = "Put it in";
    pub const NONE: &str = "Nothing found. Fewer or other words may help.";

    fn of(entry: Entry<'_>) -> Self {
        Self {
            name: entry.name().to_uppercase(),
            summary: entry.summary().to_owned(),
            example: entry.example(),
            ink: CodeInk::of_a_family(entry.family()),
            is_for_klipper: entry.family() != Family::Foreign,
        }
    }
}

impl ShownExplanation {
    pub(super) fn of(explained: Explanation) -> Self {
        let said = |words: String| (!words.is_empty()).then_some(words);

        Self {
            ink: CodeInk::of(explained.about),
            title: explained.title,
            summary: explained.summary,
            here: explained.here,
            trouble: explained.trouble,
            details: said(explained.details),
            instead: explained.instead,
            needs: explained
                .needs
                .map(|section| format!("Needs {section} in Klipper's configuration")),
            parameters: explained
                .parameters
                .into_iter()
                .map(|parameter| ShownParameter {
                    is_given: parameter.value.is_some(),
                    value: parameter
                        .in_words
                        .or(parameter.value)
                        .or(parameter.without_it)
                        .unwrap_or_default(),
                    name: parameter.name,
                    meaning: parameter.meaning,
                })
                .collect(),
        }
    }
}

pub(super) fn found_by_meaning(words: &str, knowledge: &EditorKnowledge) -> Vec<FoundInstruction> {
    if words.trim().is_empty() {
        return Vec::new();
    }

    knowledge
        .reference
        .find(words, MOST_FOUND)
        .into_iter()
        .map(FoundInstruction::of)
        .collect()
}
