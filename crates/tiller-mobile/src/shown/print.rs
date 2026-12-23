use tiller_client::{Action, PrintedObject, ShownJob, format};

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
pub struct ShownPart {
    pub name: String,
    pub is_left_out: bool,
    pub is_current: bool,
    pub leave_out: ShownButton,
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
            parts: printer
                .printed_objects()
                .iter()
                .map(|part| ShownPart::of(view, part))
                .collect(),
        })
    }
}

impl ShownPart {
    fn of(view: &View, part: &PrintedObject) -> Self {
        Self {
            name: part.name.clone(),
            is_left_out: part.is_excluded,
            is_current: part.is_current,
            leave_out: view.button(Action::ExcludeObject {
                name: part.name.clone(),
            }),
        }
    }
}
