use std::{env, ffi::OsString, path::Path, process::Stdio, time::Duration};

use rustix::process::{Pid, Signal, kill_process_group};
use tokio::{
    io::{AsyncRead, AsyncReadExt as _},
    process::{Child, Command},
    time::timeout,
};

use super::{
    ToolError,
    words::{line, without_logins},
};

const FOLDERS: &str = "/usr/local/bin:/usr/bin:/bin";
const PLAIN_WORDS: &str = "C.UTF-8";
const LONGEST_TROUBLE: usize = 16 * 1024;
const LONGEST_REASON: usize = 600;
const LINES_OF_A_REASON: usize = 6;
const PASSED_ON: [&str; 10] = [
    "ALL_PROXY",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "all_proxy",
    "https_proxy",
    "http_proxy",
    "no_proxy",
    "SSH_AUTH_SOCK",
    "TMPDIR",
];

pub(super) struct Run<'a> {
    pub name: &'static str,
    pub program: &'a Path,
    pub arguments: Vec<OsString>,
    pub variables: Vec<(&'static str, OsString)>,
    pub folder: &'a Path,
    pub home: &'a Path,
    pub within: Duration,
    pub largest: usize,
    pub may_be_cut: bool,
}

pub(super) struct Said {
    pub is_well: bool,
    pub out: Vec<u8>,
    pub trouble: String,
}

struct Group(Option<Pid>);

impl Group {
    fn of(child: &Child) -> Self {
        Self(
            child
                .id()
                .and_then(|id| i32::try_from(id).ok())
                .and_then(Pid::from_raw),
        )
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        if let Some(leader) = self.0 {
            let _ = kill_process_group(leader, Signal::KILL);
        }
    }
}

impl Run<'_> {
    pub async fn go(self) -> Result<Said, ToolError> {
        let program = self.name;

        let mut child = self.command().spawn().map_err(|source| {
            if source.kind() == std::io::ErrorKind::NotFound {
                ToolError::Missing { program }
            } else {
                ToolError::NotStarted { program, source }
            }
        })?;

        let group = Group::of(&child);

        let said = timeout(self.within, self.listen(&mut child))
            .await
            .map_err(|_| ToolError::TookTooLong {
                program,
                seconds: self.within.as_secs(),
            })?;

        drop(group);

        said
    }

    fn command(&self) -> Command {
        let passed_on = PASSED_ON
            .iter()
            .filter_map(|name| Some((*name, env::var_os(name)?)));
        let mut command = Command::new(self.program);

        command
            .args(&self.arguments)
            .env_clear()
            .envs(passed_on)
            .env("PATH", FOLDERS)
            .env("HOME", self.home)
            .env("LANG", PLAIN_WORDS)
            .env("LC_ALL", PLAIN_WORDS)
            .envs(self.variables.iter().map(|(name, value)| (name, value)))
            .current_dir(self.folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);

        command
    }

    async fn listen(&self, child: &mut Child) -> Result<Said, ToolError> {
        let program = self.name;
        let not_heard = |source| ToolError::NotHeard { program, source };

        let answer = child.stdout.take();
        let trouble = child.stderr.take();

        let hear_the_answer = async {
            let mut out = Vec::new();

            if let Some(answer) = answer {
                answer
                    .take(self.largest as u64 + 1)
                    .read_to_end(&mut out)
                    .await
                    .map_err(not_heard)?;
            }

            if out.len() <= self.largest {
                Ok(out)
            } else if self.may_be_cut {
                out.truncate(self.largest);

                Ok(out)
            } else {
                Err(ToolError::SaidTooMuch {
                    program,
                    largest: self.largest,
                })
            }
        };

        let (out, trouble) =
            tokio::try_join!(hear_the_answer, async { Ok(last_words(trouble).await) })?;
        let was_cut = self.may_be_cut && out.len() == self.largest;
        let status = child.wait().await.map_err(not_heard)?;

        Ok(Said {
            is_well: status.success() || was_cut,
            out,
            trouble,
        })
    }
}

async fn last_words(trouble: Option<impl AsyncRead + Unpin>) -> String {
    let Some(mut trouble) = trouble else {
        return String::new();
    };

    let mut kept = Vec::new();
    let mut piece = [0; 4096];

    while let Ok(read @ 1..) = trouble.read(&mut piece).await {
        kept.extend_from_slice(&piece[..read]);

        if kept.len() > 2 * LONGEST_TROUBLE {
            kept.drain(..kept.len() - LONGEST_TROUBLE);
        }
    }

    String::from_utf8_lossy(&kept).into_owned()
}

impl Said {
    pub fn or_failed(self, program: &'static str) -> Result<Vec<u8>, ToolError> {
        if self.is_well {
            return Ok(self.out);
        }

        let mut lines = self
            .trouble
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .rev()
            .take(LINES_OF_A_REASON)
            .collect::<Vec<_>>();

        lines.reverse();

        Err(ToolError::Failed {
            program,
            said: line(&without_logins(&lines.join(" ")), LONGEST_REASON),
        })
    }
}
