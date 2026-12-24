use super::{CommitRow, ShownRun, UpdateDeed, UpdateRow, UpdatesHead, head::as_a_deed};
use crate::Tone;

impl UpdatesHead {
    pub fn example() -> Self {
        Self {
            headline: "Something newer of 2 programs".to_owned(),
            tone: Tone::Good,
            words: "As of the last look. The server fetches nothing by itself.",
            deeds: [UpdateDeed::Everything, UpdateDeed::Look]
                .map(as_a_deed)
                .into(),
        }
    }
}

impl UpdateRow {
    pub fn examples() -> Vec<Self> {
        let row = |name: &str, versions: &str, headline: &str, tone| Self {
            name: name.to_owned(),
            title: name.to_owned(),
            versions: versions.to_owned(),
            headline: headline.to_owned(),
            tone,
            words: Vec::new(),
            commits: Vec::new(),
            packages: None,
            more: None,
            first: as_a_deed(UpdateDeed::Forward {
                name: name.to_owned(),
            }),
            others: Vec::new(),
        };
        let others = |name: &str| {
            [
                UpdateDeed::Back {
                    name: name.to_owned(),
                },
                UpdateDeed::Recover {
                    name: name.to_owned(),
                    is_hard: false,
                },
                UpdateDeed::Recover {
                    name: name.to_owned(),
                    is_hard: true,
                },
            ]
            .map(as_a_deed)
            .to_vec()
        };

        vec![
            Self {
                commits: CommitRow::examples(),
                more: Some("And 12 older ones.".to_owned()),
                others: others("klipper"),
                ..row(
                    "klipper",
                    "v0.13.0-10, newer is v0.13.0-24",
                    "14 new commits",
                    Tone::Good,
                )
            },
            Self {
                words: vec![
                    "Repo is dirty. Detected the following modified files: ['led_effect.py']"
                        .to_owned(),
                ],
                others: others("led-effect"),
                ..row("led-effect", "v0.0.18", "Changed here", Tone::Warning)
            },
            Self {
                words: vec![
                    "An update was cut short. It is undone once nothing prints.".to_owned(),
                ],
                ..row(
                    "beacon",
                    "v1.2.0, newer is v1.3.0",
                    "An update is not undone yet",
                    Tone::Danger,
                )
            },
            row("mainsail", "v2.14.0", "Up to date", Tone::Quiet),
            Self {
                title: "Packages of the system".to_owned(),
                packages: Some("curl, libssl3, linux-image-rpi-v8".to_owned()),
                ..row("system", "", "3 newer packages", Tone::Good)
            },
        ]
    }
}

impl CommitRow {
    pub fn examples() -> Vec<Self> {
        [
            (
                "4c8d24ae",
                "stm32: Clear the SPE flag before the bus is set up anew",
                "Yesterday 14:02 · Kevin",
                Some("v0.13.1"),
            ),
            ("e3cbe7ea", "docs: Say it shorter", "3 March · Ada", None),
        ]
        .into_iter()
        .map(|(sign, subject, about, tag)| Self {
            sign: sign.to_owned(),
            subject: subject.to_owned(),
            about: about.to_owned(),
            tag: tag.map(str::to_owned),
        })
        .collect()
    }
}

impl ShownRun {
    pub fn examples() -> Vec<Self> {
        let run = |headline: &str, tone, words: &str, lines: &[&str]| Self {
            headline: headline.to_owned(),
            tone,
            words: words.to_owned(),
            earlier: None,
            lines: lines.iter().map(|&line| line.to_owned()).collect(),
            is_under_way: false,
        };

        vec![
            Self {
                is_under_way: true,
                earlier: Some("3 earlier lines are left out here.".to_owned()),
                ..run(
                    "Klipper is being updated",
                    Tone::Quiet,
                    "",
                    &["Going from v0.13.0-10 to v0.13.0-24", "Restarting klipper"],
                )
            },
            run(
                "The update of klipper failed, and all is as it was before",
                Tone::Warning,
                "Klipper is as it was before, since it failed: pip could not install numpy.",
                &["Installing Python packages, which can take minutes"],
            ),
            run(
                "Klipper was updated",
                Tone::Good,
                "",
                &["Klipper is back after 4 s"],
            ),
        ]
    }
}
