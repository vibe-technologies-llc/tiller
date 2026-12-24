use std::fmt;

use crate::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorReason {
    StillArriving,
    NothingToSave,
    BeingSaved,
    NothingToUndo,
    NothingToRedo,
    BeingFormatted,
    BeingChecked,
    NotExplained,
    NothingChosen,
    OnlyAFile,
    NotGcode,
}

impl fmt::Display for EditorReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::StillArriving => "The text is not all here yet",
            Self::NothingToSave => "Nothing has changed since it was saved",
            Self::BeingSaved => "It is being saved",
            Self::NothingToUndo => "Nothing to undo",
            Self::NothingToRedo => "Nothing to do again",
            Self::BeingFormatted => "It is being tidied up",
            Self::BeingChecked => "It is being checked",
            Self::NothingChosen => "Nothing is chosen",
            Self::NotGcode => "Only G-code can be tidied up",
            Self::OnlyAFile => "Only a G-code file is saved under another name",
            Self::NotExplained => "This app does not know the language of this text yet",
        })
    }
}

impl From<EditorReason> for Reason {
    fn from(reason: EditorReason) -> Self {
        Self::Editor(reason)
    }
}
