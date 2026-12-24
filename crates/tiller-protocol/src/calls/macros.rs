use serde::{Deserialize, Serialize};

use crate::Call;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    PutInPlace,
    Update,
    ReplaceEdited,
    TakeKampSettings,
    AddSection,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
pub struct SetupStep {
    pub kind: StepKind,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct OfferedStep {
    pub step: SetupStep,
    pub words: String,
    pub is_chosen: bool,
    pub needs_a_yes: bool,
    pub refused: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineChange {
    Kept,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ChangedLine {
    pub change: LineChange,
    pub number: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PlannedChange {
    pub path: String,
    pub is_new: bool,
    pub lines: Vec<ChangedLine>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MacrosState {
    Missing,
    NotIncluded,
    Current,
    Older,
    Edited,
    AmongOthers,
    Twice,
    OutOfSight,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct MacrosStanding {
    pub name: String,
    pub macros: Vec<String>,
    pub state: MacrosState,
    pub words: String,
    pub path: Option<String>,
    pub version: Option<usize>,
    pub latest: usize,
    #[serde(default)]
    pub is_optional: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionState {
    There,
    Missing,
    OutOfSight,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SectionStanding {
    pub name: String,
    pub state: SectionState,
    pub path: Option<String>,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct KampSetting {
    pub name: String,
    pub value: String,
    pub becomes: Option<String>,
    pub words: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct StartMacro {
    pub name: String,
    pub path: Option<String>,
    pub is_there: bool,
    pub is_ready: bool,
    pub words: String,
    pub lines: Vec<ChangedLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct MacroSetup {
    pub token: String,
    pub config_file: String,
    pub trouble: Option<String>,
    pub macros: Vec<MacrosStanding>,
    pub sections: Vec<SectionStanding>,
    pub kamp: Vec<KampSetting>,
    pub start_macro: StartMacro,
    pub notes: Vec<String>,
    pub steps: Vec<OfferedStep>,
    pub changes: Vec<PlannedChange>,
    pub needs_a_restart: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct LookAtMacros {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<SetupStep>>,
}

impl Call for LookAtMacros {
    const METHOD: &'static str = "tiller.macros.look";

    type Reply = MacroSetup;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SetUpMacros {
    pub token: String,
    pub steps: Vec<SetupStep>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct MacrosSetUp {
    pub is_done: bool,
    pub words: String,
    pub copies: Vec<String>,
    pub setup: MacroSetup,
}

impl Call for SetUpMacros {
    const METHOD: &'static str = "tiller.macros.set_up";

    type Reply = MacrosSetUp;
}
