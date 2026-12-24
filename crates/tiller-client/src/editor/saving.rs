use std::{mem, time::Duration};

use tiller_protocol::calls::files::Uploaded;

use super::{
    listings::{Listings, There, Version},
    macro_hunt::{depth_of, is_only_a_comment, without_a_comment},
    manuscript::{Revision, Swap},
    reading::{Around, Fetch, FetchId, Origin, Progress, Reading},
    text::Text,
};
use crate::{Download, FilePath, Question, Session, ShownTransfer, Tone, Uploads, format};

const LAST_GOOD_STATUS: u16 = 299;
const FIRST_GOOD_STATUS: u16 = 200;
const INDENTATION: &str = "    ";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct SendId(pub(super) u64);

#[derive(Clone, Debug, PartialEq)]
pub struct Sending {
    pub id: SendId,
    pub to: FilePath,
    pub text: Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownSaving {
    pub words: String,
    pub tone: Tone,
    pub fraction: Option<f64>,
}

#[derive(Debug, Default)]
pub struct Saving {
    stage: Stage,
}

#[derive(Debug, Default)]
enum Stage {
    #[default]
    Nothing,

    Checking(Target),
    AskingAboutFindings(Target, String),
    Looking(Box<Job>),
    AskingAboutTheServer(Box<Job>, Clash),
    Sending(Box<Job>, Transfer),
    Done(String),
    Failed(String),
}

#[derive(Debug)]
struct Transfer {
    sending: Sending,
    download: Download,
    was_handed_out: bool,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub path: FilePath,
    pub is_another: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clash {
    Changed,
    Gone,
    Taken,
    Pending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looked {
    NotToldYet,
    Free,
    Clashes(Clash),
}

#[derive(Debug)]
struct Job {
    target: Target,
    revision: Revision,
    text: Text,
    look: Look,
    may_replace: bool,
    knows_about_pending: bool,
}

#[derive(Debug)]
enum Look {
    File {
        listings: Listings,
        known: Option<Version>,
    },
    Macro {
        name: String,
        reading: Box<Reading>,
        known: Text,
        around: Option<Around>,
    },
}

#[derive(Debug)]
pub struct Saved {
    pub revision: Revision,
    pub origin: Origin,
    pub text: Text,
}

impl ShownSaving {
    pub const WITHOUT_THE_CHECK: &str = "Save without the check";
    pub const CALL_OFF: &str = "Do not save";
}

impl Sending {
    pub const SENT_TO: &str = "/server/files/upload";

    pub fn name(&self) -> &str {
        self.to.name()
    }

    pub fn fields(&self) -> [(&'static str, String); 2] {
        let folder = self.to.parent().unwrap_or_default();

        [
            ("root", folder.root().to_owned()),
            ("path", folder.in_its_root().to_owned()),
        ]
    }

    pub fn pieces(&self) -> impl Iterator<Item = &[u8]> {
        self.text.pieces(0..self.text.len())
    }
}

impl Saving {
    pub fn is_busy(&self) -> bool {
        !matches!(
            self.stage,
            Stage::Nothing | Stage::Done(_) | Stage::Failed(_)
        )
    }

    pub fn is_checking(&self) -> bool {
        matches!(self.stage, Stage::Checking(_))
    }

    pub fn is_done(&self) -> bool {
        matches!(self.stage, Stage::Done(_))
    }

    pub fn begin(&mut self, target: Target) {
        self.stage = Stage::Checking(target);
    }

    pub fn call_off(&mut self) {
        self.stage = Stage::Nothing;
    }

    pub fn forget_what_was_said(&mut self) {
        if !self.is_busy() {
            self.stage = Stage::Nothing;
        }
    }

    pub fn ask_about(&mut self, findings: String) {
        if let Stage::Checking(target) = &self.stage {
            self.stage = Stage::AskingAboutFindings(target.clone(), findings);
        }
    }

    pub fn target_once_checked(&self) -> Option<Target> {
        match &self.stage {
            Stage::Checking(target) => Some(target.clone()),
            _ => None,
        }
    }

    pub fn look_at_the_file(
        &mut self,
        target: Target,
        revision: Revision,
        text: Text,
        known: Option<Version>,
    ) {
        self.stage = Stage::Looking(Box::new(Job {
            target,
            revision,
            text,
            may_replace: false,
            knows_about_pending: false,
            look: Look::File {
                listings: Listings::default(),
                known,
            },
        }));
    }

    pub fn look_at_the_macro(
        &mut self,
        target: Target,
        revision: Revision,
        text: Text,
        name: &str,
        reading: Reading,
        known: Text,
    ) {
        self.stage = Stage::Looking(Box::new(Job {
            target,
            revision,
            text,
            may_replace: false,
            knows_about_pending: false,
            look: Look::Macro {
                name: name.to_owned(),
                reading: Box::new(reading),
                known,
                around: None,
            },
        }));
    }

    pub fn question(&self) -> Option<Question> {
        let (title, consequence, yes, no) = match &self.stage {
            Stage::AskingAboutFindings(target, findings) => (
                format!("Save {} as it is?", target.path.name()),
                format!("The check found:\n{findings}"),
                "Save anyway",
                "Look at it first",
            ),

            Stage::AskingAboutTheServer(job, clash) => job.question(*clash),
            _ => return None,
        };

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }

    pub fn asks_about_findings(&self) -> bool {
        matches!(self.stage, Stage::AskingAboutFindings(..))
    }

    pub fn answer(&mut self, is_agreed: bool) -> Option<Target> {
        match mem::take(&mut self.stage) {
            Stage::AskingAboutFindings(target, _) => is_agreed.then_some(target),

            Stage::AskingAboutTheServer(mut job, clash) => {
                if is_agreed {
                    if clash == Clash::Pending {
                        job.knows_about_pending = true;
                    } else {
                        job.may_replace = true;
                    }

                    self.stage = Stage::Looking(job);
                }

                None
            }

            stage => {
                self.stage = stage;
                None
            }
        }
    }

    pub fn go_on(&mut self, session: &mut Session, next_id: &mut u64, now: Duration) {
        let mut job = match mem::take(&mut self.stage) {
            Stage::Looking(job) => job,

            stage => {
                self.stage = stage;
                return;
            }
        };

        self.stage = match job.look(session, next_id, now) {
            Err(words) => Stage::Failed(words),
            Ok(Looked::NotToldYet) => Stage::Looking(job),

            Ok(Looked::Clashes(clash)) if clash == Clash::Pending || !job.may_replace => {
                Stage::AskingAboutTheServer(job, clash)
            }

            Ok(Looked::Clashes(_) | Looked::Free) => {
                *next_id += 1;

                let text = job.whole();

                let transfer = Transfer {
                    download: Download::new(job.target.path.name(), text.len() as u64, now),
                    sending: Sending {
                        id: SendId(*next_id),
                        to: job.target.path.clone(),
                        text,
                    },
                    was_handed_out: false,
                };

                Stage::Sending(job, transfer)
            }
        };
    }

    fn reading(&mut self) -> Option<&mut Reading> {
        match &mut self.stage {
            Stage::Looking(job) => match &mut job.look {
                Look::Macro { reading, .. } => Some(reading),
                Look::File { .. } => None,
            },

            _ => None,
        }
    }

    pub fn fetch_due(&mut self) -> Option<Fetch> {
        self.reading()?.due()
    }

    pub fn reading_that_waits_for(&mut self, id: FetchId) -> Option<&mut Reading> {
        self.reading().filter(|reading| reading.is_waiting_for(id))
    }

    pub fn fail(&mut self, words: String) {
        self.stage = Stage::Failed(words);
    }

    pub fn sending_due(&mut self) -> Option<Sending> {
        match &mut self.stage {
            Stage::Sending(_, transfer) if !transfer.was_handed_out => {
                transfer.was_handed_out = true;
                Some(transfer.sending.clone())
            }

            _ => None,
        }
    }

    pub fn has_sent(&mut self, id: SendId, bytes: u64) {
        if let Stage::Sending(_, transfer) = &mut self.stage
            && transfer.sending.id == id
        {
            transfer.download.has_moved(bytes);
        }
    }

    pub fn was_answered(&mut self, id: SendId, status: u16, body: &[u8]) -> Option<Saved> {
        let is_ours =
            matches!(&self.stage, Stage::Sending(_, transfer) if transfer.sending.id == id);

        if !is_ours {
            return None;
        }

        let Stage::Sending(job, transfer) = mem::take(&mut self.stage) else {
            return None;
        };

        if !(FIRST_GOOD_STATUS..=LAST_GOOD_STATUS).contains(&status) {
            self.stage = Stage::Failed(if status == 0 {
                "The connection broke before the printer answered. It may be saved or not. \
                 Save it again."
                    .to_owned()
            } else {
                Uploads::refusal(status, body)
            });
            return None;
        }

        let version = serde_json::from_slice::<Uploaded>(body)
            .ok()
            .map(|uploaded| Version::of_an_upload(&uploaded));
        let is_as_sent =
            version.is_none_or(|version| version.size == transfer.sending.text.len() as u64);

        self.stage = Stage::Done(job.done_in_words(is_as_sent));

        Some(Saved {
            revision: job.revision,
            origin: Origin {
                path: job.target.path.clone(),
                version,
                around: job.around(),
            },
            text: job.text,
        })
    }

    pub fn shown(&self, now: Duration) -> Option<ShownSaving> {
        let plain = |words: &str, tone| ShownSaving {
            words: words.to_owned(),
            tone,
            fraction: None,
        };

        Some(match &self.stage {
            Stage::Nothing | Stage::AskingAboutFindings(..) | Stage::AskingAboutTheServer(..) => {
                return None;
            }

            Stage::Checking(_) => plain("Checking the whole text before it is saved…", Tone::Quiet),
            Stage::Looking(_) => plain("Asking whether somebody else changed it…", Tone::Quiet),
            Stage::Done(words) => plain(words, Tone::Good),
            Stage::Failed(words) => plain(&format!("Not saved. {words}"), Tone::Danger),

            Stage::Sending(_, transfer) => {
                let ShownTransfer {
                    words, fraction, ..
                } = transfer.download.shown(now);

                ShownSaving {
                    words: format!("Saving, {words}"),
                    tone: Tone::Quiet,
                    fraction,
                }
            }
        })
    }
}

impl Job {
    fn look(
        &mut self,
        session: &mut Session,
        next_id: &mut u64,
        now: Duration,
    ) -> Result<Looked, String> {
        let path = &self.target.path;

        match &mut self.look {
            Look::File { listings, known } => {
                if !self.knows_about_pending
                    && path == &super::reading::main_file(session)
                    && session
                        .known()
                        .printer
                        .raw("configfile")
                        .and_then(|config| config.get("save_config_pending"))
                        .is_some_and(|pending| pending == true)
                {
                    *listings = Listings::default();
                    self.may_replace = false;
                    return Ok(Looked::Clashes(Clash::Pending));
                }

                let there = listings.version_of(session, path)?;

                if matches!(there, There::File(version) if version.is_read_only) {
                    return Err(format!("{} is read only.", path.name()));
                }

                let refused = path
                    .parent()
                    .and_then(|folder| session.refuses_files_in(&folder));

                if let Some(reason) = refused {
                    return Err(format!("{reason}."));
                }

                if session.file_in_print().as_ref() == Some(path) {
                    return Err(being_printed(path));
                }

                Ok(match (there, known, self.target.is_another) {
                    (There::NotToldYet, ..) => Looked::NotToldYet,
                    (There::Nothing, _, true) => Looked::Free,
                    (There::File(_), _, true) => Looked::Clashes(Clash::Taken),
                    (There::Nothing, _, false) => Looked::Clashes(Clash::Gone),

                    (There::File(there), Some(known), false) if path.root() == "config" => {
                        if there == *known {
                            Looked::Free
                        } else {
                            Looked::Clashes(Clash::Changed)
                        }
                    }

                    (There::File(there), Some(known), false) if there.is_same_as(*known) => {
                        Looked::Free
                    }

                    (There::File(_), _, false) => Looked::Clashes(Clash::Changed),
                })
            }

            Look::Macro {
                around: Some(_), ..
            } => Ok(Looked::Free),

            Look::Macro {
                reading,
                known,
                around,
                ..
            } => match reading.go_on(session, next_id, now) {
                Progress::Waits => Ok(Looked::NotToldYet),
                Progress::Failed(words) => Err(words),

                Progress::IsThere(origin, there) => {
                    let is_another = there.is_some_and(|there| there != *known);

                    self.target.path = origin.path;
                    *around = origin.around;
                    Ok(if is_another {
                        Looked::Clashes(Clash::Changed)
                    } else {
                        Looked::Free
                    })
                }
            },
        }
    }

    fn around(&self) -> Option<Around> {
        match &self.look {
            Look::File { .. } => None,
            Look::Macro { around, .. } => around.clone(),
        }
    }

    fn whole(&self) -> Text {
        match self.around() {
            None => self.text.clone(),

            Some(Around { before, after }) => before.followed_by(&self.text).followed_by(&after),
        }
    }

    fn done_in_words(&self, is_as_sent: bool) -> String {
        match &self.look {
            Look::Macro { .. } => "Saved. Klipper goes by it once it is restarted.".to_owned(),

            Look::File { .. } if is_as_sent => "Saved.".to_owned(),

            Look::File { .. } => {
                "Saved. The printer added to the file as it arrived, which is not shown here. \
                 Open it again to see it."
                    .to_owned()
            }
        }
    }

    fn question(&self, clash: Clash) -> (String, String, &'static str, &'static str) {
        let name = match &self.look {
            Look::Macro { name, .. } => name,
            Look::File { .. } => self.target.path.name(),
        };

        match clash {
            Clash::Pending => (
                format!("Save {name} with changes waiting in Klipper?"),
                "Klipper has settings waiting for SAVE_CONFIG. It will replace the saved block and comment out matching settings in this file. Restarting first loses the waiting changes.".to_owned(),
                "Save anyway",
                "Do not save",
            ),
            Clash::Changed => (
                format!("Replace {name}?"),
                "Somebody else changed it since it was opened here. What they changed is gone \
                 for good if this text takes its place."
                    .to_owned(),
                "Replace",
                "Keep theirs",
            ),

            Clash::Gone => (
                format!("Save {name} again?"),
                "It was deleted or moved since it was opened here.".to_owned(),
                "Save",
                "Leave it",
            ),

            Clash::Taken => (
                format!("Replace {name}?"),
                "There is a file of this name already. It is gone for good if this text takes \
                 its place."
                    .to_owned(),
                "Replace",
                "Keep it",
            ),
        }
    }
}

fn being_printed(path: &FilePath) -> String {
    format::sentence(&format!("{} is being printed", path.name()))
}

pub fn made_to_belong(text: &Text, has_more_after: bool) -> Vec<Swap> {
    let bytes = text.read(0..text.len());
    let mut swaps = Vec::new();
    let mut start = 0;

    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let is_at_the_margin = depth_of(line) == 0
            && !is_only_a_comment(line)
            && !without_a_comment(line).trim_ascii().is_empty();

        if is_at_the_margin {
            swaps.push(Swap {
                range: start..start,
                text: Text::from(INDENTATION.as_bytes()),
            });
        }

        start += line.len();
    }

    if has_more_after && !bytes.is_empty() && !bytes.ends_with(b"\n") {
        swaps.push(Swap {
            range: start..start,
            text: Text::from(b"\n".as_slice()),
        });
    }

    swaps
}
