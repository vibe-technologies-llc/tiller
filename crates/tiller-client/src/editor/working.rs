use std::{mem, ops::Range, sync::Arc, time::Duration};

use tiller_gcode::check::Rendering;
use tiller_protocol::calls::checks::TryMacroOut;

use super::{
    Editor, Formatting, Stage,
    caret::Caret,
    errand::{Errand, ErrandResult, Outcome, Task, Wish, one_sign_for_a_byte},
    find::SearchStage,
    manuscript::{Hand, Manuscript},
    reading::{Fetch, FetchId, Progress, Reading},
    saving::{Saved, SendId, Sending, Target, made_to_belong},
    subject::{CodeLanguage, Subject},
    text::Text,
};
use crate::{Session, ViewerError};

const REST_BEFORE_A_LOOK: Duration = Duration::from_millis(400);
const REST_BEFORE_A_WHOLE_CHECK: Duration = Duration::from_millis(1500);

#[derive(Debug)]
pub enum EditorTask {
    Fetch(Fetch),
    Send(Sending),
    Work(Box<Errand>),
}

#[derive(Debug, Default)]
pub struct EditorWork {
    pub tasks: Vec<EditorTask>,
    pub again_at: Option<Duration>,
}

impl Editor {
    pub fn go_on(&mut self, session: &mut Session, now: Duration) -> EditorWork {
        if mem::take(&mut self.was_touched) {
            self.rests_since = now;
        }

        self.go_on_opening(session, now);

        let mut work = EditorWork::default();

        self.trying
            .take_the_answer(session, self.manuscript.revision(), now);
        work.tasks
            .extend(self.go_on_checking_configuration(session, now));
        self.go_on_saving(session, now);

        let fetches = [
            match &mut self.stage {
                Stage::Opening(Some(reading)) => reading.due(),
                _ => None,
            },
            self.saving.fetch_due(),
        ];

        work.tasks
            .extend(fetches.into_iter().flatten().map(EditorTask::Fetch));
        work.tasks
            .extend(self.saving.sending_due().map(EditorTask::Send));

        if self.is_open() {
            self.find_work(&mut work, session, now);
        }

        work
    }

    fn go_on_checking_configuration(
        &mut self,
        session: &mut Session,
        now: Duration,
    ) -> Option<EditorTask> {
        let (revision, checked) = self.checked_config.as_mut()?;
        let wish = self.mistakes.whole.as_ref()?;
        let Some(Subject::Configuration(path)) = &self.subject else {
            return None;
        };

        if checked.awaiting_report {
            return None;
        }

        let until = *checked
            .until
            .get_or_insert(now + super::trying::ANSWERS_WITHIN);

        while now < until
            && let Some(body) = checked.macros.front()
        {
            let rendering = self
                .trying
                .rendering(session, *revision, now, || TryMacroOut {
                    name: body.name.clone(),
                    gcode: body.gcode.clone(),
                })?;

            self.trying.forget();

            if matches!(rendering, Rendering::NotHere) {
                break;
            }

            if matches!(
                rendering,
                Rendering::Done(_) | Rendering::NotUnderstood { .. }
            ) {
                checked.awaiting_report = true;
                return Some(EditorTask::Work(Box::new(Errand {
                    of: *revision,
                    wish: wish.clone(),
                    text: Text::from(body.gcode.as_bytes()),
                    knowledge: Arc::clone(&self.knowledge),
                    task: Task::CheckTheMacro(rendering),
                })));
            }

            checked.macros.pop_front();
        }

        self.trying.forget();

        let (revision, mut checked) = self.checked_config.take()?;

        checked.check_includes(session, path, &self.listed);
        self.mistakes
            .took_configuration(checked, revision, self.manuscript.text());
        None
    }

    fn go_on_opening(&mut self, session: &mut Session, now: Duration) {
        if let (Stage::Opening(None), Some(subject)) = (&self.stage, &self.subject) {
            self.stage = Stage::Opening(self.reading_of(subject, session));
        }

        let Stage::Opening(Some(reading)) = &mut self.stage else {
            return;
        };

        match reading.go_on(session, &mut self.last_id, now) {
            Progress::Waits => {}
            Progress::Failed(words) => self.fail_to_open(words),

            Progress::IsThere(origin, text) => {
                if let Some(text) = text {
                    text.pieces(0..text.len())
                        .for_each(|piece| self.manuscript.arrive(piece));
                }

                if matches!(self.subject, Some(Subject::Configuration(_))) {
                    self.listed = mem::take(&mut reading.listings);
                }

                self.stage = Stage::Open {
                    origin,
                    as_on_the_printer: self.manuscript.text().clone(),
                };
                self.mistakes.everything_is_new();
                self.search.look_again();
            }
        }
    }

    fn fail_to_open(&mut self, words: String) {
        self.stage = Stage::Failed(words);
        self.manuscript = Manuscript::with_room_to_undo(self.room.to_undo());
    }

    fn go_on_saving(&mut self, session: &mut Session, now: Duration) {
        if let Some(target) = self.saving.target_once_checked() {
            let is_checked = !self.language().is_known()
                || self.mistakes.is_checked_whole(self.manuscript.revision());

            if is_checked {
                match self.mistakes.worth_a_question(self.manuscript.text()) {
                    Some(findings) => self.saving.ask_about(findings),
                    None => self.look_before_saving(session, target),
                }
            }
        }

        self.saving.go_on(session, &mut self.last_id, now);
    }

    pub(super) fn look_before_saving(&mut self, session: &Session, target: Target) {
        let Stage::Open {
            origin,
            as_on_the_printer,
        } = &self.stage
        else {
            return;
        };

        let known = as_on_the_printer.clone();

        if let Some(Subject::Macro { name }) = &self.subject {
            let name = name.clone();
            let has_more_after = origin
                .around
                .as_ref()
                .is_some_and(|around| !around.after.is_empty());
            let swaps = made_to_belong(self.manuscript.text(), has_more_after);

            if !swaps.is_empty() {
                let caret = self.caret_after(&swaps);

                self.manuscript.swap_all(swaps, Hand::DoesOneThing, caret);
                self.has_changed();
            }

            self.saving.look_at_the_macro(
                target,
                self.manuscript.revision(),
                self.manuscript.text().clone(),
                &name,
                Reading::of(&Subject::Macro { name: name.clone() }, self.room, session),
                known,
            );
        } else {
            self.saving.look_at_the_file(
                target,
                self.manuscript.revision(),
                self.manuscript.text().clone(),
                self.version(),
            );
        }

        self.manuscript.end_the_group();
    }

    pub fn arrived(&mut self, id: FetchId, bytes: &[u8]) {
        if let Stage::Opening(Some(reading)) = &mut self.stage
            && reading.is_waiting_for(id)
        {
            if let Some(bytes) = reading.arrived(bytes) {
                self.manuscript.arrive(bytes);
            }
        } else if let Some(reading) = self.saving.reading_that_waits_for(id) {
            reading.arrived(bytes);
        }
    }

    pub fn fetched(&mut self, id: FetchId, outcome: Result<(), ViewerError>) {
        if let Stage::Opening(Some(reading)) = &mut self.stage
            && reading.is_waiting_for(id)
        {
            if let Err(words) = reading.ended(outcome) {
                self.fail_to_open(words);
            }
        } else if let Some(reading) = self.saving.reading_that_waits_for(id)
            && let Err(words) = reading.ended(outcome)
        {
            self.saving.fail(words);
        }
    }

    pub fn has_sent(&mut self, id: SendId, bytes: u64) {
        self.saving.has_sent(id, bytes);
    }

    pub fn sent(&mut self, id: SendId, status: u16, body: &[u8]) {
        let Some(Saved {
            revision,
            origin,
            text,
        }) = self.saving.was_answered(id, status, body)
        else {
            return;
        };

        if let Some(Subject::Gcode(path)) = &mut self.subject {
            path.clone_from(&origin.path);
        }

        self.manuscript.was_saved_as(revision);
        self.stage = Stage::Open {
            origin,
            as_on_the_printer: text,
        };
    }

    fn errand(&self, wish: Wish, task: Task) -> EditorTask {
        EditorTask::Work(Box::new(Errand {
            of: self.manuscript.revision(),
            text: self.manuscript.text().clone(),
            knowledge: Arc::clone(&self.knowledge),
            wish,
            task,
        }))
    }

    fn find_work(&mut self, work: &mut EditorWork, session: &mut Session, now: Duration) {
        let has_rested = |rest: Duration| now >= self.rests_since + rest;
        let has_paused = has_rested(REST_BEFORE_A_LOOK);
        let has_stopped = has_rested(REST_BEFORE_A_WHOLE_CHECK);
        let mut rests_wanted = Vec::new();

        if matches!(self.search.stage, SearchStage::Due) {
            if has_paused || self.search.goes_to.is_some() {
                work.tasks.push(self.begin_the_search());
            } else {
                rests_wanted.push(REST_BEFORE_A_LOOK);
            }
        }

        if matches!(self.formatting, Formatting::Due) {
            let wish = Wish::new();
            let lines = self.lines_to_format();
            let caret = self.manuscript.caret();

            let task = Task::Format {
                state: self.state_before(lines.start),
                keeps: [caret.anchor(), caret.head()],
                lines,
            };

            self.formatting = Formatting::Running(wish.clone());
            work.tasks.push(self.errand(wish, task));
        }

        if self.language().is_known() && self.mistakes.whole.is_none() {
            let is_small = self.manuscript.text().len() <= self.room.checked_whole_unasked();
            let is_a_macro = self.language() == CodeLanguage::Macro;

            let is_checked = self.mistakes.is_checked_whole(self.manuscript.revision());
            let is_due = self.mistakes.is_whole_due && is_small;
            let is_read_alone = is_a_macro && !session.tries_macros_out();
            let has_waited = has_stopped || is_read_alone && has_paused;

            let is_awaited = self.mistakes.is_asked_for || self.saving.is_checking() && !is_checked;

            if is_awaited || is_due && has_waited {
                work.tasks.extend(self.check_the_whole(session, now));
            } else if is_due {
                rests_wanted.push(if is_read_alone {
                    REST_BEFORE_A_LOOK
                } else {
                    REST_BEFORE_A_WHOLE_CHECK
                });
            }
        }

        if self.language() == CodeLanguage::Gcode
            && self.mistakes.has_lines_to_check()
            && self.mistakes.lines.is_none()
            && self.mistakes.whole.is_none()
        {
            if has_paused {
                let wish = Wish::new();
                let lines = self.mistakes.lines_to_check(self.manuscript.text());

                self.mistakes.lines = Some(wish.clone());
                work.tasks.push(self.errand(wish, Task::CheckLines(lines)));
            } else {
                rests_wanted.push(REST_BEFORE_A_LOOK);
            }
        }

        work.again_at = rests_wanted
            .into_iter()
            .map(|rest| self.rests_since + rest)
            .chain(self.trying.gives_up_at())
            .chain(
                self.checked_config
                    .as_ref()
                    .and_then(|(_, checked)| checked.until)
                    .filter(|until| *until > now),
            )
            .min();
    }

    pub(super) fn begin_the_search(&mut self) -> EditorTask {
        let wish = Wish::new();
        let from = self.manuscript.caret().range().start;

        let hunt = self.search.begin(from, wish.clone());

        self.errand(wish, Task::Find(Box::new(hunt)))
    }

    fn check_the_whole(&mut self, session: &mut Session, now: Duration) -> Option<EditorTask> {
        let task = match &self.subject {
            Some(Subject::Macro { name }) => {
                let text = self.manuscript.text();
                let question = || TryMacroOut {
                    name: name.clone(),
                    gcode: one_sign_for_a_byte(&text.read(0..text.len())),
                };

                Task::CheckTheMacro(self.trying.rendering(
                    session,
                    self.manuscript.revision(),
                    now,
                    question,
                )?)
            }

            Some(Subject::Configuration(_)) => {
                let Stage::Open {
                    as_on_the_printer, ..
                } = &self.stage
                else {
                    return None;
                };
                Task::CheckConfiguration(self.is_unsaved().then(|| as_on_the_printer.clone()))
            }

            _ => Task::CheckTheFile,
        };

        Some(self.begin_the_check(task))
    }

    pub(super) fn begin_the_check(&mut self, task: Task) -> EditorTask {
        let wish = Wish::new();

        self.mistakes.whole = Some(wish.clone());

        self.errand(wish, task)
    }

    pub fn check_all(&mut self) {
        self.mistakes.is_asked_for = !self.mistakes.is_checked_whole(self.manuscript.revision());
    }

    fn lines_to_format(&self) -> Range<usize> {
        let text = self.manuscript.text();
        let selected = self.manuscript.caret().range();

        if selected.is_empty() {
            return 0..text.len();
        }

        let ends_before_a_line = text.start_of_the_line_with(selected.end) == selected.end;
        let last = selected.end - usize::from(ends_before_a_line);

        text.start_of_the_line_with(selected.start)..text.end_with_the_break(last)
    }

    pub fn took(&mut self, done: ErrandResult) {
        if done.of != self.manuscript.revision() {
            return;
        }

        let is_awaited = |wish: Option<&Wish>| wish.is_some_and(|wish| wish.is_same_as(&done.wish));
        let text: Text = self.manuscript.text().clone();

        match done.result {
            Outcome::Configuration(mut checked) if is_awaited(self.mistakes.whole.as_ref()) => {
                self.configuration_states = mem::take(&mut checked.states);
                self.checked_config = Some((done.of, checked));
            }

            Outcome::Report(report) if is_awaited(self.mistakes.whole.as_ref()) => {
                if let Some((_, checked)) = &mut self.checked_config {
                    checked.took_macro(*report, &text);
                } else {
                    self.mistakes.took_a_report(*report, done.of, &text);
                }
            }

            Outcome::Lines { looked_at, found } if is_awaited(self.mistakes.lines.as_ref()) => {
                self.mistakes.took_lines(&looked_at, found, &text);
            }

            Outcome::Found(hunt) => {
                let is_ours = matches!(
                    &self.search.stage,
                    SearchStage::Running(wish) if wish.is_same_as(&done.wish)
                );

                if is_ours {
                    self.search.took(*hunt);

                    if let Some(direction) = self.search.goes_to.take() {
                        self.go_to_a_match(direction);
                    }
                }
            }

            Outcome::Formatted { swaps, keeps } => {
                let is_ours = matches!(
                    &self.formatting,
                    Formatting::Running(wish) if wish.is_same_as(&done.wish)
                );

                if is_ours {
                    self.formatting = Formatting::Nothing;

                    if !swaps.is_empty() {
                        let caret = Caret::selecting(keeps[0], keeps[1]);

                        self.manuscript.swap_all(swaps, Hand::DoesOneThing, caret);
                        self.has_changed();
                    }
                }
            }

            Outcome::Configuration(_) | Outcome::Report(_) | Outcome::Lines { .. } => {}
        }
    }
}
