use std::time::Duration;

use super::{
    FilePath, Files,
    path::is_a_segment,
    transfer::{Progress, ShownTransfer},
    work::{replacing, stopping},
};
use crate::{Question, Reason, Session, Tone, action::server_listens, format, words_of_a_refusal};

const MOST_ENDED_ONES_SHOWN: usize = 20;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct UploadId(u64);

impl UploadId {
    pub fn number(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadStage {
    Unchecked,
    WouldReplace,
    Waiting,
    Sending,
    Done,
    CalledOff,
    Refused(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upload {
    pub id: UploadId,
    pub folder: FilePath,
    pub name: String,
    pub size: u64,
    pub sent: u64,
    pub stage: UploadStage,
    may_replace: bool,
    began: Duration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownUpload {
    pub id: UploadId,
    pub transfer: ShownTransfer,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uploads {
    last_id: u64,
    list: Vec<Upload>,
}

impl Upload {
    pub const SENT_TO: &str = "/server/files/upload";

    pub fn fields(&self) -> [(&'static str, String); 2] {
        [
            ("root", self.folder.root().to_owned()),
            ("path", self.folder.in_its_root().to_owned()),
        ]
    }

    pub fn is_over(&self) -> bool {
        matches!(
            self.stage,
            UploadStage::Done | UploadStage::CalledOff | UploadStage::Refused(_)
        )
    }

    pub fn becomes(&self) -> Option<FilePath> {
        Some(self.folder.join(&self.name)?.once_unpacked())
    }

    fn check(&mut self, session: &Session) {
        let files = session.files();

        if let Some(reason) = session.refuses_files_in(&self.folder) {
            if reason == Reason::ReadOnly {
                self.stage = UploadStage::Refused(reason.to_string());
            }

            return;
        }

        if let Some(problem) = files.problem_in(&self.folder) {
            self.stage = UploadStage::Refused(problem.to_owned());
            return;
        }

        if !files.is_up_to_date(&self.folder) {
            return;
        }

        self.stage = match self.becomes() {
            None => UploadStage::Refused(Reason::UnfitName(self.name.clone()).to_string()),

            Some(path) => self.against(session, files, &path),
        };
    }

    fn against(&self, session: &Session, files: &Files, path: &FilePath) -> UploadStage {
        let refused = |reason: Reason| UploadStage::Refused(reason.to_string());

        match files.item(path) {
            None => UploadStage::Waiting,

            Some(there) if there.is_folder() => refused(Reason::NameTaken(path.name().to_owned())),

            Some(_) if session.file_in_print().as_ref() == Some(path) => {
                refused(Reason::BeingPrinted(path.name().to_owned()))
            }

            Some(_) if self.may_replace => UploadStage::Waiting,
            Some(_) => UploadStage::WouldReplace,
        }
    }

    fn shown(&self, now: Duration) -> ShownUpload {
        let transfer = ShownTransfer {
            name: self.name.clone(),
            words: self.words(now),
            fraction: (self.stage == UploadStage::Sending).then(|| self.progress(now).fraction()),
            tone: match self.stage {
                UploadStage::Refused(_) => Tone::Danger,
                UploadStage::Sending | UploadStage::Done => Tone::Good,
                _ => Tone::Quiet,
            },
            can_be_called_off: !self.is_over(),
        };

        ShownUpload {
            id: self.id,
            transfer,
        }
    }

    fn progress(&self, now: Duration) -> Progress {
        Progress {
            moved: self.sent,
            size: self.size,
            spent: now.saturating_sub(self.began),
        }
    }

    fn words(&self, now: Duration) -> String {
        let size = format::size(self.size);

        match &self.stage {
            UploadStage::Unchecked => "Looking whether the name is free".to_owned(),
            UploadStage::WouldReplace => "There is a file of this name".to_owned(),
            UploadStage::Waiting => format!("Waiting, {size}"),
            UploadStage::Done => format!("Uploaded, {size}"),
            UploadStage::CalledOff => "Called off".to_owned(),
            UploadStage::Refused(words) => words.clone(),

            UploadStage::Sending if self.sent >= self.size => {
                "Sent. The server reads it".to_owned()
            }

            UploadStage::Sending => self.progress(now).in_words(),
        }
    }
}

impl Uploads {
    pub const LOST: &str = "The connection broke before the whole file was there.";
    pub const NO_FOLDERS: &str = "A folder cannot be uploaded, only the files in it.";

    pub fn invitation(session: &Session, folder: &FilePath) -> String {
        match session.refuses_files_in(folder) {
            Some(reason) => reason.to_string(),
            None => format!("Drop to upload into {}", folder.title()),
        }
    }

    pub fn stopping(names: &[&str]) -> Option<Question> {
        let (title, consequence, yes, no) = stopping(names)?;

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }

    pub fn refusal(status: u16, body: &[u8]) -> String {
        match (status, words_of_a_refusal(body)) {
            (_, Some(words)) => words,
            (0, None) => Self::LOST.to_owned(),
            (status, None) => format!("The server refused it with status {status}."),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn is_busy(&self) -> bool {
        self.list.iter().any(|upload| !upload.is_over())
    }

    pub fn is_sending(&self) -> bool {
        self.list
            .iter()
            .any(|upload| upload.stage == UploadStage::Sending)
    }

    pub fn folders_to_read(&self, session: &Session) -> Vec<FilePath> {
        let mut folders: Vec<_> = self
            .list
            .iter()
            .filter(|upload| {
                matches!(upload.stage, UploadStage::Unchecked | UploadStage::Waiting)
                    && !session.files().is_up_to_date(&upload.folder)
            })
            .map(|upload| upload.folder.clone())
            .collect();

        folders.dedup();
        folders
    }

    pub fn get(&self, id: UploadId) -> Option<&Upload> {
        self.list.iter().find(|upload| upload.id == id)
    }

    pub fn numbered(&self, number: u64) -> Option<&Upload> {
        self.list.iter().find(|upload| upload.id.number() == number)
    }

    pub fn shown(&self, now: Duration) -> Vec<ShownUpload> {
        self.list.iter().map(|upload| upload.shown(now)).collect()
    }

    pub fn words(&self) -> String {
        let left = self.list.iter().filter(|upload| !upload.is_over()).count();
        let refused = self
            .list
            .iter()
            .filter(|upload| matches!(upload.stage, UploadStage::Refused(_)))
            .count();

        match (left, refused) {
            (0, 0) => "Nothing left to upload".to_owned(),
            (0, _) => format!("{} not uploaded", format::counted(refused, "file")),
            _ => format!("Uploading, {} left", format::counted(left, "file")),
        }
    }

    pub fn add(&mut self, folder: &FilePath, name: &str, size: u64) -> UploadId {
        let id = self.take_in(folder, name, size);

        if !is_a_segment(name) {
            self.end(id, Err(Reason::UnfitName(name.to_owned()).to_string()));
        }

        id
    }

    pub fn add_refused(&mut self, folder: &FilePath, name: &str, words: String) -> UploadId {
        let id = self.take_in(folder, name, 0);

        self.end(id, Err(words));
        id
    }

    fn take_in(&mut self, folder: &FilePath, name: &str, size: u64) -> UploadId {
        let ended = self.list.iter().filter(|upload| upload.is_over()).count();

        if ended >= MOST_ENDED_ONES_SHOWN
            && let Some(oldest) = self.list.iter().position(Upload::is_over)
        {
            self.list.remove(oldest);
        }

        self.last_id += 1;

        let id = UploadId(self.last_id);

        self.list.push(Upload {
            id,
            size,
            name: name.to_owned(),
            folder: folder.clone(),
            sent: 0,
            stage: UploadStage::Unchecked,
            may_replace: false,
            began: Duration::ZERO,
        });

        id
    }

    pub fn check(&mut self, session: &Session) {
        for upload in &mut self.list {
            if upload.stage == UploadStage::Unchecked {
                upload.check(session);
            }
        }
    }

    pub fn question(&self) -> Option<Question> {
        let asking: Vec<_> = self
            .list
            .iter()
            .filter(|upload| upload.stage == UploadStage::WouldReplace)
            .collect();
        let folder = &asking.first()?.folder;

        let replaced: Vec<_> = asking
            .iter()
            .filter(|upload| upload.folder == *folder)
            .filter_map(|upload| upload.becomes())
            .collect();
        let (title, consequence, yes, no) = replacing(&replaced, folder)?;

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }

    pub fn answer(&mut self, is_agreed: bool) {
        let asking = |upload: &&mut Upload| upload.stage == UploadStage::WouldReplace;
        let Some(folder) = self
            .list
            .iter_mut()
            .find(|upload| asking(upload))
            .map(|upload| upload.folder.clone())
        else {
            return;
        };

        for upload in self.list.iter_mut().filter(asking) {
            if upload.folder != folder {
                continue;
            }

            upload.may_replace = is_agreed;
            upload.stage = if is_agreed {
                UploadStage::Waiting
            } else {
                UploadStage::CalledOff
            };
        }
    }

    pub fn begin_the_next(&mut self, session: &Session, now: Duration) -> Option<Upload> {
        if self.is_sending() || server_listens(session.phase()).is_err() {
            return None;
        }

        while let Some(next) = self
            .list
            .iter_mut()
            .find(|upload| upload.stage == UploadStage::Waiting)
        {
            if !session.files().is_up_to_date(&next.folder) {
                return None;
            }

            next.check(session);

            if next.stage == UploadStage::Waiting {
                next.stage = UploadStage::Sending;
                next.began = now;
                return Some(next.clone());
            }
        }

        None
    }

    pub fn has_sent(&mut self, id: UploadId, bytes: u64) {
        if let Some(upload) = self.find(id)
            && upload.stage == UploadStage::Sending
        {
            upload.sent = bytes.min(upload.size);
        }
    }

    pub fn end(&mut self, id: UploadId, outcome: Result<(), String>) {
        if let Some(upload) = self.find(id)
            && !upload.is_over()
        {
            upload.stage = match outcome {
                Ok(()) => UploadStage::Done,
                Err(words) => UploadStage::Refused(words),
            };
        }
    }

    pub fn call_off(&mut self, id: UploadId) {
        if let Some(upload) = self.find(id)
            && !upload.is_over()
        {
            upload.stage = UploadStage::CalledOff;
        }
    }

    pub fn put_away(&mut self) {
        self.list.retain(|upload| !upload.is_over());
    }

    fn find(&mut self, id: UploadId) -> Option<&mut Upload> {
        self.list.iter_mut().find(|upload| upload.id == id)
    }
}
