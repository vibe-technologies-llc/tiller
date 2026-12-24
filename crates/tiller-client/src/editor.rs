mod caret;
mod configuration;
mod deeds;
mod errand;
mod examples;
mod find;
mod ink;
mod knowledge;
mod listings;
mod lookup;
mod macro_hunt;
mod manuscript;
mod mistakes;
mod moving;
mod naming;
mod parts;
mod reading;
mod reason;
mod room;
mod rows;
mod saving;
mod scroll;
mod shown;
mod subject;
mod suggestions;
mod text;
mod trying;
mod typing;
mod walking;
mod working;

use std::{sync::Arc, time::Duration};

pub use self::{
    caret::{Caret, CaretStep, Removal},
    deeds::{ClipboardDeed, EditorDeed, ShownEditorDeed},
    errand::{Errand, ErrandResult, ErrandRun},
    find::{Direction, Search},
    ink::{CodeInk, InkSpan},
    knowledge::EditorKnowledge,
    lookup::{FoundInstruction, ShownExplanation, ShownParameter, code_within},
    mistakes::{Mistakes, ShownMistake, Underline},
    naming::Naming,
    parts::RowPart,
    reading::{Fetch, FetchId},
    reason::EditorReason,
    room::EditorRoom,
    rows::{InputWindow, ShownRow},
    saving::{SendId, Sending, ShownSaving},
    scroll::{Scroll, Thumb},
    subject::{CodeLanguage, Subject, WayBack},
    suggestions::Suggestions,
    text::Text,
    working::{EditorTask, EditorWork},
};
use self::{
    listings::Version,
    lookup::found_by_meaning,
    manuscript::Manuscript,
    reading::{Origin, Reading},
    rows::KnownState,
    saving::Saving,
    trying::TryingOut,
};
use crate::{Question, Session, ShownTransfer, action::server_listens};

#[derive(Debug, Default)]
pub struct Editor {
    room: EditorRoom,
    subject: Option<Subject>,
    stage: Stage,
    manuscript: Manuscript,
    composed: Option<std::ops::Range<usize>>,
    scroll: Scroll,
    state: Option<KnownState>,
    configuration_states: Vec<KnownState>,
    knowledge: Arc<EditorKnowledge>,
    search: Search,
    suggestions: Suggestions,
    mistakes: Mistakes,
    formatting: Formatting,
    saving: Saving,
    listed: listings::Listings,
    checked_config: Option<(manuscript::Revision, configuration::Checked)>,
    naming: Option<Naming>,
    trying: TryingOut,
    was_touched: bool,
    rests_since: Duration,
    last_id: u64,
}

#[derive(Debug, Default)]
enum Stage {
    #[default]
    Nothing,

    Opening(Option<Box<Reading>>),

    Open {
        origin: Origin,
        as_on_the_printer: Text,
    },

    Failed(String),
}

#[derive(Clone, Debug, Default)]
enum Formatting {
    #[default]
    Nothing,
    Due,
    Running(errand::Wish),
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorBlank {
    pub title: String,
    pub words: String,
    pub transfer: Option<ShownTransfer>,
    pub can_be_tried_again: bool,
}

impl EditorBlank {
    pub const TRY_AGAIN: &str = "Try again";
}

impl Editor {
    pub const DEEDS: &str = "What can be done with the text";
    pub const NAME: &str = "Editor";
    pub const PUT_AWAY: &str = "Put away";

    pub fn within(room: EditorRoom) -> Self {
        Self {
            room,
            manuscript: Manuscript::with_room_to_undo(room.to_undo()),
            ..Self::default()
        }
    }

    pub fn open(&mut self, session: &Session, subject: Subject) {
        self.call_everything_off();

        *self = Self {
            stage: Stage::Opening(self.reading_of(&subject, session)),
            subject: Some(subject),
            knowledge: Arc::clone(&self.knowledge),
            last_id: self.last_id,
            scroll: self.scroll.at_the_top(),
            ..Self::within(self.room)
        };
    }

    fn reading_of(&self, subject: &Subject, session: &Session) -> Option<Box<Reading>> {
        server_listens(session.phase())
            .is_ok()
            .then(|| Box::new(Reading::of(subject, self.room, session)))
    }

    pub fn close(&mut self) {
        self.call_everything_off();

        *self = Self {
            knowledge: Arc::clone(&self.knowledge),
            last_id: self.last_id,
            scroll: self.scroll.at_the_top(),
            ..Self::within(self.room)
        };
    }

    fn call_everything_off(&mut self) {
        self.mistakes.call_off();
        self.search.look_for("", false);

        if let Formatting::Running(wish) = &self.formatting {
            wish.call_off();
        }
    }

    pub fn subject(&self) -> Option<&Subject> {
        self.subject.as_ref()
    }

    pub fn title(&self) -> &str {
        self.subject.as_ref().map_or("", Subject::title)
    }

    pub fn language(&self) -> CodeLanguage {
        self.subject
            .as_ref()
            .map_or(CodeLanguage::Unexplained, Subject::language)
    }

    pub fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Open { .. })
    }

    pub fn is_unsaved(&self) -> bool {
        self.is_open() && !self.manuscript.is_saved()
    }

    pub fn text(&self) -> &Text {
        self.manuscript.text()
    }

    pub fn knows(&mut self, knowledge: Arc<EditorKnowledge>) {
        self.knowledge = knowledge;
        self.mistakes.call_off();
        self.mistakes.everything_is_new();
        self.checked_config = None;
        self.trying.forget();
    }

    pub fn blank(&self, now: Duration) -> Option<EditorBlank> {
        let title = self.title();

        match &self.stage {
            Stage::Open { .. } => None,

            Stage::Nothing => Some(EditorBlank {
                title: "Nothing is open".to_owned(),
                words: "The menu of a file on the files page opens it here.".to_owned(),
                transfer: None,
                can_be_tried_again: false,
            }),

            Stage::Opening(reading) => Some(EditorBlank {
                title: format!("Opening {title}"),
                words: "It can be changed once all of it is here.".to_owned(),
                transfer: reading.as_ref().and_then(|reading| reading.shown(now)),
                can_be_tried_again: false,
            }),

            Stage::Failed(words) => Some(EditorBlank {
                title: format!("{title} was not opened"),
                words: words.clone(),
                transfer: None,
                can_be_tried_again: true,
            }),
        }
    }

    pub fn try_again(&mut self, session: &Session) {
        if let (Stage::Failed(_), Some(subject)) = (&self.stage, self.subject.clone()) {
            self.open(session, subject);
        }
    }

    pub fn leaving(&self) -> Option<Question> {
        self.is_unsaved().then(|| Question {
            title: format!("Leave {} without saving?", self.title()),
            consequence: "What was changed since it was last saved is gone for good.".to_owned(),
            yes: "Leave".to_owned(),
            no: "Stay".to_owned(),
            is_provisional: false,
        })
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    pub fn suggestions(&self) -> &Suggestions {
        &self.suggestions
    }

    pub fn look_up(&self, words: &str) -> Vec<FoundInstruction> {
        found_by_meaning(words, &self.knowledge)
    }

    pub fn mistakes(&self) -> Vec<ShownMistake> {
        (0..self.mistakes.len())
            .filter_map(|index| self.mistakes.shown(index, self.manuscript.text()))
            .collect()
    }

    pub fn mistakes_in_words(&self) -> String {
        if self.trying.keeps_waiting(self.manuscript.revision()) {
            Mistakes::CHECKING.to_owned()
        } else if self.language().is_known() {
            self.mistakes.in_words(self.manuscript.revision())
        } else {
            format!("{}.", EditorReason::NotExplained)
        }
    }

    fn version(&self) -> Option<Version> {
        match &self.stage {
            Stage::Open { origin, .. } => origin.version,
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
