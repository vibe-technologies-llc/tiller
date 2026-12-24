use std::path::Path;

use tiller_protocol::calls::updates::{GitRepository, NewCommit};

use super::{
    Repository, State, ToolError, Tools,
    git::{Asked, GIT},
    words::{line, paragraphs},
};

const UNKNOWN: &str = "?";
const NEWEST_LISTED: usize = 30;
const LOOKED_THROUGH: usize = 100;
const FIELDS: usize = 6;
const LONGEST_NAME: usize = 200;
const LONGEST_SUBJECT: usize = 400;
const LONGEST_MESSAGE: usize = 4000;
const FILES_NAMED: usize = 20;
const LARGEST_LOG: usize = 1024 * 1024;
const LOG: &str = "--format=tformat:%H%x00%an%x00%ct%x00%s%x00%b%x00%D%x00";
const SIGN_OF_A_COMMIT: &str = "-g";

impl Tools {
    pub async fn look(&self, path: &Path) -> GitRepository {
        let repository = match self.repository(path).await {
            Ok(repository) => repository,
            Err(error) => return without_a_look(&error),
        };

        repository
            .look()
            .await
            .unwrap_or_else(|error| GitRepository {
                repo_detected: true,
                ..without_a_look(&error)
            })
    }
}

fn without_a_look(error: &ToolError) -> GitRepository {
    let (corrupt, warning) = match error {
        ToolError::NoRepository { .. } => {
            (false, "No git repo detected at configured path".to_owned())
        }

        ToolError::Failed { said, .. } => (true, format!("Repo is corrupt: {said}")),
        _ => (false, error.to_string()),
    };
    let unknown = || UNKNOWN.to_owned();

    GitRepository {
        detected_type: "git_repo".to_owned(),
        channel: "dev".to_owned(),
        version: unknown(),
        remote_version: unknown(),
        rollback_version: unknown(),
        full_version_string: unknown(),
        current_hash: unknown(),
        remote_hash: unknown(),
        remote_alias: unknown(),
        remote_url: unknown(),
        recovery_url: unknown(),
        owner: unknown(),
        branch: unknown(),
        repo_name: unknown(),
        corrupt,
        warnings: vec![warning],
        ..GitRepository::default()
    }
}

impl Repository {
    pub async fn look(&self) -> Result<GitRepository, ToolError> {
        let state = self.state().await?;
        let branch = state.branch.as_deref();
        let remote = branch
            .and_then(|branch| self.remote_of(branch))
            .or_else(|| self.has_remote("origin").then_some("origin"));
        let address = remote.and_then(|remote| self.address_of(remote));
        let (owner, repo_name) = address.as_deref().map_or_default(owner_and_name);

        let whole = self.whole_version(&state.head).await?;
        let remote_version = match &state.upstream {
            Some(upstream) => short(&self.whole_version(upstream).await?),
            None => UNKNOWN.to_owned(),
        };
        let commits_behind = if state.behind > 0 {
            self.what_is_new("HEAD..@{upstream}").await?
        } else {
            Vec::new()
        };
        let or_unknown = |text: Option<&str>| {
            text.map_or_else(|| UNKNOWN.to_owned(), |text| line(text, LONGEST_NAME))
        };
        let dirty = if state.is_clean() { "" } else { "-dirty" };

        Ok(GitRepository {
            name: String::new(),
            detected_type: "git_repo".to_owned(),
            channel: "dev".to_owned(),
            channel_invalid: false,
            debug_enabled: false,
            is_valid: branch.is_some() && state.upstream.is_some() && state.ahead == 0,
            version: short(&whole),
            remote_version,
            rollback_version: UNKNOWN.to_owned(),
            full_version_string: format!("{whole}{dirty}"),
            current_hash: state.head.clone(),
            remote_hash: or_unknown(state.upstream.as_deref()),
            remote_alias: or_unknown(remote),
            remote_url: or_unknown(address.as_deref()),
            recovery_url: or_unknown(address.as_deref()),
            owner: or_unknown(owner),
            branch: or_unknown(branch),
            repo_name: or_unknown(repo_name),
            repo_detected: true,
            is_dirty: !state.is_clean(),
            corrupt: false,
            pristine: state.is_clean() && state.untracked.is_empty(),
            detached: branch.is_none(),
            git_messages: Vec::new(),
            anomalies: anomalies(&state),
            warnings: warnings(&state),
            commits_behind,
            commits_behind_count: state.behind,
            info_tags: Vec::new(),
        })
    }

    pub async fn version(&self, commit: &str) -> Result<String, ToolError> {
        Ok(short(&self.whole_version(commit).await?))
    }

    async fn whole_version(&self, commit: &str) -> Result<String, ToolError> {
        let described = self
            .ask_whether(&["describe", "--tags", "--long", "--abbrev=8", commit])
            .await?;

        if let Some(described) = described {
            return Ok(line(&described, LONGEST_NAME));
        }

        let count = self
            .ask_for_line(&["rev-list", "--count", commit, "--"])
            .await?;
        let sign = commit.get(..8).unwrap_or(commit);

        Ok(format!("v0.0.0-{count}-g{sign}-inferred"))
    }

    pub(super) async fn what_is_new(&self, range: &str) -> Result<Vec<NewCommit>, ToolError> {
        let asked = Asked {
            largest: LARGEST_LOG,
            may_be_cut: true,
            ..self.tools.question()
        };
        let log = self
            .tools
            .git(
                &self.path,
                asked,
                [
                    "log",
                    LOG,
                    "--decorate=short",
                    "--decorate-refs=refs/tags/",
                    &format!("--max-count={LOOKED_THROUGH}"),
                    range,
                    "--",
                ],
            )
            .await?
            .or_failed(GIT)?;

        Ok(read_log(&String::from_utf8_lossy(&log)))
    }
}

fn read_log(log: &str) -> Vec<NewCommit> {
    let fields = log.split('\0').collect::<Vec<_>>();

    fields
        .as_chunks::<FIELDS>()
        .0
        .iter()
        .map(|fields| NewCommit {
            sha: line(fields[0], LONGEST_NAME),
            author: line(fields[1], LONGEST_NAME),
            date: line(fields[2], LONGEST_NAME),
            subject: line(fields[3], LONGEST_SUBJECT),
            message: paragraphs(fields[4], LONGEST_MESSAGE),
            tag: fields[5]
                .split(", ")
                .find_map(|name| name.strip_prefix("tag: "))
                .map(|tag| line(tag, LONGEST_NAME)),
        })
        .enumerate()
        .filter(|(place, commit)| *place < NEWEST_LISTED || commit.tag.is_some())
        .map(|(_, commit)| commit)
        .collect()
}

fn short(version: &str) -> String {
    version
        .rsplit_once(SIGN_OF_A_COMMIT)
        .map_or(version, |(before, _)| before)
        .to_owned()
}

fn owner_and_name(address: &str) -> (Option<&str>, Option<&str>) {
    let mut parts = address
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .filter(|part| !part.is_empty());

    let name = parts
        .next()
        .map(|name| name.strip_suffix(".git").unwrap_or(name));

    (parts.next(), name)
}

fn named(files: &[String]) -> String {
    let names = files
        .iter()
        .take(FILES_NAMED)
        .map(|file| format!("'{}'", line(file, LONGEST_NAME)))
        .collect::<Vec<_>>()
        .join(", ");

    match files.len().saturating_sub(FILES_NAMED) {
        0 => format!("[{names}]"),
        more => format!("[{names}, and {more} more]"),
    }
}

fn warnings(state: &State) -> Vec<String> {
    let detached = state
        .branch
        .is_none()
        .then(|| "Detached HEAD detected".to_owned());
    let follows_nothing = state
        .branch
        .as_ref()
        .filter(|_| state.upstream.is_none())
        .map(|branch| {
            format!(
                "Failed to detect tracking remote for branch {}",
                line(branch, LONGEST_NAME)
            )
        });
    let dirty = (!state.is_clean()).then(|| {
        format!(
            "Repo is dirty.  Detected the following modified files: {}",
            named(&state.changed)
        )
    });

    [detached, follows_nothing, dirty]
        .into_iter()
        .flatten()
        .collect()
}

fn anomalies(state: &State) -> Vec<String> {
    let untracked = (!state.untracked.is_empty()).then(|| {
        format!(
            "Repo has untracked source files: {}",
            named(&state.untracked)
        )
    });
    let diverged = (state.ahead > 0).then(|| {
        format!(
            "Repo has diverged from remote: {} commits are only here",
            state.ahead
        )
    });

    [untracked, diverged].into_iter().flatten().collect()
}
