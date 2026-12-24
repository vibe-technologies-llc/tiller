use std::time::Duration;

use tiller_client::{Action, Deed, Dial, Printer, Session};
use tiller_link::Standing;

use super::{desk::Desk, wishes::Wishes};
use crate::{PrinterControl, PrinterZone, ShownButton, ShownDial, ShownScale};

pub struct View<'a> {
    pub session: &'a Session,
    pub standing: &'a Standing,
    pub name: &'a str,
    pub now: Duration,
    pub desk: &'a Desk,
    pub wishes: &'a Wishes,
    pub zone: Option<&'a dyn PrinterZone>,
}

impl View<'_> {
    pub fn printer(&self) -> &Printer {
        self.session.known().printer
    }

    pub fn old_since(&self) -> Option<Duration> {
        self.session.known().old_since
    }

    pub fn is_old(&self) -> bool {
        self.old_since().is_some()
    }

    pub fn refusal(&self, action: &Action) -> Option<String> {
        self.session.offer(action).reason().map(ToString::to_string)
    }

    pub fn button(&self, action: Action) -> ShownButton {
        ShownButton {
            label: action.label(),
            refused: self.refusal(&action),
            is_waiting: self.desk.is_waiting_for(&action),
            action: action.into(),
        }
    }

    pub fn labelled(&self, label: &str, action: Action) -> ShownButton {
        ShownButton {
            label: label.to_owned(),
            ..self.button(action)
        }
    }

    pub fn deed(&self, deed: &Deed) -> ShownButton {
        self.labelled(&deed.label, deed.action.clone())
    }

    pub fn seconds_east(&self) -> impl Fn(Duration) -> i32 + '_ {
        |at| {
            self.zone.map_or(0, |zone| {
                zone.seconds_east(i64::try_from(at.as_secs()).unwrap_or_default())
            })
        }
    }

    pub fn dial(&self, control: PrinterControl, dial: &Dial) -> ShownDial {
        let value = self.desk.shown(&control, dial.value);
        let scale = ShownScale::of(dial);

        ShownDial {
            shown: scale.show(value, dial.scale),
            refused: self.refusal(&control.turned_to(dial.value)),
            control,
            value,
            scale,
        }
    }
}
