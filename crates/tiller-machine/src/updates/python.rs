use std::{
    ffi::OsString,
    fs,
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use rustix::process::geteuid;

use super::{ToolError, Tools, program::Run};

const PIP: &str = "pip";

impl Tools {
    pub fn python_of(&self, virtualenv: &Path) -> Result<PathBuf, ToolError> {
        let python = virtualenv.join("bin/python");
        let is_an_environment = virtualenv.join("pyvenv.cfg").is_file() && python.exists();

        if !is_an_environment {
            return Err(ToolError::NoPython {
                path: virtualenv.to_owned(),
            });
        }

        let is_ours = fs::metadata(virtualenv).is_ok_and(|about| about.uid() == geteuid().as_raw());

        if is_ours {
            Ok(python)
        } else {
            Err(ToolError::NotOurs {
                path: virtualenv.to_owned(),
            })
        }
    }

    pub async fn install_python_packages(
        &self,
        virtualenv: &Path,
        folder: &Path,
        listed_in: &str,
    ) -> Result<(), ToolError> {
        let python = self.python_of(virtualenv)?;
        let arguments = [
            "-m",
            "pip",
            "install",
            "--disable-pip-version-check",
            "--no-input",
            "--no-color",
            "--progress-bar=off",
            "--requirement",
            listed_in,
        ]
        .map(OsString::from)
        .to_vec();

        Run {
            name: PIP,
            program: &python,
            arguments,
            variables: Vec::new(),
            folder,
            home: self.home(),
            within: self.bounds.install,
            largest: self.bounds.largest_answer,
            may_be_cut: true,
        }
        .go()
        .await?
        .or_failed(PIP)
        .map(drop)
    }
}
