use crate::{Action, PrintedObject, Printer};

mod examples;
#[cfg(test)]
mod tests;

const HEADING: &str = "Parts";
const PRINTING_NOW: &str = "Printing now";
const LEFT_OUT: &str = "Left out";

#[derive(Clone, Debug, PartialEq)]
pub struct PartList {
    pub heading: &'static str,
    pub summary: String,
    pub rows: Vec<PartRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartRow {
    pub name: String,
    pub is_current: bool,
    pub is_left_out: bool,
    pub state: Option<&'static str>,
    pub leave_out: Action,
    pub spoken: String,
}

impl PartList {
    pub fn of(printer: &Printer) -> Option<Self> {
        let objects = printer.printed_objects();

        if !printer.has_a_job() || objects.is_empty() {
            return None;
        }

        Some(Self::listing(objects))
    }

    fn listing(objects: &[PrintedObject]) -> Self {
        let left_out = objects.iter().filter(|object| object.is_excluded).count();

        Self {
            heading: HEADING,
            summary: summary(objects.len(), left_out),
            rows: objects.iter().map(PartRow::of).collect(),
        }
    }
}

impl PartRow {
    fn of(object: &PrintedObject) -> Self {
        let leave_out = Action::ExcludeObject {
            name: object.name.clone(),
        };
        let state = if object.is_excluded {
            Some(LEFT_OUT)
        } else {
            object.is_current.then_some(PRINTING_NOW)
        };

        Self {
            name: object.name.clone(),
            is_current: object.is_current,
            is_left_out: object.is_excluded,
            state,
            spoken: format!("{} {}", leave_out.label(), object.name),
            leave_out,
        }
    }
}

fn summary(parts: usize, left_out: usize) -> String {
    let counted = if parts == 1 {
        "1 part".to_owned()
    } else {
        format!("{parts} parts")
    };

    match left_out {
        0 => counted,
        1 if parts == 1 => format!("{counted}, left out"),
        all if all == parts => format!("{counted}, all left out"),
        some => format!("{counted}, {some} left out"),
    }
}
