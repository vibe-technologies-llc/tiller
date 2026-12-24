use super::{
    Film, FilmKind, Rendering, SettingKnob, ShownSetting, TimelapseDeed, TimelapseHead,
    TimelapseReason,
};
use crate::{Deed, Fact, FilePath, Scale, Tone};

const A_SCALE: Scale = Scale {
    lowest: 1.0,
    highest: 120.0,
    step: 5.0,
    decimals: 0,
};

impl TimelapseHead {
    pub fn examples() -> Vec<Self> {
        let head = |headline: &str, tone, words: &str| Self {
            headline: headline.to_owned(),
            tone,
            words: words.to_owned(),
            trouble: None,
            rendering: None,
            facts: Vec::new(),
            picture: None,
            caption: "The first picture is shown here".to_owned(),
            deeds: Vec::new(),
        };
        let facts = [
            ("Camera", "front"),
            ("Pictures", "80"),
            ("Missed", "2"),
            ("Video", "10 s"),
        ]
        .map(|(label, value)| Fact {
            label,
            value: value.to_owned(),
        });
        let deeds = [TimelapseDeed::Render, TimelapseDeed::SavePictures].map(|deed| Deed {
            label: deed.label().to_owned(),
            action: deed.into(),
        });

        vec![
            head(
                "Off",
                Tone::Quiet,
                "Turn it on, and every print from then on becomes a short video.",
            ),
            Self {
                trouble: Some("The camera \"front\" gave no picture.".to_owned()),
                facts: facts.to_vec(),
                caption: "Picture 80".to_owned(),
                deeds: deeds.to_vec(),
                ..head(
                    "Recording a_rather_long_name_for_a_bracket_v12.gcode",
                    Tone::Good,
                    "A picture is taken at every layer.",
                )
            },
            Self {
                rendering: Some(Rendering {
                    fraction: Some(0.42),
                    words: "42 %".to_owned(),
                }),
                ..head(
                    "Making the video",
                    Tone::Good,
                    "It takes a while. It goes on without this page.",
                )
            },
            head(
                "On, but there is no camera",
                Tone::Warning,
                "Nothing is recorded until the printer has one.",
            ),
        ]
    }
}

impl ShownSetting {
    pub fn examples() -> Vec<Self> {
        let options = ["Back left", "Back right", "The middle"].map(str::to_owned);

        vec![
            Self::new(
                "on",
                "Park the nozzle for every picture",
                SettingKnob::Switch(true),
            ),
            Self {
                refused: Some(TimelapseReason::SetInConfiguration.to_string()),
                ..Self::new(
                    "held",
                    "Keep the single pictures too",
                    SettingKnob::Switch(false),
                )
            },
            Self {
                help: Some("200 pictures become a video of 6 s.".to_owned()),
                ..Self::new(
                    "speed",
                    "Speed",
                    SettingKnob::Number {
                        value: 30.0,
                        scale: A_SCALE,
                        unit: "pictures a second",
                    },
                )
            },
            Self::new(
                "mode",
                "Take a picture",
                SettingKnob::Choice {
                    options: ["At every layer", "By the clock"].map(str::to_owned).into(),
                    chosen: Some(0),
                },
            ),
            Self::new(
                "place",
                "Where it goes",
                SettingKnob::Menu {
                    options: options.into(),
                    chosen: Some(1),
                },
            ),
        ]
    }
}

impl Film {
    pub fn examples() -> Vec<Self> {
        let film = |name: &str, kind| Self {
            path: FilePath::parse(&format!("timelapse/{name}.mp4")).unwrap_or_default(),
            kind,
            name: name.to_owned(),
            picture: None,
            when: "Yesterday 18:04".to_owned(),
            size: "3.4 MB".to_owned(),
            length: Some("10 s".to_owned()),
            in_short: "Yesterday 18:04 · 10 s · 3.4 MB".to_owned(),
            in_words: format!("Video of {name}. Yesterday 18:04, 10 s, 3.4 MB"),
        };

        vec![
            film("benchy.gcode", FilmKind::Video),
            film(
                "a_rather_long_name_for_a_bracket_v12.gcode",
                FilmKind::Pictures,
            ),
        ]
    }
}
