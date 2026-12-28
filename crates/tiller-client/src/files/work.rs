use std::collections::{BTreeSet, VecDeque};

use serde_json::Value;
use tiller_protocol::{
    Call, RpcError,
    calls::{
        files::{CreateDirectory, DeleteDirectory, DeleteFile, MoveFile},
        job_queue::QueueJobs,
    },
};

use super::{FileItem, FilePath, Files, path::is_a_segment, search::many};
use crate::{
    Action, Effect, Offer, Question, Reason, Session, action::server_listens, format,
    ticket::Settle,
};

const JOB_QUEUE: &str = "job_queue";
const NAMES_TOLD: usize = 3;
const MOST_AT_ONCE: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileWork {
    Delete {
        items: Vec<FilePath>,
        holding: Option<Holding>,
    },
    Move {
        items: Vec<FilePath>,
        to: FilePath,
    },
    Rename {
        item: FilePath,
        name: String,
    },
    NewFolder {
        folder: FilePath,
        name: String,
    },
    Enqueue {
        files: Vec<FilePath>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holding {
    files: usize,
    folders: usize,
    size: u64,
    is_all: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Task {
    DeleteFile(DeleteFile),
    DeleteDirectory(DeleteDirectory),
    Move(MoveFile),
    NewFolder(CreateDirectory),
    Enqueue(QueueJobs),
}

pub(crate) struct Batch {
    pub id: i64,
    pub caller: Box<dyn Settle>,
    left: VecDeque<Task>,
    under_way: usize,
    count: usize,
    refusals: Vec<(String, RpcError)>,
}

impl Task {
    pub fn method(&self) -> &'static str {
        match self {
            Self::DeleteFile(_) => DeleteFile::METHOD,
            Self::DeleteDirectory(_) => DeleteDirectory::METHOD,
            Self::Move(_) => MoveFile::METHOD,
            Self::NewFolder(_) => CreateDirectory::METHOD,
            Self::Enqueue(_) => QueueJobs::METHOD,
        }
    }

    pub fn about(&self) -> String {
        let path = match self {
            Self::DeleteFile(call) => &call.path,
            Self::DeleteDirectory(call) => &call.path,
            Self::Move(call) => &call.source,
            Self::NewFolder(call) => &call.path,
            Self::Enqueue(_) => return String::new(),
        };

        path.rsplit('/').next().unwrap_or(path).to_owned()
    }
}

impl Batch {
    pub fn new(id: i64, caller: Box<dyn Settle>, tasks: Vec<Task>) -> Self {
        Self {
            count: tasks.len(),
            left: tasks.into(),
            under_way: 0,
            refusals: Vec::new(),
            id,
            caller,
        }
    }

    pub fn next(&mut self) -> Option<Task> {
        if self.under_way >= MOST_AT_ONCE {
            return None;
        }

        let task = self.left.pop_front()?;

        self.under_way += 1;
        Some(task)
    }

    pub fn answered(&mut self, about: String, answer: Result<Value, RpcError>) {
        self.under_way -= 1;

        if let Err(refusal) = answer {
            self.refusals.push((about, refusal));
        }
    }

    pub fn is_done(&self) -> bool {
        self.under_way == 0 && self.left.is_empty()
    }

    pub fn end(self) -> (i64, Box<dyn Settle>, Result<Value, RpcError>) {
        let refused = self.refusals.len();
        let first = self.refusals.into_iter().next();

        let answer = match first {
            None => Ok(Value::from("ok")),
            Some((_, refusal)) if self.count == 1 => Err(refusal),
            Some((name, refusal)) => Err(RpcError {
                message: format!(
                    "{refused} of {} were refused. {name}: {}",
                    self.count, refusal.message
                ),
                ..refusal
            }),
        };

        (self.id, self.caller, answer)
    }
}

impl Holding {
    pub(super) fn of(files: &Files, folders: &[&FilePath]) -> Self {
        let mut holding = Self {
            is_all: folders.iter().all(|folder| files.is_whole_below(folder)),
            ..Self::default()
        };

        for item in folders
            .iter()
            .flat_map(|folder| files.items_below(folder))
            .filter(|item| !item.path.holds_pictures())
        {
            if item.is_folder() {
                holding.folders += 1;
            } else {
                holding.files += 1;
                holding.size = holding.size.saturating_add(item.size.unwrap_or_default());
            }
        }

        holding
    }

    fn words(self) -> Option<String> {
        let holds = format!(
            "{}, {}",
            many(self.files, self.folders),
            format::size(self.size)
        );

        match (self.files + self.folders, self.is_all) {
            (0, true) => None,
            (0, false) => Some("everything in it".to_owned()),
            (_, true) => Some(holds),
            (_, false) => Some(format!("at least {holds}")),
        }
    }
}

impl FileWork {
    pub fn delete(session: &Session, items: impl IntoIterator<Item = FilePath>) -> Action {
        let items = without_what_lies_in_another(items);
        let files = session.files();

        let folders: Vec<_> = items
            .iter()
            .filter(|path| files.item(path).is_some_and(|item| item.is_folder()))
            .collect();
        let holding = (!folders.is_empty()).then(|| Holding::of(files, &folders));

        Action::Files(Self::Delete { items, holding })
    }

    pub fn move_to(items: impl IntoIterator<Item = FilePath>, to: FilePath) -> Action {
        Action::Files(Self::Move {
            items: without_what_lies_in_another(items),
            to,
        })
    }

    pub fn rename(item: FilePath, name: &str) -> Action {
        Action::Files(Self::Rename {
            item,
            name: name.trim().to_owned(),
        })
    }

    pub fn new_folder(folder: FilePath, name: &str) -> Action {
        Action::Files(Self::NewFolder {
            folder,
            name: name.trim().to_owned(),
        })
    }

    pub fn enqueue(files: impl IntoIterator<Item = FilePath>) -> Action {
        Action::Files(Self::Enqueue {
            files: files.into_iter().collect(),
        })
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Delete { .. } => "Delete",
            Self::Move { .. } => "Move",
            Self::Rename { .. } => "Rename",
            Self::NewFolder { .. } => "New folder",
            Self::Enqueue { .. } => "Add to queue",
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.tasks(session), self.question(session)) {
            (Err(reason), _) => Offer::Refused(reason),
            (Ok(_), Some(question)) => Offer::Ask(question),
            (Ok(_), None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        self.tasks(session)?;

        let (title, words) = match self.question(session) {
            Some(question) => (question.title, question.consequence),
            None => (format!("{}?", self.label()), String::new()),
        };

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    pub(crate) fn tasks(&self, session: &Session) -> Result<Vec<Task>, Reason> {
        server_listens(session.phase())?;

        let files = session.files();

        match self {
            Self::Delete { items, .. } => each(items, |path| {
                let item = may_go(session, path)?;

                Ok(if item.is_folder() {
                    Task::DeleteDirectory(DeleteDirectory {
                        path: path.to_string(),
                        force: true,
                    })
                } else {
                    Task::DeleteFile(DeleteFile {
                        path: path.to_string(),
                    })
                })
            }),

            Self::Move { items, to } => {
                may_come_into(files, to)?;

                each(items, |path| {
                    may_go(session, path)?;

                    if path.parent().as_ref() == Some(to) {
                        return Err(Reason::AlreadyThere(path.name().to_owned()));
                    }

                    if path.covers(to) {
                        return Err(Reason::IntoItself(path.name().to_owned()));
                    }

                    let there = to
                        .join(path.name())
                        .ok_or_else(|| Reason::UnfitName(path.name().to_owned()))?;

                    fits_the_place(session, path, &there)?;
                    Ok(moving(path, &there))
                })
            }

            Self::Rename { item, name } => {
                may_go(session, item)?;

                let there = item
                    .parent()
                    .filter(|_| is_a_segment(name))
                    .and_then(|folder| folder.join(name))
                    .ok_or_else(|| Reason::UnfitName(name.clone()))?;

                if there == *item {
                    return Err(Reason::SameName);
                }

                if files.item(&there).is_some() {
                    return Err(Reason::NameTaken(name.clone()));
                }

                Ok(vec![moving(item, &there)])
            }

            Self::NewFolder { folder, name } => {
                may_come_into(files, folder)?;

                let there = folder
                    .join(name)
                    .ok_or_else(|| Reason::UnfitName(name.clone()))?;

                if files.item(&there).is_some() {
                    return Err(Reason::NameTaken(name.clone()));
                }

                Ok(vec![Task::NewFolder(CreateDirectory {
                    path: there.to_string(),
                })])
            }

            Self::Enqueue { files } => {
                if session.server().is_some() && !session.has_component(JOB_QUEUE) {
                    return Err(Reason::NoQueue);
                }

                if files.is_empty() {
                    return Err(Reason::NothingChosen);
                }

                if let Some(other) = files.iter().find(|path| !path.is_a_gcode()) {
                    return Err(Reason::NotPrintable(other.name().to_owned()));
                }

                Ok(vec![Task::Enqueue(QueueJobs {
                    filenames: files
                        .iter()
                        .map(|path| path.in_its_root().to_owned())
                        .collect(),
                    reset: false,
                })])
            }
        }
    }

    fn question(&self, session: &Session) -> Option<Question> {
        let files = session.files();

        let (title, consequence, yes, no) = match self {
            Self::Delete { items, holding } => {
                let folders = items
                    .iter()
                    .filter(|path| files.item(path).is_some_and(|item| item.is_folder()))
                    .count();

                let title = match items.as_slice() {
                    [one] if folders == 1 => format!("Delete the folder {}?", one.name()),
                    [one] => format!("Delete {}?", one.name()),
                    _ => format!("Delete {}?", many(items.len() - folders, folders)),
                };
                let below = holding.and_then(Holding::words);
                let consequence = match (items.as_slice(), below) {
                    ([_], None) if folders == 1 => {
                        "The folder is gone for good. Nothing is in it.".to_owned()
                    }

                    ([_], None) => "The file is gone for good.".to_owned(),

                    ([_], Some(below)) => {
                        format!("The folder is gone for good, and with it {below}.")
                    }

                    (_, None) => format!("{} are gone for good.", some_of(&names_of(items))),

                    (_, Some(below)) => format!(
                        "{} are gone for good, and with them {below}.",
                        some_of(&names_of(items))
                    ),
                };

                (title, consequence, "Delete", "Keep")
            }

            Self::Move { items, to } => {
                let replaced: Vec<_> = items
                    .iter()
                    .filter_map(|path| files.item(&to.join(path.name())?))
                    .map(|item| item.path.clone())
                    .collect();

                replacing(&replaced, to)?
            }

            Self::Rename { .. } | Self::NewFolder { .. } | Self::Enqueue { .. } => return None,
        };

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }
}

impl Session {
    pub(crate) fn file_in_print(&self) -> Option<FilePath> {
        let printer = self.printer();
        let job = printer.job();

        (job.is_active() || printer.is_paused())
            .then(|| FilePath::of_a_gcode(&job.file))
            .flatten()
            .filter(|path| !path.is_root())
    }

    pub fn refuses_files_in(&self, folder: &FilePath) -> Option<Reason> {
        server_listens(self.phase())
            .and_then(|()| {
                if self.files().may_be_changed(folder) {
                    Ok(())
                } else {
                    Err(Reason::ReadOnly)
                }
            })
            .err()
    }
}

pub(super) fn replacing(
    replaced: &[FilePath],
    folder: &FilePath,
) -> Option<(String, String, &'static str, &'static str)> {
    let place = folder.title();

    match replaced {
        [] => None,

        [one] => Some((
            format!("Replace {} in {place}?", one.name()),
            "The file of that name there is gone for good.".to_owned(),
            "Replace",
            "Keep it",
        )),

        many => Some((
            format!(
                "Replace {} in {place}?",
                format::counted(many.len(), "file")
            ),
            format!("{} there are gone for good.", some_of(&names_of(many))),
            "Replace",
            "Keep them",
        )),
    }
}

pub(super) fn stopping(names: &[&str]) -> Option<(String, String, &'static str, &'static str)> {
    match names {
        [] => None,

        [one] => Some((
            format!("Stop moving {one}?"),
            "It is called off, and is not begun again.".to_owned(),
            "Stop it",
            "Keep going",
        )),

        many => Some((
            format!("Stop moving {}?", format::counted(many.len(), "file")),
            format!("{} are called off, and are not begun again.", some_of(many)),
            "Stop them",
            "Keep going",
        )),
    }
}

fn names_of(items: &[FilePath]) -> Vec<&str> {
    items.iter().map(FilePath::name).collect()
}

fn some_of(items: &[&str]) -> String {
    let named = items.iter().take(NAMES_TOLD).copied().collect::<Vec<_>>();

    match items.len().saturating_sub(NAMES_TOLD) {
        0 => match named.split_last() {
            Some((last, others)) if !others.is_empty() => {
                format!("{} and {last}", others.join(", "))
            }

            _ => named.join(""),
        },
        more => format!("{} and {more} more", named.join(", ")),
    }
}

fn each(
    items: &[FilePath],
    task: impl Fn(&FilePath) -> Result<Task, Reason>,
) -> Result<Vec<Task>, Reason> {
    if items.is_empty() {
        return Err(Reason::NothingChosen);
    }

    items.iter().map(task).collect()
}

fn moving(from: &FilePath, to: &FilePath) -> Task {
    Task::Move(MoveFile {
        source: from.to_string(),
        dest: to.to_string(),
    })
}

pub(super) fn may_go<'a>(session: &'a Session, path: &FilePath) -> Result<&'a FileItem, Reason> {
    server_listens(session.phase())?;

    let files = session.files();

    if path.is_root() || !files.may_be_changed(path) {
        return Err(Reason::ReadOnly);
    }

    let item = files
        .item(path)
        .ok_or_else(|| Reason::NoSuchFile(path.name().to_owned()))?;

    not_in_print(session, path)?;

    if item.is_read_only {
        return Err(Reason::ReadOnly);
    }

    Ok(item)
}

fn not_in_print(session: &Session, path: &FilePath) -> Result<(), Reason> {
    match session.file_in_print() {
        Some(printed) if path.covers(&printed) => {
            Err(Reason::BeingPrinted(printed.name().to_owned()))
        }

        _ => Ok(()),
    }
}

fn may_come_into(files: &Files, folder: &FilePath) -> Result<(), Reason> {
    if !files.may_be_changed(folder) {
        return Err(Reason::ReadOnly);
    }

    if !files.is_known(folder) {
        return Err(Reason::FolderNotRead(folder.title()));
    }

    Ok(())
}

fn fits_the_place(session: &Session, path: &FilePath, there: &FilePath) -> Result<(), Reason> {
    let files = session.files();
    let is_a_folder = |path| files.item(path).is_some_and(|item| item.is_folder());

    if files.item(there).is_none() {
        return Ok(());
    }

    if is_a_folder(path) || is_a_folder(there) {
        return Err(Reason::NameTaken(there.name().to_owned()));
    }

    not_in_print(session, there)
}

pub(super) fn without_what_lies_in_another(
    items: impl IntoIterator<Item = FilePath>,
) -> Vec<FilePath> {
    let items: BTreeSet<_> = items.into_iter().collect();
    let lies_in_another = |item: &FilePath| {
        item.way_here()
            .iter()
            .any(|above| above != item && items.contains(above))
    };

    items
        .iter()
        .filter(|item| !lies_in_another(item))
        .cloned()
        .collect()
}
