use std::time::Duration;

use serde_json::Value;
use tiller_protocol::calls::history::AuxiliaryField;

use super::{
    Outcome, PastPrint,
    cost::Till,
    weight::{Scales, Weight},
};
use crate::{Action, Session, Tone, calendar::day_and_time, format};

const NOBODY_SIGNED_IN: &str = "Nobody signed in";
const FILE_IS_GONE: &str = "The file is gone or was changed since";

#[derive(Clone, Debug, PartialEq)]
pub struct AboutPrint {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub headline: &'static str,
    pub tone: Tone,
    pub why: &'static str,
    pub picture: Option<String>,
    pub sections: Vec<Section>,
    pub again: Option<Action>,
    pub not_again: Option<&'static str>,
    pub deletion: Option<Action>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    pub facts: Vec<(String, String)>,
}

struct Facts(Vec<(String, String)>);

impl AboutPrint {
    pub fn of(
        session: &Session,
        print: &PastPrint,
        pixels: u32,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let is_over = !print.is_under_way();
        let when = |moment| day_and_time(moment, now, &seconds_east);

        let sections = [
            Section {
                title: "Time",
                facts: times(print, when),
            },
            Section {
                title: "Filament",
                facts: filament(print, Scales::of(session), Till::of(session)),
            },
            Section {
                title: "Settings",
                facts: settings(print),
            },
            Section {
                title: "File",
                facts: file(print),
            },
            Section {
                title: "Measured during the print",
                facts: print.auxiliary.iter().map(measured).collect(),
            },
        ];

        Self {
            id: print.id.clone(),
            name: print.name().to_owned(),
            folder: print.folder().to_owned(),
            headline: print.outcome.words(),
            tone: print.outcome.tone(),
            why: print.outcome.why(),
            picture: print.picture(pixels),
            sections: sections
                .into_iter()
                .filter(|section| !section.facts.is_empty())
                .collect(),
            again: (is_over && print.is_file_there).then(|| Action::Start {
                file: print.file.clone(),
            }),
            not_again: (is_over && !print.is_file_there).then_some(FILE_IS_GONE),
            deletion: is_over.then(|| print.deletion()),
        }
    }
}

impl Facts {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn add(&mut self, label: &str, value: impl Into<String>) {
        self.0.push((label.to_owned(), value.into()));
    }

    fn add_if<T>(&mut self, label: &str, value: Option<T>, shown: impl FnOnce(T) -> String) {
        if let Some(value) = value {
            self.add(label, shown(value));
        }
    }
}

fn times(print: &PastPrint, when: impl Fn(Duration) -> String) -> Vec<(String, String)> {
    let mut facts = Facts::new();
    let estimated = print
        .details
        .estimated_time
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .filter(|estimated| !estimated.is_zero());

    facts.add("Began", when(print.began));

    if !print.is_under_way() {
        let waited = print.took.saturating_sub(print.printed_for);

        facts.add(
            "Ended",
            print.ended.map_or_else(|| "Nobody saw it".to_owned(), when),
        );
        facts.add("Printing for", format::duration(print.printed_for));
        facts.add("Heating and pauses", format::duration(waited));
        facts.add("In all", format::duration(print.took));
    }

    facts.add_if("Estimated", estimated, format::duration);

    if let Some(estimated) = estimated
        && print.outcome == Outcome::Finished
    {
        facts.add(
            "Against the estimate",
            against(print.printed_for, estimated),
        );
    }

    facts.add(
        "Started by",
        print
            .started_by
            .clone()
            .unwrap_or_else(|| NOBODY_SIGNED_IN.to_owned()),
    );
    facts.0
}

fn against(real: Duration, estimated: Duration) -> String {
    let share = real.as_secs_f64() / estimated.as_secs_f64() - 1.0;
    let shown = format::percentage(share.abs());

    if shown == format::percentage(0.0) {
        "As estimated".to_owned()
    } else if share > 0.0 {
        format!("{shown} longer")
    } else {
        format!("{shown} shorter")
    }
}

fn filament(print: &PastPrint, scales: Scales, till: Option<Till>) -> Vec<(String, String)> {
    let mut facts = Facts::new();
    let details = &print.details;

    if !print.is_under_way() {
        facts.add("Used", format::length(print.filament));

        match scales.weigh(print) {
            weight @ (Weight::BySlicer(_) | Weight::Unknown) => facts.add("Weight", weight.words()),

            weight @ Weight::WorkedOut(_) => {
                facts.add("Weight, by length and material", weight.words());
            }
        }

        if let Some(till) = till {
            let priced = till.cost(print);
            let lacking: Vec<_> = priced.without_a_price.into_iter().collect();

            facts.add("Cost, at today's price", priced.cost.told(till.currency()));
            facts.add_if(
                "No price for",
                (!lacking.is_empty()).then(|| lacking.join(", ")),
                |materials| materials,
            );
        }
    }

    facts.add_if(
        "The whole file needs",
        details.filament_total,
        format::length,
    );
    facts.add_if("It weighs", details.filament_weight_total, format::weight);
    facts.add_if("Material", print.material(), |material| material);
    facts.add_if("Filament", print.filament_name(), |name| name);
    facts.add_if("Changes", details.filament_change_count, |count| {
        count.to_string()
    });
    facts.0
}

fn settings(print: &PastPrint) -> Vec<(String, String)> {
    let mut facts = Facts::new();
    let details = &print.details;
    let warmth = |celsius| format::target(Some(celsius));

    facts.add_if("Nozzle, first layer", details.first_layer_extr_temp, warmth);
    facts.add_if("Bed, first layer", details.first_layer_bed_temp, warmth);
    facts.add_if("Chamber", details.chamber_temp, warmth);
    facts.add_if("Layers", details.layer_count, |count| count.to_string());
    facts.add_if("Layer height", details.layer_height, millimetres);
    facts.add_if("First layer", details.first_layer_height, millimetres);
    facts.add_if("Height", details.object_height, millimetres);
    facts.add_if("Nozzle", details.nozzle_diameter, millimetres);
    facts.0
}

fn file(print: &PastPrint) -> Vec<(String, String)> {
    let mut facts = Facts::new();
    let details = &print.details;
    let printer = [&details.printer_model, &details.printer_variant]
        .into_iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");

    facts.add(
        "The file",
        if print.is_file_there {
            "Is still there"
        } else {
            FILE_IS_GONE
        },
    );
    facts.add_if("Size", print.size, format::size);
    facts.add_if(
        "Slicer",
        details.slicer.as_deref(),
        |slicer| match &details.slicer_version {
            Some(version) => format!("{slicer} {version}"),
            None => slicer.to_owned(),
        },
    );
    facts.add_if(
        "Sliced for",
        (!printer.is_empty()).then_some(printer),
        |name| name,
    );
    facts.0
}

fn millimetres(length: f64) -> String {
    format!("{} mm", format::position(length))
}

fn measured(field: &AuxiliaryField) -> (String, String) {
    let label = match field.description.trim() {
        "" => &field.name,
        description => description,
    };
    let value = plain(&field.value);
    let shown = match field.units.as_deref() {
        Some(units) if !units.is_empty() => format!("{value} {units}"),
        _ => value,
    };

    (label.to_owned(), shown)
}

fn plain(value: &Value) -> String {
    match value {
        Value::Null => format::UNKNOWN.to_owned(),
        Value::Bool(is_so) => if *is_so { "Yes" } else { "No" }.to_owned(),
        Value::String(text) => text.clone(),
        Value::Array(values) if values.is_empty() => format::UNKNOWN.to_owned(),
        Value::Array(values) => values.iter().map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(_) => value.to_string(),

        Value::Number(number) => match number.as_f64() {
            Some(real) if number.is_f64() => format::position(real),
            _ => number.to_string(),
        },
    }
}
