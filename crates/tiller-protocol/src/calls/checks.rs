use serde::{Deserialize, Serialize};

use crate::Call;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverity {
    WorthALook,
    CanHarm,
    EndsThePrint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCertainty {
    Possible,
    Certain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FindingPlace {
    pub line: u64,
    pub line_starts_at: u64,
    pub from: usize,
    pub to: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct GcodeFinding {
    pub check: Option<String>,
    pub severity: FindingSeverity,
    pub certainty: FindingCertainty,
    pub title: String,
    pub explanation: String,
    pub place: Option<FindingPlace>,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct LookedAt {
    pub check: String,
    pub title: String,
    pub is_checked: bool,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct GcodeReport {
    pub findings: Vec<GcodeFinding>,
    pub left_out: u64,
    pub lines: u64,
    pub bytes: u64,
    pub lines_too_long: u64,
    pub is_complete: bool,
    pub knows_the_printer: bool,
    pub looked_at: Vec<LookedAt>,
    pub not_followed: Vec<String>,
    pub summary: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStanding {
    Checked,
    Running,
    InLine,
    AfterThePrint,
    WithoutKlipper,
    Failed,
    #[default]
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct FileCheck {
    pub filename: String,
    pub standing: CheckStanding,
    pub report: Option<GcodeReport>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FileChecked {
    pub filename: String,
    pub standing: CheckStanding,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CheckFile {
    pub filename: String,
}

impl Call for CheckFile {
    const METHOD: &'static str = "tiller.files.check";

    type Reply = FileCheck;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RenderedLine {
    pub text: String,
    pub written_in_line: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroRendering {
    NotHere,
    Done(Vec<RenderedLine>),
    NotUnderstood { line: Option<u64>, reason: String },
    Refused { said: String },
    Failed { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct TriedMacro {
    pub rendering: MacroRendering,
    pub report: GcodeReport,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TryMacroOut {
    pub name: String,
    pub gcode: String,
}

impl Call for TryMacroOut {
    const METHOD: &'static str = "tiller.macros.try_out";

    type Reply = TriedMacro;
}
