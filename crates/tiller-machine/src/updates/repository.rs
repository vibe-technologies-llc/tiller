use std::{
    fs,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use rustix::process::geteuid;

use super::{ToolError, Tools, git::GIT, words::without_logins};

const LARGEST_LIST_OF_FILES: usize = 16 * 1024 * 1024;
const FILES_NAMED: usize = 20;

#[derive(Clone, Debug)]
pub struct Repository {
    pub(super) tools: Tools,
    pub(super) path: PathBuf,
    pub(super) settings: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub branch: Option<String>,
    pub head: String,
    pub upstream: Option<String>,
    pub changed: Vec<String>,
    pub untracked: Vec<String>,
    pub ahead: u64,
    pub behind: u64,
}

impl Tools {
    pub async fn repository(&self, path: &Path) -> Result<Repository, ToolError> {
        let path = ours(path)?;

        if !path.join(".git").exists() {
            return Err(ToolError::NoRepository { path });
        }

        let settings = self.settings_of(&path).await?;
        let top = self
            .git(&path, self.question(), ["rev-parse", "--show-toplevel"])
            .await?
            .or_failed(GIT)?;
        let is_the_top = str::from_utf8(&top)
            .ok()
            .and_then(|top| fs::canonicalize(top.trim_end_matches('\n')).ok())
            .is_some_and(|top| top == path);

        if !is_the_top {
            return Err(ToolError::LeadsElsewhere { path });
        }

        Ok(Repository {
            tools: self.clone(),
            path,
            settings,
        })
    }
}

fn ours(path: &Path) -> Result<PathBuf, ToolError> {
    let of_path = |source| ToolError::Io {
        path: path.to_owned(),
        source,
    };

    let whole = match fs::canonicalize(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ToolError::NoRepository {
                path: path.to_owned(),
            });
        }

        canonical => canonical.map_err(of_path)?,
    };
    let owner = fs::metadata(&whole).map_err(of_path)?.uid();

    if owner == geteuid().as_raw() {
        Ok(whole)
    } else {
        Err(ToolError::NotOurs { path: whole })
    }
}

impl State {
    pub fn is_clean(&self) -> bool {
        self.changed.is_empty()
    }

    pub fn refuse_changes(&self) -> Result<(), ToolError> {
        if self.is_clean() {
            Ok(())
        } else {
            Err(ToolError::ChangedFiles {
                files: self.changed.iter().take(FILES_NAMED).cloned().collect(),
            })
        }
    }

    pub fn may_go_forward(&self) -> Result<(), ToolError> {
        let branch = self.branch.as_ref().ok_or(ToolError::NoBranch)?;

        if self.upstream.is_none() {
            return Err(ToolError::FollowsNothing {
                branch: branch.clone(),
            });
        }

        if self.ahead > 0 {
            return Err(ToolError::Diverged { ahead: self.ahead });
        }

        self.refuse_changes()
    }
}

impl Repository {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn setting(&self, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .rev()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value.as_str())
    }

    pub(super) async fn ask(&self, arguments: &[&str]) -> Result<Vec<u8>, ToolError> {
        self.tools
            .git(&self.path, self.tools.question(), arguments)
            .await?
            .or_failed(GIT)
    }

    pub(super) async fn ask_for_line(&self, arguments: &[&str]) -> Result<String, ToolError> {
        let said = self.ask(arguments).await?;

        String::from_utf8(said)
            .map(|said| said.trim_end().to_owned())
            .map_err(|_| ToolError::Unreadable { program: GIT })
    }

    pub(super) async fn ask_whether(
        &self,
        arguments: &[&str],
    ) -> Result<Option<String>, ToolError> {
        let said = self
            .tools
            .git(&self.path, self.tools.question(), arguments)
            .await?;

        Ok(said
            .is_well
            .then(|| String::from_utf8_lossy(&said.out).trim_end().to_owned())
            .filter(|line| !line.is_empty()))
    }

    pub(super) async fn tell(&self, arguments: &[&str]) -> Result<(), ToolError> {
        self.tools
            .git(&self.path, self.tools.change(), arguments)
            .await?
            .or_failed(GIT)
            .map(drop)
    }

    pub async fn commit(&self, revision: &str) -> Result<Option<String>, ToolError> {
        self.ask_whether(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{revision}^{{commit}}"),
        ])
        .await
    }

    pub async fn file_at(&self, commit: &str, file: &str) -> Result<Option<String>, ToolError> {
        self.ask_whether(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &format!("{commit}:{file}"),
        ])
        .await
    }

    pub async fn state(&self) -> Result<State, ToolError> {
        let asked = super::git::Asked {
            largest: LARGEST_LIST_OF_FILES,
            ..self.tools.question()
        };
        let listed = self
            .tools
            .git(
                &self.path,
                asked,
                [
                    "status",
                    "--porcelain=v2",
                    "--branch",
                    "--ignore-submodules=all",
                    "--untracked-files=normal",
                    "-z",
                ],
            )
            .await?
            .or_failed(GIT)?;
        let mut state = read_status(&String::from_utf8_lossy(&listed));

        if state.branch.is_some() {
            state.upstream = self.commit("@{upstream}").await?;
        }

        if state.upstream.is_some() {
            (state.ahead, state.behind) = self.apart("HEAD...@{upstream}").await?;
        }

        Ok(state)
    }

    async fn apart(&self, range: &str) -> Result<(u64, u64), ToolError> {
        let counted = self
            .ask_for_line(&["rev-list", "--count", "--left-right", range, "--"])
            .await?;

        counted
            .split_once('\t')
            .and_then(|(ahead, behind)| Some((ahead.parse().ok()?, behind.parse().ok()?)))
            .ok_or(ToolError::Unreadable { program: GIT })
    }

    pub(super) fn remote_of(&self, branch: &str) -> Option<&str> {
        self.setting(&format!("branch.{branch}.remote"))
            .filter(|remote| *remote != "." && !remote.starts_with('-'))
    }

    pub(super) fn has_remote(&self, remote: &str) -> bool {
        self.setting(&format!("remote.{remote}.url")).is_some()
    }

    pub(super) fn address_of(&self, remote: &str) -> Option<String> {
        self.setting(&format!("remote.{remote}.url"))
            .map(without_logins)
    }

    pub async fn fetch(&self) -> Result<(), ToolError> {
        let branch = self
            .ask_whether(&["symbolic-ref", "--quiet", "--short", "HEAD"])
            .await?;
        let remote = branch
            .as_deref()
            .and_then(|branch| self.remote_of(branch))
            .or_else(|| self.has_remote("origin").then_some("origin"));

        let Some(remote) = remote else {
            return match branch {
                Some(branch) => Err(ToolError::FollowsNothing { branch }),
                None => Err(ToolError::NoBranch),
            };
        };

        self.tools
            .git(
                &self.path,
                self.tools.fetching(),
                [
                    "fetch",
                    "--quiet",
                    "--no-recurse-submodules",
                    "--no-auto-maintenance",
                    "--no-write-fetch-head",
                    "--",
                    remote,
                ],
            )
            .await?
            .or_failed(GIT)
            .map(drop)
    }

    pub async fn go_forward(&self, to: &str) -> Result<(), ToolError> {
        self.tell(&["merge", "--ff-only", "--no-stat", "--quiet", to])
            .await?;
        self.refuse_unless_at(to).await
    }

    pub async fn go_back(&self, to: &str) -> Result<(), ToolError> {
        self.tell(&["reset", "--quiet", "--keep", to]).await?;
        self.refuse_unless_at(to).await
    }

    pub(super) async fn refuse_unless_at(&self, commit: &str) -> Result<(), ToolError> {
        if self.commit("HEAD").await?.as_deref() == Some(commit) {
            Ok(())
        } else {
            Err(ToolError::NotThere)
        }
    }
}

fn read_status(listed: &str) -> State {
    let mut state = State::default();
    let mut entries = listed.split('\0');

    while let Some(entry) = entries.next() {
        if let Some(head) = entry.strip_prefix("# branch.oid ") {
            head.clone_into(&mut state.head);
        } else if let Some(branch) = entry.strip_prefix("# branch.head ") {
            state.branch = (branch != "(detached)").then(|| branch.to_owned());
        } else if let Some(file) = entry.strip_prefix("? ") {
            state.untracked.push(file.to_owned());
        } else if entry.starts_with("1 ") {
            state.changed.extend(named_after(entry, 8));
        } else if entry.starts_with("2 ") {
            state.changed.extend(named_after(entry, 9));
            state.changed.extend(entries.next().map(str::to_owned));
        } else if entry.starts_with("u ") {
            state.changed.extend(named_after(entry, 10));
        }
    }

    state
}

fn named_after(entry: &str, fields: usize) -> Option<String> {
    entry.splitn(fields + 1, ' ').nth(fields).map(str::to_owned)
}
