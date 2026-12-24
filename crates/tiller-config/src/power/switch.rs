use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "WrittenState", into = "Word")]
pub enum InitialState {
    On,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Word {
    On,
    Off,
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "a state is \"on\" or \"off\"")]
enum WrittenState {
    Word(Word),
    Truth(bool),
}

impl From<WrittenState> for InitialState {
    fn from(written: WrittenState) -> Self {
        match written {
            WrittenState::Word(Word::On) | WrittenState::Truth(true) => Self::On,
            WrittenState::Word(Word::Off) | WrittenState::Truth(false) => Self::Off,
        }
    }
}

impl From<InitialState> for Word {
    fn from(state: InitialState) -> Self {
        match state {
            InitialState::On => Self::On,
            InitialState::Off => Self::Off,
        }
    }
}
