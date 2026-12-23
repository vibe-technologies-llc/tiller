use crate::{Session, Tone, format};

#[derive(Clone, Debug, PartialEq)]
pub struct ShownJob {
    pub name: String,
    pub progress: f64,
    pub share: String,
    pub left: Option<String>,
    pub tone: Tone,
}

impl ShownJob {
    pub fn of(session: &Session) -> Option<Self> {
        let printer = session.known().printer;
        let job = printer.job();
        let is_under_way = !session.summary().is_trouble;

        printer.has_a_job().then(|| Self {
            name: job.name().to_owned(),
            progress: job.progress,
            share: format::progress(job.progress),
            left: is_under_way.then(|| format::time_left(job.time_left.best())),
            tone: if !is_under_way {
                Tone::Quiet
            } else if printer.is_paused() {
                Tone::Warning
            } else {
                Tone::Good
            },
        })
    }
}
