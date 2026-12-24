use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read as _},
    path::{Path, PathBuf},
    time::Duration,
};

use tokio::time::{Instant, sleep};

use super::{
    Repository, ToolError,
    git::{Asked, GIT},
};

const LOCK: &str = "index.lock";
const BETWEEN_LOOKS: Duration = Duration::from_millis(200);
const LARGEST_LIST: usize = 16 * 1024 * 1024;
const LARGEST_FILE: usize = 32 * 1024 * 1024;

struct Side {
    files: BTreeSet<String>,
    differing: BTreeSet<String>,
}

impl Side {
    fn is_there(&self, file: &str) -> bool {
        self.files.contains(file) && !self.differing.contains(file)
    }
}

impl Repository {
    pub async fn undo(&self, branch: &str, from: &str, to: &str) -> Result<(), ToolError> {
        self.outlast_the_lock().await?;

        let state = self.state().await?;

        if state.branch.as_deref() != Some(branch) || ![from, to].contains(&state.head.as_str()) {
            return Err(ToolError::MovedSince);
        }

        if state.head == from && state.is_clean() && state.untracked.is_empty() {
            return Ok(());
        }

        let files = self.changed_by_somebody_else(from, to).await?;

        if !files.is_empty() {
            return Err(ToolError::ChangedFiles { files });
        }

        for commit in [to, from] {
            self.tell(&["reset", "--quiet", "--hard", commit]).await?;
        }

        self.refuse_unless_at(from).await
    }

    pub(super) async fn outlast_the_lock(&self) -> Result<(), ToolError> {
        let folder = self
            .ask_for_line(&["rev-parse", "--path-format=absolute", "--git-dir"])
            .await?;
        let lock = PathBuf::from(folder).join(LOCK);
        let give_up_at = Instant::now() + self.tools.bounds.lock;

        while lock.exists() {
            if !git_is_at_work_in(&self.path) {
                return fs::remove_file(&lock).or_else(|source| {
                    if source.kind() == io::ErrorKind::NotFound {
                        Ok(())
                    } else {
                        Err(ToolError::Io {
                            path: lock.clone(),
                            source,
                        })
                    }
                });
            }

            if Instant::now() >= give_up_at {
                return Err(ToolError::InUse {
                    path: self.path.clone(),
                });
            }

            sleep(BETWEEN_LOOKS).await;
        }

        Ok(())
    }

    async fn changed_by_somebody_else(
        &self,
        from: &str,
        to: &str,
    ) -> Result<Vec<String>, ToolError> {
        let before = self.compared_with(from).await?;
        let after = self.compared_with(to).await?;

        let mut changed = Vec::new();

        for file in before.differing.union(&after.differing) {
            let is_ours = before.is_there(file)
                || after.is_there(file)
                || fs::symlink_metadata(self.path.join(file)).is_err()
                || self.is_the_beginning_of(file, from).await?
                || self.is_the_beginning_of(file, to).await?;

            if !is_ours {
                changed.push(file.clone());
            }
        }

        Ok(changed)
    }

    async fn compared_with(&self, commit: &str) -> Result<Side, ToolError> {
        let folder = self
            .ask_for_line(&["rev-parse", "--path-format=absolute", "--git-dir"])
            .await?;
        let index = Path::new(&folder).join(format!("tiller-{commit}.index"));

        let compared = self.compared_through(&index, commit).await;

        let _ = fs::remove_file(&index);

        compared
    }

    async fn compared_through(&self, index: &Path, commit: &str) -> Result<Side, ToolError> {
        let asked = || Asked {
            index: Some(index.as_os_str().to_owned()),
            largest: LARGEST_LIST,
            ..self.tools.change()
        };

        self.tools
            .git(&self.path, asked(), ["read-tree", commit])
            .await?
            .or_failed(GIT)?;
        self.tools
            .git(
                &self.path,
                asked(),
                ["update-index", "-q", "--refresh", "--ignore-submodules"],
            )
            .await?;

        let files = self
            .tools
            .git(&self.path, asked(), ["ls-files", "-z"])
            .await?
            .or_failed(GIT)?;
        let differing = self
            .tools
            .git(
                &self.path,
                asked(),
                ["diff-files", "--name-only", "--ignore-submodules=all", "-z"],
            )
            .await?
            .or_failed(GIT)?;

        Ok(Side {
            files: names(&files),
            differing: names(&differing),
        })
    }

    async fn is_the_beginning_of(&self, file: &str, commit: &str) -> Result<bool, ToolError> {
        let written = self.path.join(file);
        let is_a_file = fs::symlink_metadata(&written).is_ok_and(|about| about.is_file());

        if !is_a_file || self.file_at(commit, file).await?.is_none() {
            return Ok(false);
        }

        let asked = Asked {
            largest: LARGEST_FILE,
            ..self.tools.question()
        };
        let whole = self
            .tools
            .git(
                &self.path,
                asked,
                ["cat-file", "blob", &format!("{commit}:{file}")],
            )
            .await?
            .or_failed(GIT)?;

        begins(&whole, &written).map_err(|source| ToolError::Io {
            path: written.clone(),
            source,
        })
    }
}

fn begins(whole: &[u8], written: &Path) -> io::Result<bool> {
    let mut read = Vec::new();

    File::open(written)?
        .take(whole.len() as u64 + 1)
        .read_to_end(&mut read)?;

    Ok(whole.starts_with(&read))
}

fn names(listed: &[u8]) -> BTreeSet<String> {
    String::from_utf8_lossy(listed)
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn git_is_at_work_in(folder: &Path) -> bool {
    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };

    processes.flatten().any(|process| {
        let process = process.path();
        let is_git = fs::read_link(process.join("exe"))
            .is_ok_and(|program| program.file_name() == Some(OsStr::new(GIT)));

        is_git && fs::read_link(process.join("cwd")).is_ok_and(|cwd| cwd.starts_with(folder))
    })
}
