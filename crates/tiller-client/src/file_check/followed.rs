use std::time::Duration;

use tiller_protocol::calls::{checks::FileCheck, files::FileChange};

use super::AskedCheck;

const LOOKED_AGAIN_AFTER: Duration = Duration::from_secs(2);
const LOOKED_AGAIN_AT_LAST_AFTER: Duration = Duration::from_secs(60);

#[derive(Clone, Debug)]
pub struct FollowedCheck {
    asked: AskedCheck,
    is_due: bool,
    looks_again_at: Option<Duration>,
    pause: Duration,
}

impl FollowedCheck {
    pub fn of(file: &str) -> Self {
        Self {
            asked: AskedCheck::about(file),
            is_due: true,
            looks_again_at: None,
            pause: LOOKED_AGAIN_AFTER,
        }
    }

    pub fn asked(&self) -> &AskedCheck {
        &self.asked
    }

    pub fn wants_an_answer(&mut self) {
        self.is_due = true;
        self.pause = LOOKED_AGAIN_AFTER;
    }

    pub fn starts_over(&mut self) {
        self.asked.starts_over();
        self.wants_an_answer();
    }

    pub fn follows(&mut self, change: &FileChange) {
        if self.asked.is_touched_by(change) {
            self.starts_over();
        }
    }

    pub fn lost(&mut self) {
        self.looks_again_at = None;
        self.wants_an_answer();
    }

    pub fn next_question(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.is_due) {
            return None;
        }

        self.looks_again_at = None;
        Some(self.asked.file().to_owned())
    }

    pub fn looks_again_at(&self) -> Option<Duration> {
        self.looks_again_at
    }

    pub fn look_again_if_time(&mut self, now: Duration) {
        if self.looks_again_at.take_if(|then| *then <= now).is_some() {
            self.is_due = true;
        }
    }

    pub fn took(&mut self, answer: Result<FileCheck, String>, now: Duration) {
        self.asked.took(answer);

        if self.asked.is_still_to_come() {
            self.looks_again_at = Some(now + self.pause);
            self.pause = (self.pause * 2).min(LOOKED_AGAIN_AT_LAST_AFTER);
        }
    }
}
