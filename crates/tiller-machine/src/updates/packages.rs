use std::path::Path;

use super::{ToolError, Tools, program::Run, words::line};

const APT_GET: &str = "apt-get";
const LONGEST_NAME: usize = 120;

impl Tools {
    pub async fn waiting_packages(&self) -> Result<Vec<String>, ToolError> {
        let mut packages = if self.apt_get.is_file() {
            self.told_by_apt().await?
        } else {
            self.package_kit.waiting(self.bounds.packages).await?
        };

        packages.sort();
        packages.dedup();

        Ok(packages
            .iter()
            .map(|package| line(package, LONGEST_NAME))
            .collect())
    }

    async fn told_by_apt(&self) -> Result<Vec<String>, ToolError> {
        let said = Run {
            name: APT_GET,
            program: &self.apt_get,
            arguments: [
                "--simulate",
                "--quiet",
                "--with-new-pkgs",
                "-o",
                "Debug::NoLocking=true",
                "upgrade",
            ]
            .map(Into::into)
            .to_vec(),
            variables: vec![("DEBIAN_FRONTEND", "noninteractive".into())],
            folder: Path::new("/"),
            home: self.home(),
            within: self.bounds.packages,
            largest: self.bounds.largest_answer,
            may_be_cut: false,
        }
        .go()
        .await?
        .or_failed(APT_GET)?;

        Ok(to_be_installed(&String::from_utf8_lossy(&said)))
    }
}

fn to_be_installed(said: &str) -> Vec<String> {
    said.lines()
        .filter_map(|line| line.strip_prefix("Inst "))
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}
