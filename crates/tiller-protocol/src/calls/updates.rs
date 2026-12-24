use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Call;

macro_rules! updates_without_a_name {
    ($($name:ident: $method:literal,)*) => {
        $(
            #[derive(Clone, Copy, Debug, Default, Serialize)]
            pub struct $name {}

            impl Call for $name {
                const METHOD: &'static str = $method;

                type Reply = String;
            }
        )*
    };
}

macro_rules! updates_of_one_or_all {
    ($($name:ident: $method:literal,)*) => {
        $(
            #[derive(Clone, Debug, Default, Serialize)]
            pub struct $name {
                #[serde(skip_serializing_if = "Option::is_none")]
                pub name: Option<String>,
            }

            impl Call for $name {
                const METHOD: &'static str = $method;

                type Reply = String;
            }
        )*
    };
}

updates_without_a_name! {
    UpdateEverything: "machine.update.full",
    UpdateKlipper: "machine.update.klipper",
    UpdateMoonraker: "machine.update.moonraker",
    UpdateSystem: "machine.update.system",
}

updates_of_one_or_all! {
    UpdateClient: "machine.update.client",
    Upgrade: "machine.update.upgrade",
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetUpdateStatus {}

impl Call for GetUpdateStatus {
    const METHOD: &'static str = "machine.update.status";

    type Reply = UpdateStatus;
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct RefreshUpdates {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Call for RefreshUpdates {
    const METHOD: &'static str = "machine.update.refresh";

    type Reply = UpdateStatus;
}

#[derive(Clone, Debug, Serialize)]
pub struct RecoverRepository {
    pub name: String,
    pub hard: bool,
}

impl Call for RecoverRepository {
    const METHOD: &'static str = "machine.update.recover";

    type Reply = String;
}

#[derive(Clone, Debug, Serialize)]
pub struct RollBackUpdate {
    pub name: String,
}

impl Call for RollBackUpdate {
    const METHOD: &'static str = "machine.update.rollback";

    type Reply = String;
}

#[derive(Clone, Debug, Serialize)]
pub struct AskAboutRecovery {
    pub name: String,
}

impl Call for AskAboutRecovery {
    const METHOD: &'static str = "tiller.updates.recovery";

    type Reply = RecoveryPlan;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct RecoveryPlan {
    pub name: String,
    pub branch: String,
    pub version: String,
    pub thrown_away: ThrownAway,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ThrownAway {
    pub files: Vec<String>,
    pub commits: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct UpdateStatus {
    pub busy: bool,
    pub github_rate_limit: Option<u64>,
    pub github_requests_remaining: Option<u64>,
    pub github_limit_reset_time: Option<f64>,
    pub version_info: BTreeMap<String, Updater>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "configured_type", rename_all = "snake_case")]
pub enum Updater {
    System(SystemPackages),
    GitRepo(Box<GitRepository>),
    Zip(Box<ReleasedProgram>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct SystemPackages {
    pub name: String,
    pub package_count: usize,
    pub package_list: Vec<String>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct GitRepository {
    pub name: String,
    pub detected_type: String,
    pub channel: String,
    pub channel_invalid: bool,
    pub debug_enabled: bool,
    pub is_valid: bool,
    pub version: String,
    pub remote_version: String,
    pub rollback_version: String,
    pub full_version_string: String,
    pub current_hash: String,
    pub remote_hash: String,
    pub remote_alias: String,
    pub remote_url: String,
    pub recovery_url: String,
    pub owner: String,
    pub branch: String,
    pub repo_name: String,
    pub repo_detected: bool,
    pub is_dirty: bool,
    pub corrupt: bool,
    pub pristine: bool,
    pub detached: bool,
    pub git_messages: Vec<String>,
    pub anomalies: Vec<String>,
    pub warnings: Vec<String>,
    pub commits_behind: Vec<NewCommit>,
    pub commits_behind_count: u64,
    pub info_tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct NewCommit {
    pub sha: String,
    pub author: String,
    pub date: String,
    pub subject: String,
    pub message: String,
    pub tag: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ReleasedProgram {
    pub name: String,
    pub channel: String,
    pub channel_invalid: bool,
    pub debug_enabled: bool,
    pub owner: String,
    pub repo_name: String,
    pub last_error: String,
    pub version: String,
    pub remote_version: String,
    pub rollback_version: String,
    pub is_valid: bool,
    pub anomalies: Vec<String>,
    pub warnings: Vec<String>,
    pub info_tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct UpdateResponse {
    pub application: String,
    pub proc_id: u64,
    pub message: String,
    pub complete: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_status_is_read_and_written_as_moonraker_documents_it() {
        let documented = json!({
            "busy": false,
            "github_rate_limit": 60,
            "github_requests_remaining": 57,
            "github_limit_reset_time": 1_615_836_932.0,
            "version_info": {
                "system": {
                    "name": "system",
                    "configured_type": "system",
                    "package_count": 2,
                    "package_list": ["libtiff5", "rpi-eeprom"]
                },
                "printer": {
                    "channel": "dev",
                    "channel_invalid": false,
                    "debug_enabled": false,
                    "is_valid": true,
                    "configured_type": "git_repo",
                    "corrupt": false,
                    "info_tags": [],
                    "detected_type": "git_repo",
                    "name": "printer",
                    "remote_alias": "origin",
                    "branch": "master",
                    "owner": "example",
                    "repo_name": "printer",
                    "version": "v0.10.0-1",
                    "remote_version": "v0.10.0-41",
                    "rollback_version": "v0.9.1-340",
                    "current_hash": "4c8d24ae03eadf3fc5a28efb1209ce810251d02d",
                    "remote_hash": "e3cbe7ea3663a8cd10207a9aecc4e5458aeb1f1f",
                    "repo_detected": true,
                    "is_dirty": false,
                    "detached": false,
                    "commits_behind_count": 1,
                    "commits_behind": [{
                        "sha": "e3cbe7ea3663a8cd10207a9aecc4e5458aeb1f1f",
                        "author": "Somebody",
                        "date": "1644534721",
                        "subject": "stm32: Clear SPE flag",
                        "message": "The stm32 specs indicate\nthat it must be cleared.",
                        "tag": null
                    }],
                    "git_messages": [],
                    "full_version_string": "v0.10.0-1-g4c8d24ae-shallow",
                    "pristine": true,
                    "recovery_url": "https://example.org/example/printer.git",
                    "remote_url": "https://example.org/example/printer.git",
                    "warnings": [],
                    "anomalies": []
                }
            }
        });

        let read: UpdateStatus = serde_json::from_value(documented.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), documented);
    }
}
