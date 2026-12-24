use std::time::Duration;

use super::{FileItem, FilePath, FileWork, row::last_outcome};
use crate::{
    Action, Section, Session, Tone,
    calendar::day_and_time,
    facts::{Facts, slicer_settings},
    format,
};

#[derive(Clone, Debug, PartialEq)]
pub struct AboutFile {
    pub path: FilePath,
    pub name: String,
    pub folder: String,
    pub headline: String,
    pub tone: Tone,
    pub picture: Option<String>,
    pub sections: Vec<Section>,
    pub printing: Option<Action>,
    pub queueing: Option<Action>,
    pub deletion: Action,
    pub last_print: Option<String>,
}

impl AboutFile {
    pub fn of(
        session: &Session,
        item: &FileItem,
        pixels: u32,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let units = session.units();
        let when = |moment| day_and_time(moment, now, units.clock, &seconds_east);
        let details = item.details.as_deref();
        let is_a_gcode = item.path.is_a_gcode();
        let is_being_printed = session.file_in_print().as_ref() == Some(&item.path);
        let outcome = last_outcome(session, item);

        let (headline, tone) = match (is_being_printed, outcome, item.last_printed()) {
            (true, _, _) => ("Being printed now".to_owned(), Tone::Good),
            (false, Some(outcome), Some(moment)) => (
                format!("Last print: {}, {}", outcome.words(), when(moment)),
                outcome.tone(),
            ),
            (false, _, Some(moment)) => (format!("Last printed {}", when(moment)), Tone::Quiet),
            (false, _, None) if is_a_gcode => ("Not printed yet".to_owned(), Tone::Quiet),
            (false, _, None) => (String::new(), Tone::Quiet),
        };

        let sections = [
            Section {
                title: "Print",
                facts: print(item),
            },
            Section {
                title: "Settings",
                facts: details
                    .map_or_else(Vec::new, |details| slicer_settings(details, units.degrees)),
            },
            Section {
                title: "File",
                facts: file(item, when),
            },
        ];

        Self {
            name: item.name().to_owned(),
            folder: item
                .path
                .parent()
                .map_or_else(String::new, |folder| folder.in_its_root().to_owned()),
            picture: item.picture(pixels),
            sections: sections
                .into_iter()
                .filter(|section| !section.facts.is_empty())
                .collect(),
            printing: is_a_gcode.then(|| Action::Start {
                file: item.path.in_its_root().to_owned(),
            }),
            queueing: is_a_gcode.then(|| FileWork::enqueue([item.path.clone()])),
            deletion: FileWork::delete(session, [item.path.clone()]),
            last_print: outcome
                .and(details)
                .and_then(|details| details.job_id.clone()),
            path: item.path.clone(),
            headline,
            tone,
        }
    }
}

fn print(item: &FileItem) -> Vec<(String, String)> {
    let mut facts = Facts::new();

    facts.add_if("Estimated", item.estimated(), format::duration);

    if let Some(details) = item.details.as_deref() {
        facts.add_if("Filament needed", details.filament_total, format::length);
        facts.add_if("Weight", details.filament_weight_total, format::weight);
        facts.add_the_material(details);
    }

    facts.0
}

fn file(item: &FileItem, when: impl Fn(Duration) -> String) -> Vec<(String, String)> {
    let mut facts = Facts::new();

    facts.add_if("Size", item.size, format::size);
    facts.add_if("Modified", item.modified, when);

    if let Some(details) = item.details.as_deref() {
        facts.add_the_slicer(details);
    }

    facts.0
}
