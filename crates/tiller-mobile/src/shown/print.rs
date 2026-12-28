use tiller_client::{PartList, PartRow, ShownJob, format};

use crate::{ShownButton, ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPrint {
    pub name: String,
    pub tone: ShownTone,
    pub state: String,
    pub fraction: f64,
    pub progress: String,
    pub layer: Option<String>,
    pub elapsed: String,
    pub time_left: Option<String>,
    pub filament_used: String,
    pub display_message: String,
    pub is_old: bool,
    pub buttons: Vec<ShownButton>,
    pub parts: Vec<ShownPart>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownParts {
    pub heading: String,
    pub summary: String,
    pub rows: Vec<ShownPart>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPart {
    pub name: String,
    pub is_left_out: bool,
    pub is_current: bool,
    pub state: Option<String>,
    pub leave_out: ShownButton,
    pub spoken: String,
}

impl ShownPrint {
    pub(crate) fn of(view: &View) -> Option<Self> {
        let printer = view.printer();
        let job = printer.job();
        let ShownJob {
            name,
            progress,
            share,
            left,
            tone,
        } = ShownJob::of(view.session)?;

        Some(Self {
            name,
            tone: tone.into(),
            state: view.session.summary().headline.to_owned(),
            fraction: progress,
            progress: share,
            layer: job.layer.map(|layer| layer.to_string()),
            elapsed: format::duration(job.elapsed),
            time_left: left,
            filament_used: format::length(job.filament_used),
            display_message: job.display_message.clone(),
            is_old: view.is_old(),
            buttons: printer
                .job_actions()
                .into_iter()
                .map(|action| view.button(action))
                .collect(),
            parts: PartList::of(printer)
                .into_iter()
                .flat_map(|list| list.rows)
                .map(|row| ShownPart::of(view, row))
                .collect(),
        })
    }
}

impl ShownParts {
    pub(crate) fn of(view: &View) -> Option<Self> {
        PartList::of(view.printer()).map(|list| Self::from_list(view, list))
    }

    fn from_list(view: &View, list: PartList) -> Self {
        Self {
            heading: list.heading.to_owned(),
            summary: list.summary,
            rows: list
                .rows
                .into_iter()
                .map(|row| ShownPart::of(view, row))
                .collect(),
        }
    }
}

impl ShownPart {
    fn of(view: &View, row: PartRow) -> Self {
        Self {
            name: row.name,
            is_left_out: row.is_left_out,
            is_current: row.is_current,
            state: row.state.map(str::to_owned),
            leave_out: view.button(row.leave_out),
            spoken: row.spoken,
        }
    }
}
