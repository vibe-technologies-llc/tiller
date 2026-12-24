use std::time::Duration;

use super::{
    Editor, EditorReason, Formatting, ShownSaving, Stage, naming::Naming, reading::Origin,
    saving::Target, subject::Subject,
};
use crate::{Action, FilePath, Question, Reason, Session, action::server_listens};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum EditorDeed {
    Save,
    SaveAs,
    Undo,
    Redo,
    Format,
    CheckAll,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownEditorDeed {
    pub deed: EditorDeed,
    pub label: &'static str,
    pub letter: Option<char>,
    pub needs_shift: bool,
    pub refused: Option<String>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum ClipboardDeed {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl ClipboardDeed {
    pub const ALL: [Self; 4] = [Self::Cut, Self::Copy, Self::Paste, Self::SelectAll];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::SelectAll => "Select everything",
        }
    }
}

impl EditorDeed {
    pub const ALL: [Self; 6] = [
        Self::Save,
        Self::SaveAs,
        Self::Undo,
        Self::Redo,
        Self::Format,
        Self::CheckAll,
    ];

    fn label(self, has_a_selection: bool) -> &'static str {
        match self {
            Self::Save => "Save",
            Self::SaveAs => "Save as…",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Format if has_a_selection => "Tidy up the lines chosen",
            Self::Format => "Tidy up",
            Self::CheckAll => "Check the whole text",
        }
    }

    fn letter(self) -> Option<char> {
        match self {
            Self::Save | Self::SaveAs => Some('s'),
            Self::Undo | Self::Redo => Some('z'),
            Self::Format | Self::CheckAll => None,
        }
    }
}

impl Editor {
    pub fn deeds(&self, session: &Session) -> Vec<ShownEditorDeed> {
        let has_a_selection = self.manuscript.caret().has_a_selection();

        EditorDeed::ALL
            .into_iter()
            .filter(|deed| match deed {
                EditorDeed::SaveAs => self.file().is_some(),
                EditorDeed::Format => self.language().can_format(),
                EditorDeed::CheckAll => self.language().is_known(),
                _ => true,
            })
            .map(|deed| ShownEditorDeed {
                deed,
                label: deed.label(has_a_selection),
                letter: deed.letter(),
                needs_shift: matches!(deed, EditorDeed::Redo | EditorDeed::SaveAs),
                refused: self.refuses(deed, session).map(|reason| reason.to_string()),
            })
            .collect()
    }

    pub fn refuses(&self, deed: EditorDeed, session: &Session) -> Option<Reason> {
        if !self.is_open() {
            return Some(EditorReason::StillArriving.into());
        }

        let is_known = self.language().is_known();
        let is_checked = self.mistakes.is_checked_whole(self.manuscript.revision());

        let reason = match deed {
            EditorDeed::Save => return self.refuses_to_save(session),

            EditorDeed::SaveAs if self.file().is_none() => Some(EditorReason::OnlyAFile),
            EditorDeed::SaveAs => return self.refuses_to_save_at_all(session),

            EditorDeed::Undo => {
                (!self.manuscript.can_undo()).then_some(EditorReason::NothingToUndo)
            }

            EditorDeed::Redo => {
                (!self.manuscript.can_redo()).then_some(EditorReason::NothingToRedo)
            }

            EditorDeed::Format | EditorDeed::CheckAll if !is_known => {
                Some(EditorReason::NotExplained)
            }

            EditorDeed::Format if !self.language().can_format() => Some(EditorReason::NotGcode),
            EditorDeed::Format => (!matches!(self.formatting, Formatting::Nothing))
                .then_some(EditorReason::BeingFormatted),

            EditorDeed::CheckAll => {
                let is_being_checked = self.mistakes.whole.is_some() && !is_checked
                    || self.trying.keeps_waiting(self.manuscript.revision());

                is_being_checked.then_some(EditorReason::BeingChecked)
            }
        };

        reason.map(Reason::from)
    }

    pub fn refuses_at_the_clipboard(&self, deed: ClipboardDeed) -> Option<Reason> {
        let needs_a_selection = matches!(deed, ClipboardDeed::Cut | ClipboardDeed::Copy);

        if !self.is_open() {
            Some(EditorReason::StillArriving.into())
        } else if needs_a_selection && !self.manuscript.caret().has_a_selection() {
            Some(EditorReason::NothingChosen.into())
        } else {
            None
        }
    }

    fn origin(&self) -> Option<&Origin> {
        match &self.stage {
            Stage::Open { origin, .. } => Some(origin),
            _ => None,
        }
    }

    fn refuses_to_save(&self, session: &Session) -> Option<Reason> {
        if !self.is_unsaved() {
            return Some(EditorReason::NothingToSave.into());
        }

        self.refuses_to_write(&self.origin()?.path, session)
    }

    fn refuses_to_save_at_all(&self, session: &Session) -> Option<Reason> {
        if self.saving.is_busy() {
            return Some(EditorReason::BeingSaved.into());
        }

        server_listens(session.phase()).err()
    }

    fn refuses_to_write(&self, path: &FilePath, session: &Session) -> Option<Reason> {
        if let Some(reason) = self.refuses_to_save_at_all(session) {
            return Some(reason);
        }

        if session.file_in_print().as_ref() == Some(path) {
            return Some(Reason::BeingPrinted(path.name().to_owned()));
        }

        path.parent()
            .and_then(|folder| session.refuses_files_in(&folder))
    }

    pub fn press(&mut self, deed: EditorDeed, session: &Session) -> Result<(), Reason> {
        if let Some(reason) = self.refuses(deed, session) {
            return Err(reason);
        }

        match deed {
            EditorDeed::Undo => self.undo(),
            EditorDeed::Redo => self.redo(),
            EditorDeed::Format => self.format(),
            EditorDeed::CheckAll => self.check_all(),

            EditorDeed::SaveAs => {
                self.naming = self.file().map(|path| Naming::beside(path.name()));
            }

            EditorDeed::Save => {
                if let Some(path) = self.origin().map(|origin| origin.path.clone()) {
                    self.saving.begin(Target {
                        path,
                        is_another: false,
                    });
                }
            }
        }

        Ok(())
    }

    fn file(&self) -> Option<&FilePath> {
        match &self.subject {
            Some(Subject::Gcode(path)) => Some(path),
            _ => None,
        }
    }

    pub fn naming(&self) -> Option<&Naming> {
        self.naming.as_ref()
    }

    pub fn call_off_naming(&mut self) {
        self.naming = None;
    }

    pub fn problem_with_the_name(&self, name: &str, session: &Session) -> Option<Reason> {
        self.another_file(name, session).err()
    }

    pub fn save_as(&mut self, name: &str, session: &Session) -> Result<(), Reason> {
        let another = self.another_file(name, session)?;

        self.naming = None;
        self.saving.begin(Target {
            path: another,
            is_another: true,
        });

        Ok(())
    }

    fn another_file(&self, name: &str, session: &Session) -> Result<FilePath, Reason> {
        if !self.is_open() {
            return Err(EditorReason::StillArriving.into());
        }

        let Some(path) = self.file() else {
            return Err(EditorReason::OnlyAFile.into());
        };

        let name = name.trim();
        let another = path
            .parent()
            .and_then(|folder| folder.join(name))
            .filter(FilePath::has_toolpaths)
            .ok_or_else(|| Reason::UnfitName(name.to_owned()))?;

        if another == *path {
            return Err(Reason::SameName);
        }

        match self.refuses_to_write(&another, session) {
            Some(reason) => Err(reason),
            None => Ok(another),
        }
    }

    pub fn is_waiting_to_be_checked(&self) -> bool {
        self.saving.is_checking()
    }

    pub fn save_without_the_check(&mut self, session: &Session) {
        if let Some(target) = self.saving.target_once_checked() {
            self.look_before_saving(session, target);
        }
    }

    pub fn call_off_saving(&mut self) {
        if self.saving.is_checking() || self.saving.question().is_some() {
            self.saving.call_off();
        }
    }

    pub fn saving(&self, now: Duration) -> Option<ShownSaving> {
        self.saving.shown(now)
    }

    pub fn question(&self) -> Option<Question> {
        self.saving.question()
    }

    pub fn answer(&mut self, is_agreed: bool, session: &Session) {
        let is_about_findings = self.saving.asks_about_findings();

        if let Some(target) = self.saving.answer(is_agreed) {
            self.look_before_saving(session, target);
        } else if is_about_findings {
            self.go_to_the_worst_mistake();
        }
    }

    pub fn after_saving(&self) -> Option<Action> {
        let is_saved = self.saving.is_done() && !self.is_unsaved();

        (is_saved
            && matches!(
                self.language(),
                super::CodeLanguage::Macro | super::CodeLanguage::Configuration
            ))
        .then_some(Action::RestartKlipper)
    }
}
