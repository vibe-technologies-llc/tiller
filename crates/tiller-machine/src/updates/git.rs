use std::{
    ffi::{OsStr, OsString},
    path::Path,
    time::Duration,
};

use super::{
    ToolError, Tools,
    program::{Run, Said},
    words::line,
};

pub(super) const GIT: &str = "git";

const NOTHING: &str = "/dev/null";
const ASK_NOBODY_OVER_SSH: &str =
    "ssh -o BatchMode=yes -o ConnectTimeout=20 -o ClearAllForwardings=yes -o PermitLocalCommand=no";
const SETTINGS: [&str; 31] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "core.untrackedCache=false",
    "core.askPass=",
    "core.pager=cat",
    "core.editor=false",
    "core.excludesFile=/dev/null",
    "core.attributesFile=/dev/null",
    "core.quotePath=false",
    "credential.helper=",
    "credential.interactive=false",
    "gc.auto=0",
    "maintenance.auto=false",
    "protocol.allow=never",
    "protocol.https.allow=always",
    "protocol.ssh.allow=always",
    "protocol.file.allow=always",
    "http.sslVerify=true",
    "http.lowSpeedLimit=100",
    "http.lowSpeedTime=60",
    "log.showSignature=false",
    "log.follow=false",
    "log.mailmap=false",
    "submodule.recurse=false",
    "fetch.recurseSubmodules=false",
    "fetch.writeCommitGraph=false",
    "merge.autoStash=false",
    "advice.detachedHead=false",
    "color.ui=false",
    "status.relativePaths=false",
    "status.renames=false",
];
const NAMES_A_PROGRAM: [(&str, &[&str]); 7] = [
    ("filter.", &[".clean", ".smudge", ".process"]),
    ("hook.", &[".command"]),
    ("merge.", &[".driver"]),
    ("remote.", &[".uploadpack", ".receivepack", ".vcs"]),
    ("gpg.", &["program", ".program", ".defaultkeycommand"]),
    ("diff.", &[".command", ".textconv", "external"]),
    ("core.", &["alternaterefscommand"]),
];
const CHECKS: [(&str, &str); 1] = [("http.", ".sslverify")];
const OFF: [&str; 4] = ["false", "no", "off", "0"];

pub(super) struct Asked {
    pub within: Duration,
    pub largest: usize,
    pub may_be_cut: bool,
    pub changes_something: bool,
    pub index: Option<OsString>,
}

impl Tools {
    pub(super) fn question(&self) -> Asked {
        Asked {
            within: self.bounds.question,
            largest: self.bounds.largest_answer,
            may_be_cut: false,
            changes_something: false,
            index: None,
        }
    }

    pub(super) fn change(&self) -> Asked {
        Asked {
            changes_something: true,
            ..self.question()
        }
    }

    pub(super) fn fetching(&self) -> Asked {
        Asked {
            within: self.bounds.fetch,
            ..self.change()
        }
    }

    pub(super) async fn git<A: AsRef<OsStr>>(
        &self,
        folder: &Path,
        asked: Asked,
        arguments: impl IntoIterator<Item = A>,
    ) -> Result<Said, ToolError> {
        let settings = SETTINGS
            .iter()
            .flat_map(|setting| [OsString::from("-c"), OsString::from(setting)]);
        let arguments = [OsString::from("--no-pager")]
            .into_iter()
            .chain(settings)
            .chain(arguments.into_iter().map(|part| part.as_ref().to_owned()))
            .collect();

        Run {
            name: GIT,
            program: &self.git,
            arguments,
            variables: variables(folder, &asked),
            folder,
            home: self.home(),
            within: asked.within,
            largest: asked.largest,
            may_be_cut: asked.may_be_cut,
        }
        .go()
        .await
    }

    pub(super) async fn settings_of(
        &self,
        folder: &Path,
    ) -> Result<Vec<(String, String)>, ToolError> {
        self.checked_settings(folder, &["config".into(), "--list".into(), "-z".into()])
            .await
    }

    pub(super) async fn settings_in(
        &self,
        file: &Path,
    ) -> Result<Vec<(String, String)>, ToolError> {
        let folder = file.parent().unwrap_or(file);

        self.checked_settings(
            folder,
            &[
                "config".into(),
                "--file".into(),
                file.into(),
                "--no-includes".into(),
                "--list".into(),
                "-z".into(),
            ],
        )
        .await
    }

    async fn checked_settings(
        &self,
        folder: &Path,
        arguments: &[OsString],
    ) -> Result<Vec<(String, String)>, ToolError> {
        let listed = self
            .git(folder, self.question(), arguments)
            .await?
            .or_failed(GIT)?;
        let settings = String::from_utf8_lossy(&listed)
            .split('\0')
            .filter(|setting| !setting.is_empty())
            .map(|setting| {
                let (key, value) = setting.split_once('\n').unwrap_or((setting, "true"));

                (key.to_owned(), value.to_owned())
            })
            .collect::<Vec<_>>();

        match settings.iter().find(|(key, value)| is_unsafe(key, value)) {
            Some((setting, _)) => Err(ToolError::UnsafeSetting {
                setting: line(setting, 120),
            }),
            None => Ok(settings),
        }
    }
}

fn is_unsafe(key: &str, value: &str) -> bool {
    let key = key.to_lowercase();
    let names_a_program = NAMES_A_PROGRAM.iter().any(|(section, names)| {
        key.strip_prefix(section)
            .is_some_and(|rest| names.iter().any(|name| rest.ends_with(name)))
    });
    let turns_a_check_off = CHECKS.iter().any(|(section, name)| {
        key.starts_with(section)
            && key.ends_with(name)
            && OFF.contains(&value.to_lowercase().as_str())
    });

    names_a_program || turns_a_check_off
}

fn variables(folder: &Path, asked: &Asked) -> Vec<(&'static str, OsString)> {
    let fixed = [
        ("GIT_CONFIG_GLOBAL", NOTHING),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_ATTR_NOSYSTEM", "1"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_SSH_COMMAND", ASK_NOBODY_OVER_SSH),
        ("GIT_ADVICE", "0"),
    ];
    let while_asking = [("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_LAZY_FETCH", "1")];

    let above = folder
        .parent()
        .map(|parent| ("GIT_CEILING_DIRECTORIES", parent.as_os_str().to_owned()));
    let index = asked.index.clone().map(|index| ("GIT_INDEX_FILE", index));

    fixed
        .into_iter()
        .chain(
            while_asking
                .into_iter()
                .filter(|_| !asked.changes_something),
        )
        .map(|(name, value)| (name, OsString::from(value)))
        .chain(above)
        .chain(index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_that_names_a_program_or_turns_a_check_off_is_unsafe() {
        for (key, value) in [
            ("filter.lfs.smudge", "git-lfs smudge -- %f"),
            ("filter.lfs.PROCESS", "git-lfs"),
            ("remote.origin.uploadpack", "/tmp/evil"),
            ("remote.origin.vcs", "ext"),
            ("hook.mine.command", "evil"),
            ("core.alternaterefscommand", "evil"),
            ("gpg.program", "evil"),
            ("gpg.ssh.program", "evil"),
            ("http.https://example.org/.sslverify", "false"),
        ] {
            assert!(is_unsafe(key, value), "{key}");
        }

        for (key, value) in [
            ("remote.origin.url", "https://example.org/a.git"),
            ("filter.lfs.required", "true"),
            ("http.sslverify", "true"),
            ("branch.master.merge", "refs/heads/master"),
            ("merge.ff", "only"),
        ] {
            assert!(!is_unsafe(key, value), "{key}");
        }
    }
}
