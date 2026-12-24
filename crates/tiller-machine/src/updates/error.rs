use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ToolError {
    #[error("{program} is not installed on this computer")]
    Missing { program: &'static str },
    #[error("{program} could not be started")]
    NotStarted {
        program: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("{program} was stopped after {seconds} s")]
    TookTooLong { program: &'static str, seconds: u64 },
    #[error("{program} said more than {largest} bytes")]
    SaidTooMuch {
        program: &'static str,
        largest: usize,
    },
    #[error("{program} could not be listened to")]
    NotHeard {
        program: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("{program} failed: {said}")]
    Failed { program: &'static str, said: String },
    #[error("{program} answered something that cannot be read")]
    Unreadable { program: &'static str },
    #[error("{} is no Git repository", path.display())]
    NoRepository { path: PathBuf },
    #[error("{} belongs to somebody else than the user tillerd runs as", path.display())]
    NotOurs { path: PathBuf },
    #[error("the Git repository of {} is another folder", path.display())]
    LeadsElsewhere { path: PathBuf },
    #[error("the repository's own setting {setting} names a program or turns a check off")]
    UnsafeSetting { setting: String },
    #[error("files of the repository were changed: {}", files.join(", "))]
    ChangedFiles { files: Vec<String> },
    #[error("no branch is checked out")]
    NoBranch,
    #[error("the branch {branch} follows none of a remote")]
    FollowsNothing { branch: String },
    #[error("the repository has {ahead} commits that its remote does not have")]
    Diverged { ahead: u64 },
    #[error("nothing new is known, so look for updates first")]
    NothingNew,
    #[error("the repository is no longer where the update left it")]
    MovedSince,
    #[error("the repository is not where it was to be brought")]
    NotThere,
    #[error("a Git command of somebody else is at work in {}", path.display())]
    InUse { path: PathBuf },
    #[error(
        "{} is a worktree or a submodule of another repository, which is not cloned anew",
        path.display()
    )]
    PartOfAnother { path: PathBuf },
    #[error("the Python environment {} lies inside the repository", path.display())]
    PythonInside { path: PathBuf },
    #[error("{} is no Python environment", path.display())]
    NoPython { path: PathBuf },
    #[error("neither apt nor PackageKit can be asked on this computer")]
    NoPackages(#[source] Option<zbus::Error>),
    #[error("PackageKit did not answer")]
    PackageKit(#[source] zbus::Error),
    #[error("PackageKit refused: {said}")]
    PackageKitRefused { said: String },
    #[error("{} could not be worked on", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
