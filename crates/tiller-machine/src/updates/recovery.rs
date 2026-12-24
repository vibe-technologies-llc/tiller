use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use rustix::fs::{CWD, RenameFlags, renameat_with};
use tiller_protocol::calls::updates::NewCommit;

use super::{Repository, ToolError, Tools, git::GIT};

const USUAL_REMOTE: &str = "origin";
const USUAL_BRANCHES: [&str; 2] = ["master", "main"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToRecover {
    pub branch: String,
    pub remote: String,
    pub to: String,
    pub files: Vec<String>,
    pub commits: Vec<NewCommit>,
}

impl Repository {
    pub async fn plan_a_recovery(&self) -> Result<ToRecover, ToolError> {
        let state = self.state().await?;
        let (branch, remote) = match &state.branch {
            Some(branch) => (
                branch.clone(),
                self.remote_of(branch).unwrap_or(USUAL_REMOTE).to_owned(),
            ),
            None => (
                self.usual_branch_of(USUAL_REMOTE)
                    .await?
                    .ok_or(ToolError::NoBranch)?,
                USUAL_REMOTE.to_owned(),
            ),
        };

        let upstream = match state.upstream {
            Some(upstream) => Some(upstream),

            None => {
                self.commit(&format!("refs/remotes/{remote}/{branch}"))
                    .await?
            }
        }
        .ok_or_else(|| ToolError::FollowsNothing {
            branch: branch.clone(),
        })?;

        let tip = self.commit(&format!("refs/heads/{branch}")).await?;
        let mut commits = self.what_is_new(&format!("{upstream}..HEAD")).await?;
        let mut to = upstream.clone();

        if let Some(tip) = tip {
            let only_there = self.what_is_new(&format!("{upstream}..{tip}")).await?;

            if only_there.is_empty() {
                to = tip;
            }

            commits.extend(
                only_there
                    .into_iter()
                    .filter(|commit| !commits.contains(commit))
                    .collect::<Vec<_>>(),
            );
        }

        Ok(ToRecover {
            branch,
            remote,
            to,
            files: state.changed,
            commits,
        })
    }

    async fn usual_branch_of(&self, remote: &str) -> Result<Option<String>, ToolError> {
        let named = self
            .ask_whether(&[
                "symbolic-ref",
                "--quiet",
                "--short",
                &format!("refs/remotes/{remote}/HEAD"),
            ])
            .await?;
        let named = named
            .as_deref()
            .and_then(|name| name.strip_prefix(remote)?.strip_prefix('/'));

        if let Some(named) = named {
            return Ok(Some(named.to_owned()));
        }

        for branch in USUAL_BRANCHES {
            if self
                .commit(&format!("refs/remotes/{remote}/{branch}"))
                .await?
                .is_some()
            {
                return Ok(Some(branch.to_owned()));
            }
        }

        Ok(None)
    }

    pub async fn recover(&self, plan: &ToRecover) -> Result<(), ToolError> {
        self.outlast_the_lock().await?;
        self.tell(&["reset", "--quiet", "--hard", "HEAD"]).await?;
        self.tell(&[
            "checkout",
            "--quiet",
            "--force",
            "-B",
            &plan.branch,
            &plan.to,
        ])
        .await?;

        if self.commit("@{upstream}").await?.is_none() {
            let upstream = format!("{}/{}", plan.remote, plan.branch);

            self.tell(&[
                "branch",
                "--quiet",
                &format!("--set-upstream-to={upstream}"),
                &plan.branch,
            ])
            .await?;
        }

        self.refuse_unless_at(&plan.to).await
    }
}

impl Tools {
    pub async fn clone_anew(
        &self,
        path: &Path,
        virtualenv: Option<&Path>,
        stamp: &str,
    ) -> Result<PathBuf, ToolError> {
        let of = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolError::Io { path, source }
        };
        let path = fs::canonicalize(path).map_err(of(path))?;
        let of_git = path.join(".git");

        if of_git.is_file() || fs::symlink_metadata(&of_git).is_ok_and(|about| about.is_symlink()) {
            return Err(ToolError::PartOfAnother { path });
        }

        if !of_git.is_dir() {
            return Err(ToolError::NoRepository { path });
        }

        if let Some(virtualenv) = virtualenv
            && fs::canonicalize(virtualenv).is_ok_and(|whole| whole.starts_with(&path))
        {
            return Err(ToolError::PythonInside {
                path: virtualenv.to_owned(),
            });
        }

        let settings = self.settings_in(&of_git.join("config")).await?;
        let before = self.repository(&path).await.ok();

        let source = Source::told_by(before.as_ref(), &settings).await?;

        let new = beside(&path, "new", stamp);
        let kept = beside(&path, "before", stamp);

        fs::create_dir(&new).map_err(of(&new))?;

        let brought = async {
            self.bring(&source, &new).await?;

            if let Some(head) = &source.head {
                self.stay_at(head, &new).await?;
            }

            renameat_with(CWD, &new, CWD, &path, RenameFlags::EXCHANGE)
                .map_err(|error| of(&path)(error.into()))
        }
        .await;

        if let Err(error) = brought {
            let _ = tokio::fs::remove_dir_all(&new).await;

            return Err(error);
        }

        renameat_with(CWD, &new, CWD, &kept, RenameFlags::NOREPLACE)
            .map(|()| kept)
            .or(Ok(new))
    }

    async fn bring(&self, source: &Source, new: &Path) -> Result<(), ToolError> {
        let mut arguments = [
            "clone",
            "--quiet",
            "--no-hardlinks",
            "--no-recurse-submodules",
            "--template=",
            "--origin",
            &source.remote,
        ]
        .map(OsString::from)
        .to_vec();

        if let Some(branch) = &source.branch {
            arguments.extend(["--branch".into(), branch.into()]);
        }

        arguments.extend(["--".into(), (&source.address).into(), new.into()]);

        self.git(new, self.fetching(), arguments)
            .await?
            .or_failed(GIT)
            .map(drop)
    }

    async fn stay_at(&self, head: &str, new: &Path) -> Result<(), ToolError> {
        let contains = self
            .git(
                new,
                self.question(),
                ["merge-base", "--is-ancestor", head, "HEAD"],
            )
            .await?;

        if !contains.is_well {
            return Ok(());
        }

        self.git(new, self.change(), ["reset", "--quiet", "--hard", head])
            .await?
            .or_failed(GIT)
            .map(drop)
    }
}

struct Source {
    address: String,
    remote: String,
    branch: Option<String>,
    head: Option<String>,
}

impl Source {
    async fn told_by(
        before: Option<&Repository>,
        settings: &[(String, String)],
    ) -> Result<Self, ToolError> {
        let state = match before {
            Some(before) => before.state().await.ok(),
            None => None,
        };
        let value = |key: &str| {
            settings
                .iter()
                .rev()
                .find(|(known, _)| known == key)
                .map(|(_, value)| value.clone())
        };

        let branch = state
            .as_ref()
            .and_then(|state| state.branch.clone())
            .or_else(|| {
                settings.iter().find_map(|(key, _)| {
                    let branch = key.strip_prefix("branch.")?.strip_suffix(".remote")?;

                    Some(branch.to_owned())
                })
            });
        let remote = branch
            .as_deref()
            .and_then(|branch| value(&format!("branch.{branch}.remote")))
            .filter(|remote| value(&format!("remote.{remote}.url")).is_some())
            .unwrap_or_else(|| USUAL_REMOTE.to_owned());
        let address = value(&format!("remote.{remote}.url"))
            .filter(|address| !address.is_empty())
            .ok_or_else(|| ToolError::FollowsNothing {
                branch: branch.clone().unwrap_or_default(),
            })?;

        Ok(Self {
            address,
            remote,
            branch: branch.filter(|branch| value(&format!("branch.{branch}.remote")).is_some()),
            head: state.map(|state| state.head),
        })
    }
}

fn beside(path: &Path, what: &str, stamp: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();

    name.push(format!(".{what}-{stamp}"));

    path.with_file_name(name)
}
