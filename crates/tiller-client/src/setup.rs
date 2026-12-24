mod aside;
mod blank;
mod head;
mod hint;
mod kamp;
mod lines;
mod reason;
mod row;
mod start;
mod store;
mod tick;
mod work;

use tiller_protocol::calls::macros::{MacroSetup, OfferedStep, StepKind};

pub(crate) use self::{
    aside::{NAMESPACE, PUT_ASIDE, putting_aside},
    store::Reading as SetupReading,
};
pub use self::{
    blank::SetupBlank,
    head::SetupHead,
    hint::SetupHint,
    kamp::KampRow,
    lines::{LineKind, ShownChange, ShownLine},
    reason::SetupReason,
    row::SetupRow,
    start::StartLines,
    store::KlipperSetup,
    tick::SetupTick,
    work::SetupWork,
};

fn is_optional(setup: &MacroSetup, offered: &OfferedStep) -> bool {
    setup
        .macros
        .iter()
        .any(|standing| standing.is_optional && standing.name == offered.step.name)
}

fn could_be_put_right(setup: &MacroSetup) -> impl Iterator<Item = &OfferedStep> {
    setup
        .steps
        .iter()
        .filter(|offered| offered.refused.is_none())
}

fn lacking(setup: &MacroSetup) -> Vec<String> {
    could_be_put_right(setup)
        .filter_map(|offered| {
            let name = &offered.step.name;

            match offered.step.kind {
                StepKind::PutInPlace if !is_optional(setup, offered) => Some(name.clone()),
                StepKind::AddSection => Some(format!("[{name}]")),

                StepKind::PutInPlace
                | StepKind::Update
                | StepKind::ReplaceEdited
                | StepKind::TakeKampSettings => None,
            }
        })
        .collect()
}

fn outdated(setup: &MacroSetup) -> Vec<String> {
    could_be_put_right(setup)
        .filter(|offered| offered.step.kind == StepKind::Update)
        .map(|offered| offered.step.name.clone())
        .collect()
}

pub(crate) fn in_a_row(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [name] => name.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn as_a_sentence(words: &str) -> String {
    let mut letters = words.chars();

    let first = letters
        .next()
        .map_or_default(|first| first.to_uppercase().collect::<String>());
    let end = if words.ends_with(['.', '!', '?']) {
        ""
    } else {
        "."
    };

    format!("{first}{}{end}", letters.as_str())
}
