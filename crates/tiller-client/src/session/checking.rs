use std::time::Duration;

use tiller_protocol::calls::{
    checks::{CheckFile, FileCheck},
    files::FileChange,
};

use super::{Phase, Session, TILLER, pending::Step};
use crate::{
    FilePath, Topic,
    file_check::{AskedCheck, FollowedCheck},
};

impl Session {
    pub fn checks_files(&self) -> bool {
        self.has_component(TILLER) && !self.serves_no_checks
    }

    pub fn tries_macros_out(&self) -> bool {
        self.has_component(TILLER) && !self.serves_no_trying_out
    }

    pub(crate) fn tries_no_macros_out(&mut self) {
        self.serves_no_trying_out = true;
    }

    pub fn read_check(&mut self, file: &FilePath) {
        if !file.has_toolpaths() {
            return;
        }

        let file = file.in_its_root();

        self.changes.note(Topic::Checks);

        match self.followed_check.as_mut() {
            Some(followed) if followed.asked().is_about(file) => followed.wants_an_answer(),
            _ => self.followed_check = Some(FollowedCheck::of(file)),
        }

        self.ask_for_the_followed_check();
    }

    pub(crate) fn followed_check(&self) -> Option<&AskedCheck> {
        self.followed_check.as_ref().map(FollowedCheck::asked)
    }

    pub(super) fn follow_the_check(&mut self, follow: impl FnOnce(&mut FollowedCheck)) {
        if let Some(followed) = &mut self.followed_check {
            follow(followed);
            self.ask_for_the_followed_check();
        }
    }

    pub(super) fn next_look_at_the_check(&self) -> Option<Duration> {
        self.followed_check
            .as_ref()
            .filter(|_| matches!(self.phase, Phase::Waiting | Phase::Live))
            .and_then(FollowedCheck::looks_again_at)
    }

    pub(super) fn the_check_follows_a_file(&mut self, change: &FileChange) {
        self.follow_the_check(|followed| followed.follows(change));
    }

    pub(super) fn a_file_was_checked(&mut self, file: &str) {
        self.follow_the_check(|followed| {
            if followed.asked().is_about(file) {
                followed.wants_an_answer();
            }
        });
    }

    pub(super) fn the_followed_check_took(
        &mut self,
        file: &str,
        answer: &Result<FileCheck, String>,
    ) {
        let now = self.now;

        if let Some(followed) = &mut self.followed_check
            && followed.asked().is_about(file)
        {
            followed.took(answer.clone(), now);
            self.changes.note(Topic::Checks);
        }
    }

    fn ask_for_the_followed_check(&mut self) {
        if !matches!(self.phase, Phase::Waiting | Phase::Live) || !self.checks_files() {
            return;
        }

        let due = self
            .followed_check
            .as_mut()
            .and_then(FollowedCheck::next_question);

        if let Some(file) = due {
            let call = CheckFile {
                filename: file.clone(),
            };

            self.ask(&call, Step::FileCheck { file });
            self.changes.note(Topic::Checks);
        }
    }
}
