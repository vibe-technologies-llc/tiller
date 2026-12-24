use serde_json::{Value, json};

pub struct PretendUpdates {
    behind: usize,
    is_ahead: bool,
    pub were_cut_short: bool,
}

impl PretendUpdates {
    pub const PART: &str = "update_manager";
    pub const WARNING: &str =
        "klipper: An update was cut short. It is undone, back to v0.13.0-1, once nothing prints";

    pub fn with_two_commits_to_come() -> Self {
        Self {
            behind: 2,
            is_ahead: false,
            were_cut_short: false,
        }
    }

    pub fn warning(&self) -> Option<&'static str> {
        self.were_cut_short.then_some(Self::WARNING)
    }

    pub fn status(&self) -> Value {
        let commits: Vec<_> = (0..self.behind)
            .map(|number| {
                json!({
                    "sha": format!("{number:040}"), "author": "Ada", "date": "1798106400",
                    "subject": format!("Commit {number}"), "message": "", "tag": null
                })
            })
            .collect();
        let version = if self.is_ahead {
            "v0.13.0-9"
        } else {
            "v0.13.0-1"
        };

        json!({"busy": false, "version_info": {"klipper": {
            "configured_type": "git_repo", "name": "klipper", "is_valid": true,
            "version": version, "remote_version": "v0.13.0-9",
            "rollback_version": if self.is_ahead { "v0.13.0-1" } else { version },
            "commits_behind": commits, "commits_behind_count": self.behind
        }}})
    }

    pub fn answer(&mut self, method: &str) -> Option<Value> {
        Some(match method {
            "machine.update.status" | "machine.update.refresh" => self.status(),

            "machine.update.klipper" => {
                self.is_ahead = true;
                self.behind = 0;
                json!("ok")
            }

            "machine.update.rollback" => {
                self.is_ahead = false;
                self.behind = 2;
                json!("ok")
            }

            "tiller.updates.recovery" => json!({
                "name": "klipper", "branch": "master", "version": "v0.13.0-1",
                "thrown_away": {"files": ["klippy/mine.py"], "commits": []}
            }),

            _ => return None,
        })
    }
}
