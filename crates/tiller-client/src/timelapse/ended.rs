use tiller_protocol::calls::timelapse::RenderEvent;

use crate::{Notice, format, printer::file_name};

pub fn of_an_ended_render(event: &RenderEvent) -> Option<Notice> {
    match event {
        RenderEvent::Success { printfile, .. } => Some(Notice {
            title: match file_name(printfile) {
                "" => "The time-lapse is ready".to_owned(),
                name => format!("The time-lapse of {name} is ready"),
            },
            words: "It is on the Time-lapse page.".to_owned(),
        }),

        RenderEvent::Error { msg, .. } => Some(Notice {
            title: "The time-lapse could not be made".to_owned(),
            words: match msg.trim() {
                "" => "The server gave no reason.".to_owned(),
                words if words.ends_with(['.', '!', '?']) => words.to_owned(),
                words => format::sentence(words),
            },
        }),

        RenderEvent::Started { .. } | RenderEvent::Running { .. } | RenderEvent::Skipped { .. } => {
            None
        }
    }
}

impl Notice {
    pub(crate) fn of_a_skipped_render(words: &str) -> Self {
        Self {
            title: "The video is not made now".to_owned(),
            words: format::sentence(words.trim_end_matches('.')),
        }
    }
}
