use std::time::Duration;

use crate::{Tone, format};

const BEFORE_IT_CAN_BE_TOLD: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq)]
pub struct ShownTransfer {
    pub name: String,
    pub words: String,
    pub fraction: Option<f64>,
    pub tone: Tone,
    pub can_be_called_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub name: String,
    size: Option<u64>,
    moved: u64,
    began: Duration,
    ended: Option<Result<(), String>>,
}

pub(super) struct Progress {
    pub moved: u64,
    pub size: u64,
    pub spent: Duration,
}

impl Progress {
    pub fn fraction(&self) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let fraction = self.moved as f64 / self.size as f64;

        if self.size == 0 {
            1.0
        } else {
            fraction.min(1.0)
        }
    }

    pub fn in_words(&self) -> String {
        let fraction = self.fraction();
        let size = format::size(self.size);
        let left = self.spent.as_secs_f64() / fraction * (1.0 - fraction);

        match Duration::try_from_secs_f64(left) {
            Ok(left) if self.spent >= BEFORE_IT_CAN_BE_TOLD && fraction > 0.0 => format!(
                "{} of {size}, {} left",
                format::whole_progress(fraction),
                format::duration(left)
            ),
            _ => format!("{} of {size}", format::whole_progress(fraction)),
        }
    }
}

impl Download {
    pub fn new(name: &str, size: u64, now: Duration) -> Self {
        Self {
            name: name.to_owned(),
            size: Some(size),
            moved: 0,
            began: now,
            ended: None,
        }
    }

    pub fn of_unknown_size(name: &str, now: Duration) -> Self {
        Self {
            name: name.to_owned(),
            size: None,
            moved: 0,
            began: now,
            ended: None,
        }
    }

    pub fn has_moved(&mut self, bytes: u64) {
        self.moved = bytes;
    }

    pub fn is_as_large_as(&mut self, size: u64) {
        self.size = Some(size);
    }

    pub fn end(&mut self, outcome: Result<(), String>) {
        self.ended = Some(outcome);
    }

    pub fn is_over(&self) -> bool {
        self.ended.is_some()
    }

    pub fn shown(&self, now: Duration) -> ShownTransfer {
        let progress = self.size.map(|size| Progress {
            moved: self.moved,
            size,
            spent: now.saturating_sub(self.began),
        });
        let (words, tone) = match &self.ended {
            None => (
                match &progress {
                    Some(progress) => progress.in_words(),
                    None => format!("{} downloaded", format::size(self.moved)),
                },
                Tone::Good,
            ),
            Some(Ok(())) => (
                format!("Downloaded, {}", format::size(self.moved)),
                Tone::Good,
            ),
            Some(Err(words)) => (words.clone(), Tone::Danger),
        };

        ShownTransfer {
            name: self.name.clone(),
            words,
            fraction: (!self.is_over())
                .then(|| progress.as_ref().map(Progress::fraction))
                .flatten(),
            tone,
            can_be_called_off: !self.is_over(),
        }
    }
}
