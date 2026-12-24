use super::{EndstopRow, Endstops, Load, LoadCurve, MachineNote, PowerRow, ServiceRow};
use crate::Tone;

impl ServiceRow {
    pub fn examples() -> Vec<Self> {
        [
            ("klipper", "Runs the printer", "Running", Tone::Good),
            ("sensors", "", "Starting", Tone::Warning),
            ("lights", "", "Stopped", Tone::Quiet),
            ("screen", "", "Failed", Tone::Danger),
        ]
        .into_iter()
        .map(|(name, about, headline, tone)| Self {
            name: name.to_owned(),
            about,
            headline,
            tone,
            deeds: Vec::new(),
        })
        .collect()
    }
}

impl PowerRow {
    pub fn examples() -> Vec<Self> {
        let example = |name: &str, is_on: Option<bool>, state, tone| Self {
            name: name.to_owned(),
            about: "Pin of the computer".to_owned(),
            is_on,
            state,
            tone,
            trouble: None,
            afterwards: None,
        };

        vec![
            Self {
                about: "Pin of the computer, locked during a print".to_owned(),
                afterwards: Some("Goes off after benchy.gcode".to_owned()),
                ..example("printer", Some(true), "On", Tone::Good)
            },
            example("light", Some(false), "Off", Tone::Quiet),
            Self {
                trouble: Some(super::power::NO_ANSWER),
                ..example("fan of the cabinet", None, "Does not answer", Tone::Danger)
            },
        ]
    }
}

impl MachineNote {
    pub fn examples() -> Vec<Self> {
        let mut notes = super::note::of_the_throttling(1 | 1 << 19);

        notes.push(Self {
            tone: Tone::Warning,
            title: Self::OF_THE_SERVER.to_owned(),
            words: "This computer cannot be shut down or restarted from here.".to_owned(),
        });
        notes
    }
}

impl Endstops {
    pub fn example() -> Self {
        let row = |name: &str, is_triggered| EndstopRow {
            name: name.to_owned(),
            state: if is_triggered { "Triggered" } else { "Open" },
            is_triggered,
        };

        Self {
            rows: vec![row("x", false), row("y", true)],
            asked: "As they were at 14:02:07".to_owned(),
        }
    }
}

impl Load {
    pub fn example() -> Self {
        let curve = |name, now: &str, beside: &str, strokes| LoadCurve {
            name,
            now: now.to_owned(),
            beside: beside.to_owned(),
            words: format!("{name}: {now} {beside}"),
            strokes,
        };

        Self {
            is_old: false,
            curves: vec![
                curve(
                    "Processor",
                    "38 %",
                    "of 4 cores",
                    vec![
                        vec![[0.0, 44.0], [60.0, 40.0], [90.0, 12.0], [120.0, 38.0]],
                        vec![[160.0, 42.0], [220.0, 24.0], [300.0, 30.0]],
                    ],
                ),
                curve(
                    "Memory",
                    "25 %",
                    "of 4.0 GB",
                    vec![vec![[0.0, 36.0], [300.0, 36.0]]],
                ),
            ],
        }
    }
}
