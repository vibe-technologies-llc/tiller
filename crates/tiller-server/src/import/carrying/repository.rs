use std::path::{Path, PathBuf};

use tiller_config::KLIPPER;
use tiller_machine::AllowedServices;
use toml::Value;

use super::{Carrier, ITSELF, NO_SUCH_OPTION, is_the_usual, place_of, truth};
use crate::import::conf::{Options, from_home};

const GIT_REPO: &str = "git_repo";
const FROM_A_RELEASE: [&str; 3] = ["web", "zip", "executable"];
const RELEASES_ARE_NOT_UPDATED: &str =
    "it is installed from a downloaded release, and tillerd updates Git repositories only";
const ONLY_GIT: &str = "tillerd updates Git repositories only";
const NOT_RESTARTED_BY_AN_UPDATE: &str = "tillerd is not restarted by an update";
const OLDER_ENVIRONMENT: &str = "name the folder of the Python environment as `virtualenv` under \
                                 [repository.<name>] (docs/updates.md)";
const PINNED: &str = "tillerd cannot stop at a commit: an update goes to the newest one";

impl Carrier {
    pub(super) fn take_repository(&mut self, section: &str, name: &str, options: &Options) {
        let name = name.split_whitespace().last().unwrap_or(name);

        if name == ITSELF {
            return;
        }

        if name == KLIPPER {
            if written(options, "pinned_commit").is_some() {
                self.leave_out(place_of(section, "pinned_commit"), PINNED);
            }

            return;
        }

        let place = format!("[{section}]");
        let path = match folder_of(options) {
            Ok(path) => path,
            Err(why) => return self.leave_out(place, why),
        };

        let has_path = self.keep(
            &place_of(section, "path"),
            &["repository", name, "path"],
            Value::String(path.display().to_string()),
        );

        if !has_path {
            return;
        }

        self.take_environment(section, name, &path, options);
        self.take_services(section, name, options);
        self.tell_of_what_a_repository_drops(section, options);
    }

    fn take_environment(&mut self, section: &str, name: &str, path: &Path, options: &Options) {
        let virtualenv = written(options, "virtualenv");
        let older = written(options, "env");

        if let Some(virtualenv) = virtualenv {
            let folder = path.join(from_home(virtualenv));

            if folder.join("bin/python").is_file() {
                self.keep(
                    &place_of(section, "virtualenv"),
                    &["repository", name, "virtualenv"],
                    Value::String(folder.display().to_string()),
                );
            } else {
                self.leave_out(
                    place_of(section, "virtualenv"),
                    "there is no Python environment there",
                );
            }
        } else if older.is_some() {
            self.leave_out(place_of(section, "env"), OLDER_ENVIRONMENT);
        }

        if let Some(file) = written(options, "requirements")
            && (virtualenv.is_some() || older.is_some())
        {
            self.keep(
                &place_of(section, "requirements"),
                &["repository", name, "requirements"],
                Value::String(file.to_owned()),
            );
        }
    }

    fn take_services(&mut self, section: &str, name: &str, options: &Options) {
        let place = place_of(section, "managed_services");
        let is_a_service = written(options, "is_system_service")
            .and_then(truth)
            .unwrap_or(true);
        let asked = match written(options, "managed_services") {
            Some(services) => services.split_whitespace().collect(),
            None if is_a_service => vec![name],
            None => Vec::new(),
        };

        let mut services = Vec::new();

        for service in asked {
            if service == ITSELF {
                self.leave_out(place.clone(), NOT_RESTARTED_BY_AN_UPDATE);
            } else if service != name && service != KLIPPER {
                self.leave_out(
                    place.clone(),
                    format!("Moonraker does not restart {service} for it, so tillerd does not"),
                );
            } else if service == KLIPPER || self.may_be_managed(service) {
                services.push(Value::String(service.to_owned()));
            } else {
                self.leave_out(
                    place.clone(),
                    format!(
                        "moonraker.asvc does not list {service}: to have it restarted, name it \
                         in `services` here and under [machine]"
                    ),
                );
            }
        }

        if !services.is_empty() {
            self.keep(
                &place,
                &["repository", name, "services"],
                Value::Array(services),
            );
        }
    }

    fn may_be_managed(&self, service: &str) -> bool {
        AllowedServices::default().kind_of(service).is_some()
            || self.listed_services.iter().any(|listed| listed == service)
    }

    fn tell_of_what_a_repository_drops(&mut self, section: &str, options: &Options) {
        for (option, value) in options {
            let value = value.trim();

            if value.is_empty() {
                continue;
            }

            let why = match option.as_str() {
                "type" | "path" | "origin" | "primary_branch" | "virtualenv" | "env"
                | "requirements" | "managed_services" | "is_system_service" => continue,

                "channel" if is_the_usual(value, "dev") => continue,

                "channel" => {
                    "tillerd goes to the newest commit of the branch, not to tagged \
                              releases"
                }

                "enable_node_updates" if is_the_usual(value, "false") => continue,
                "enable_node_updates" => "tillerd runs no `npm`: do that yourself after an update",

                "report_anomalies" if is_the_usual(value, "true") => continue,
                "report_anomalies" => "tillerd always says what is wrong with a repository",

                "pinned_commit" => PINNED,

                "system_dependencies" | "install_script" => {
                    "tillerd installs no packages of the system: do that yourself when an update \
                     needs them"
                }

                "refresh_interval" => "tillerd looks for updates only when asked",
                "info_tags" => "tillerd passes no tags on to apps",

                "venv_args" | "pip_environment_variables" => {
                    "tillerd runs pip with nothing of your own"
                }

                _ => NO_SUCH_OPTION,
            };

            self.leave_out(place_of(section, option), why);
        }
    }
}

fn written<'a>(options: &'a Options, option: &str) -> Option<&'a str> {
    options
        .get(option)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
}

fn folder_of(options: &Options) -> Result<PathBuf, String> {
    let kind = written(options, "type").map(str::to_lowercase);

    match kind.as_deref() {
        Some(GIT_REPO) => {}

        Some(release) if FROM_A_RELEASE.contains(&release) => {
            return Err(RELEASES_ARE_NOT_UPDATED.to_owned());
        }

        Some(_) | None => return Err(ONLY_GIT.to_owned()),
    }

    let path = written(options, "path")
        .map(from_home)
        .ok_or("it names no `path`")?;

    if !path.is_dir() {
        return Err(format!("there is no folder at {}", path.display()));
    }

    if !path.join(".git").exists() {
        return Err(format!("{} is no Git repository", path.display()));
    }

    Ok(path)
}
